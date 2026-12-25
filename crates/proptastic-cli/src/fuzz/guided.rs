//! The coverage-guided search: fuzz's worker (decision 70), started on the tests' own class path
//! and JVM with the agent adding coverage to `--cover`'s packages, as Java's `search` binding
//! (E21) has it:
//!
//! ```text
//! <test JDK>/bin/java -javaagent:<agent jar>=<packages>;points,coverage \
//!   -cp <test class path>:<fuzz jar> io.proptastic.fuzz.Worker --dir=<proptastic directory>
//! ```
//!
//! The worker and agent jars are the project's proptastic version's, from the local Maven
//! repository or else Maven Central, checked against pinned checksums ([`super::jars`]). It speaks protocol 1: `READY` or `NOT-READY` first;
//! then for each `FUZZ` a `STARTED`, a `PROGRESS` about each second, and one of `FOUND`,
//! `SEARCHED`, `NOT-A-PROPERTY`, `UNSTARTED` or `ERROR`; `STOP` ends a search early. A worker that
//! ends with 3 left the input that hung in `fuzz/hang-<hash>`. It runs with
//! `PROPTASTIC_CORPUS_RECORD=true`, so a find goes into its property's corpus, which every run
//! replays, unless the environment says whether to.
//!
//! `--workers=N` runs N workers at once, each on its own share of the properties, each search's
//! seed the next of its worker's stream ([`super::seeds`]). A worker whose `READY` ends with
//! `tries` takes `--tries` as `FUZZ`'s sixth field, and stops after exactly that many, counted as
//! `PROGRESS` counts them, and `0` millis as no time limit; any other is sent `STOP` once its
//! `PROGRESS` has passed them. Anything that keeps the worker from starting is said
//! as why, and fuzz runs host rounds instead.

use std::io::{BufRead as _, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use proptastic_hosts::runtime::{self, TestRuntime};
use proptastic_hosts::swiftpm;
use proptastic_hosts::{Host, Module};

use super::already::{Already, Before};
use super::live::{Live, Now};
use super::opening::{self, Search};
use super::seeds::Stream;
use super::turns::{self, Time, Went};
use super::{Asked, Plan, Searched};
use crate::failure::Failure;
use crate::select;

/// The first JDK the agent runs on.
pub const AGENT_JDK: u32 = 24;

/// How long a worker may take to say it's ready.
const STARTING: Duration = Duration::from_secs(120);

/// `FUZZ`'s millis when only `--tries` limits a search, to a worker that takes the tries: no time
/// limit.
const UNTIMED: u128 = 0;

/// `FUZZ`'s millis when only `--tries` limits a search, to a worker that doesn't take them, which
/// reads 0 as no time at all: about 49 days.
const UNTIMED_BEFORE_TRIES: u128 = u32::MAX as u128;

/// The workers fuzz can start: for each module and test task the properties run under, its
/// command; and the first worker, started, which said it's ready.
pub struct Ready {
    groups: Vec<Group>,
    first: Worker,
}

/// The properties of one module's test task, and the worker command they run under.
struct Group {
    module: Module,
    task: Option<String>,
    command: Vec<String>,
    shown: String,
    /// What it runs on, as the first line says it: `proptastic-fuzz 0.1.0 on JDK 25`.
    on: String,
    /// Whether its finds are to be added to the corpus.
    records: bool,
}

/// Starts the first worker, once every group's command is known: why not, when it can't.
pub fn ready(plan: &Plan<'_>, host: &dyn Host, asked: &Asked<'_>) -> Result<Ready, String> {
    let mut groups: Vec<Group> = Vec::new();
    for (module, property) in &plan.chosen {
        let task = property.task.clone();
        if groups.iter().any(|g| g.module == *module && g.task == task) {
            continue;
        }
        groups.push(group(module, task, plan, host, asked)?);
    }
    let first = Worker::start(&groups[0], 0)?;
    Ok(Ready { groups, first })
}

/// The worker command for `module`'s test task `task`.
fn group(
    module: &Module,
    task: Option<String>,
    plan: &Plan<'_>,
    host: &dyn Host,
    asked: &Asked<'_>,
) -> Result<Group, String> {
    let environment = asked.environment;
    let fallback = runtime::default_java(environment.get("JAVA_HOME"), environment.get("PATH"));
    let tests = host.test_runtime(module, task.as_deref(), &fallback)?;
    let version = tests.proptastic().ok_or_else(|| {
        "proptastic isn't on the tests' class path as a jar, so its worker's version isn't known"
            .to_string()
    })?;
    let jdk = tests.jdk();
    match jdk {
        Some(jdk) if jdk < AGENT_JDK => {
            return Err(format!(
                "the test JDK is {jdk}, and the agent needs {AGENT_JDK}"
            ));
        }
        _ => {}
    }
    let jars = super::jars::Jars::of(environment);
    let jar = |artifact: &str| jars.find(artifact, &version);
    let (agent, fuzz) = (jar("proptastic-agent")?, jar("proptastic-fuzz")?);
    Ok(command(&tests, &agent, &fuzz, &plan.cover, module)).map(|(command, shown)| Group {
        module: module.clone(),
        task,
        command,
        shown,
        on: match jdk {
            Some(jdk) => format!("proptastic-fuzz {version} on JDK {jdk}"),
            None => format!("proptastic-fuzz {version}"),
        },
        records: plan.records,
    })
}

/// The worker's command, and the same as a person reads it.
fn command(
    tests: &TestRuntime,
    agent: &Path,
    fuzz: &Path,
    cover: &str,
    module: &Module,
) -> (Vec<String>, String) {
    let mut classpath = tests.classpath.clone();
    classpath.push(fuzz.to_path_buf());
    let joined = std::env::join_paths(&classpath)
        .map(|joined| joined.to_string_lossy().into_owned())
        .unwrap_or_default();
    let java = tests.java.display().to_string();
    let javaagent = format!("-javaagent:{}={cover};points,coverage", agent.display());
    let dir = format!("--dir={}", module.files.display());
    let command = vec![
        java.clone(),
        javaagent,
        "-cp".to_string(),
        joined,
        "io.proptastic.fuzz.Worker".to_string(),
        dir,
    ];
    let name = |path: &Path| {
        path.file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default()
    };
    let shown = format!(
        "{java} -javaagent:{}={cover};points,coverage -cp <test class path>:{} \
         io.proptastic.fuzz.Worker",
        name(agent),
        name(fuzz)
    );
    (command, shown)
}

/// A worker running: its process, what it's sent, and the lines it answers.
struct Worker {
    child: Child,
    stdin: ChildStdin,
    lines: Receiver<String>,
    group: usize,
    /// proptastic's directory it was given, where it writes a hang's input.
    files: PathBuf,
    /// Whether it takes `FUZZ`'s tries, as its `READY`'s sixth field says.
    takes_tries: bool,
}

impl Worker {
    /// Starts `group`'s worker, and reads its first line: `READY`, else why it can't search.
    fn start(group: &Group, index: usize) -> Result<Worker, String> {
        let (program, args) = group
            .command
            .split_first()
            .ok_or_else(|| "no worker command".to_string())?;
        let log = group.module.files.join("fuzz");
        std::fs::create_dir_all(&log).ok();
        let stderr = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(log.join("worker.log"))
            .map_or_else(|_| Stdio::null(), Stdio::from);
        let mut command = Command::new(program);
        // A group of its own, so a person's Ctrl-C reaches fuzz, which sends STOP, not the JVM.
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        if group.records {
            command.env("PROPTASTIC_CORPUS_RECORD", "true");
        }
        let mut child = command
            .args(args)
            .current_dir(&group.module.dir)
            .env("PROPTASTIC_COMMANDS", "proptastic")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(stderr)
            .spawn()
            .map_err(|error| format!("the worker couldn't start: {error}"))?;
        let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
            return Err("the worker couldn't start: no pipes to it".to_string());
        };
        let (send, lines) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let lines = std::io::BufReader::new(stdout)
                .lines()
                .map_while(Result::ok);
            lines
                .map(|line| send.send(line))
                .take_while(Result::is_ok)
                .for_each(drop);
        });
        let worker = Worker {
            child,
            stdin,
            lines,
            group: index,
            files: group.module.files.clone(),
            takes_tries: false,
        };
        worker.said_ready(&log)
    }

    /// Reads its first line: itself, ready, and whether it takes the tries; else why it can't
    /// search, its log in `log`.
    fn said_ready(mut self, log: &Path) -> Result<Worker, String> {
        let worker = &mut self;
        match worker.lines.recv_timeout(STARTING) {
            Ok(line) if line.starts_with("READY\t") => {
                worker.takes_tries = takes_tries(&line);
                Ok(self)
            }
            Ok(line) => {
                worker.halt();
                Err(line
                    .strip_prefix("NOT-READY\t")
                    .map_or_else(|| format!("the worker said {line}"), str::to_string))
            }
            Err(_) => {
                worker.halt();
                Err(format!(
                    "the worker said nothing within {}s; its log is {}",
                    STARTING.as_secs(),
                    log.join("worker.log").display()
                ))
            }
        }
    }

    fn send(&mut self, fields: &[&str]) -> bool {
        writeln!(self.stdin, "{}", fields.join("\t")).is_ok() && self.stdin.flush().is_ok()
    }

    /// Ends the worker: `HALT`, then its exit.
    fn halt(&mut self) {
        let _ = self.send(&["HALT"]);
        let _ = self.child.wait();
    }
}

/// Whether a worker that said `ready`, `READY <version> 1 <jdk> <agent modes> tries`, takes
/// `FUZZ`'s tries.
fn takes_tries(ready: &str) -> bool {
    ready.split('\t').nth(5) == Some("tries")
}

/// What every worker shares: the search so far, each one's search now, whether to stop, whether
/// the others go on past a find, and what the properties had before.
pub(super) struct Shared {
    pub(super) searched: Mutex<Searched>,
    pub(super) now: Mutex<Vec<Now>>,
    pub(super) stop: AtomicBool,
    pub(super) goes_on: bool,
    pub(super) before: Before,
}

impl Shared {
    /// `workers`' search, `searched` so far, which `goes_on` past a find or stops there.
    pub(super) fn new(searched: Searched, workers: usize, goes_on: bool) -> Shared {
        Shared {
            searched: Mutex::new(searched),
            now: Mutex::new(vec![Now::default(); workers]),
            stop: AtomicBool::new(false),
            goes_on,
            before: Before::default(),
        }
    }

    /// `plan`'s search with `workers`, `searched` so far.
    pub(super) fn of(plan: &Plan<'_>, searched: Searched, workers: usize) -> Shared {
        Shared {
            before: plan.before.clone(),
            ..Shared::new(searched, workers, plan.goes_on())
        }
    }

    /// Adds what a search `met` to `searched`: at a find or a hang every search stops, unless the
    /// others go on past one.
    pub(super) fn met(&self, searched: &mut Searched, met: Met) {
        match met {
            Met::Found(id, counterexample) => searched.found.push((id, counterexample)),
            Met::Hung(id, file) => searched.hangs.push((id, file)),
            Met::Already(failing) => return searched.already.push(failing),
        }
        if !self.goes_on {
            self.stop.store(true, Ordering::Relaxed);
        }
    }

    /// What finding `counterexample` for `job` means: a find, or a failure it already had.
    pub(super) fn found(&self, job: &Job, counterexample: Option<String>) -> Met {
        match self.before.met(&job.id, counterexample.as_deref()) {
            Some(said) => Met::already(job, said),
            None => Met::Found(job.id.clone(), counterexample),
        }
    }
}

/// What ends a property's search before its time.
pub(super) enum Met {
    Found(String, Option<String>),
    Hung(String, PathBuf),
    Already(Already),
}

impl Met {
    /// `job` already failed, and `said` so.
    pub(super) fn already(job: &Job, said: String) -> Met {
        Met::Already(Already {
            id: job.id.clone(),
            name: job.name.clone(),
            said,
        })
    }
}

/// Searches `plan`'s properties with `ready`'s workers, showing how it goes.
pub fn search(plan: &Plan<'_>, ready: Ready, asked: &Asked<'_>) -> Result<Searched, Failure> {
    let workers = plan.workers.min(plan.chosen.len()).max(1);
    let searched = Searched {
        valid: Some(0),
        reached: Some(0),
        loaded: Some(0),
        ran: ready.groups[0].shown.clone(),
        ..Searched::default()
    };
    let shared = Arc::new(Shared::of(plan, searched, workers));
    say_first_line(plan, &ready, workers, asked);
    let jobs = jobs(plan, &ready.groups);
    let groups = Arc::new(ready.groups);
    let mut first = Some(ready.first);
    let mut live = Live::new(plan.live, plan.budget).with_tab(plan.tab);
    let (tries, time, seed) = (plan.tries, Time::of(plan), plan.seed);
    let handles: Vec<_> = (0..workers)
        .map(|slot| {
            let mine: Vec<Job> = jobs.iter().skip(slot).step_by(workers).cloned().collect();
            let (shared, groups, worker) = (Arc::clone(&shared), Arc::clone(&groups), first.take());
            std::thread::spawn(move || {
                let slot = Slot {
                    index: slot,
                    jobs: &mine,
                    groups: &groups,
                    time,
                    tries,
                };
                run_slot(&slot, worker, &shared, &mut Stream::of(seed, slot.index));
            })
        })
        .collect();
    while handles.iter().any(|handle| !handle.is_finished()) {
        live.show(&totals(&shared));
        std::thread::sleep(Duration::from_millis(200));
    }
    live.clear();
    for handle in handles {
        let _ = handle.join();
    }
    let mut searched = shared
        .searched
        .lock()
        .map(|s| s.clone())
        .unwrap_or_default();
    searched.elapsed = live.elapsed();
    Ok(searched)
}

/// The first line, that the search is coverage-guided, where, and on what; then what it searches.
fn say_first_line(plan: &Plan<'_>, ready: &Ready, workers: usize, asked: &Asked<'_>) {
    if matches!(asked.said.format, "agent" | "jsonl") {
        return;
    }
    let noun = if workers == 1 { "worker" } else { "workers" };
    let _ = writeln!(
        std::io::stderr(),
        "fuzz: coverage-guided, counting branches in {}: {workers} {noun}, {}{}",
        plan.cover,
        ready.groups[0].on,
        plan.seed_said()
    );
    let searching = opening::searching(plan, plan.chosen.len(), Search::Guided(workers));
    let _ = writeln!(std::io::stderr(), "{searching}");
}

/// One property to search: its manifest id, its test, and which group's worker runs it.
#[derive(Clone)]
pub(super) struct Job {
    pub(super) id: String,
    pub(super) test: String,
    pub(super) name: String,
    pub(super) group: usize,
}

fn jobs(plan: &Plan<'_>, groups: &[Group]) -> Vec<Job> {
    plan.chosen
        .iter()
        .map(|(module, property)| Job {
            id: property.id.clone(),
            test: format!("{}#{}", property.class, property.method),
            name: select::header(property),
            group: groups
                .iter()
                .position(|g| g.module == *module && g.task == property.task)
                .unwrap_or(0),
        })
        .collect()
}

/// The search so far, with each worker's search now, for the live line.
pub(super) fn totals(shared: &Shared) -> Now {
    let searched = shared
        .searched
        .lock()
        .map(|s| s.clone())
        .unwrap_or_default();
    let now = shared.now.lock().map(|n| n.clone()).unwrap_or_default();
    let reached = now
        .iter()
        .filter_map(|n| n.branches)
        .chain(searched.reached.zip(searched.loaded))
        .max_by_key(|(reached, _)| *reached);
    Now {
        tries: searched.tries + now.iter().map(|n| n.tries).sum::<u64>(),
        branches: reached,
        kept: searched.kept + now.iter().map(|n| n.kept).sum::<u64>(),
        searching: now
            .iter()
            .map(|n| n.searching.as_str())
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(", "),
    }
}

/// One worker's share of the search: its properties, the time it has for them, and how far each
/// search goes.
struct Slot<'a> {
    index: usize,
    jobs: &'a [Job],
    groups: &'a [Group],
    time: Time,
    tries: Option<u64>,
}

/// Each of the slot's properties searched in turn ([`turns`]), each search's seed the next of
/// `seeds`.
fn run_slot(slot: &Slot<'_>, mut worker: Option<Worker>, shared: &Shared, seeds: &mut Stream) {
    turns::turns(slot.jobs, slot.time, shared, |job, share| {
        worker = worker_for(worker.take(), job, slot, shared);
        let Some(running) = worker.as_mut() else {
            return Went::Over;
        };
        let untimed = if running.takes_tries {
            UNTIMED
        } else {
            UNTIMED_BEFORE_TRIES
        };
        let millis = share.map_or(untimed, |share| share.as_millis().max(1_000));
        let search = (seeds.next_seed(), millis, slot.tries);
        let went = searched_one(running, job, slot.index, shared, search);
        if went.is_none() {
            worker = None;
        }
        went.unwrap_or(Went::Over)
    });
    halted(worker);
}

/// Whether every search should stop: a find, where the others don't go on past it, or Ctrl-C.
pub(super) fn stopping(shared: &Shared) -> bool {
    shared.stop.load(Ordering::Relaxed) || tastic_terminal::stopping()
}

fn halted(worker: Option<Worker>) {
    if let Some(mut worker) = worker {
        worker.halt();
    }
}

/// The worker that runs `job`: the one running, if it's of `job`'s group, else a new one.
fn worker_for(
    worker: Option<Worker>,
    job: &Job,
    slot: &Slot<'_>,
    shared: &Shared,
) -> Option<Worker> {
    if worker.as_ref().is_some_and(|w| w.group == job.group) {
        return worker;
    }
    halted(worker);
    Worker::start(&slot.groups[job.group], job.group)
        .map_err(|why| note(shared, format!("{} wasn't searched: {why}", job.name)))
        .ok()
}

pub(super) fn note(shared: &Shared, said: String) {
    if let Ok(mut searched) = shared.searched.lock() {
        searched.notes.push(said);
    }
}

/// One `FUZZ`, read to its end: how it went; none when the worker is no longer there.
fn searched_one(
    worker: &mut Worker,
    job: &Job,
    slot: usize,
    shared: &Shared,
    (seed, millis, tries): (u64, u128, Option<u64>),
) -> Option<Went> {
    let (seed, millis) = (format!("{seed:#x}"), millis.to_string());
    let mut fields = vec!["FUZZ", &job.id, &job.test, &seed, &millis];
    let exactly = tries
        .filter(|_| worker.takes_tries)
        .map(|tries| tries.to_string());
    fields.extend(exactly.as_deref());
    if !worker.send(&fields) {
        ended(worker, job, shared);
        return None;
    }
    set_now(
        shared,
        slot,
        Now {
            searching: job.name.clone(),
            ..Now::default()
        },
    );
    let mut stopped = false;
    loop {
        match worker.lines.recv_timeout(Duration::from_millis(250)) {
            Ok(line) => {
                let fields: Vec<&str> = line.split('\t').collect();
                if let Some(done) = answered(&fields, job, slot, shared) {
                    set_now(shared, slot, Now::default());
                    return Some(done);
                }
                // A worker that takes the tries stops itself, at exactly that many.
                let past = !worker.takes_tries
                    && tries.is_some_and(|limit| {
                        shared.now.lock().is_ok_and(|now| now[slot].tries >= limit)
                    });
                if past && !stopped {
                    stopped = worker.send(&["STOP"]);
                }
            }
            Err(RecvTimeoutError::Timeout) => {
                if stopping(shared) && !stopped {
                    stopped = worker.send(&["STOP"]);
                }
            }
            Err(RecvTimeoutError::Disconnected) => {
                set_now(shared, slot, Now::default());
                ended(worker, job, shared);
                return None;
            }
        }
    }
}

pub(super) fn set_now(shared: &Shared, slot: usize, now: Now) {
    if let Ok(mut all) = shared.now.lock() {
        all[slot] = now;
    }
}

/// What one line of the worker's says of the search: `None` while it goes on; once it's over, how
/// it went.
pub(super) fn answered(fields: &[&str], job: &Job, slot: usize, shared: &Shared) -> Option<Went> {
    let number = |at: usize| number(fields, at);
    if fields.first() == Some(&"PROGRESS") {
        let counts = shared
            .searched
            .lock()
            .is_ok_and(|searched| !searched.unguided());
        let now = Now {
            tries: number(1),
            branches: counts.then(|| (number(5), number(6))),
            kept: number(3),
            searching: job.name.clone(),
        };
        set_now(shared, slot, now);
        return None;
    }
    let last = shared.now.lock().ok().and_then(|now| now[slot].branches);
    let mut searched = shared.searched.lock().ok()?;
    let went = match fields.first().copied() {
        Some("FOUND") => {
            let counterexample = found(&mut searched, fields, last);
            shared.met(&mut searched, shared.found(job, counterexample));
            Went::Over
        }
        Some("SEARCHED") => {
            searched.tries += number(1);
            searched.valid = Some(searched.valid.unwrap_or(0) + number(2));
            searched.kept += number(3);
            reached(&mut searched, Some((number(4), number(5))));
            Went::ToItsEnd
        }
        Some(said @ ("NOT-A-PROPERTY" | "UNSTARTED" | "ERROR")) => {
            not_searched(&mut searched, said, fields.get(1).unwrap_or(&""), job);
            Went::Over
        }
        _ => return None,
    };
    Some(went)
}

fn number(fields: &[&str], at: usize) -> u64 {
    fields
        .get(at)
        .and_then(|n| n.parse::<u64>().ok())
        .unwrap_or(0)
}

/// What a worker says before why, of a property that failed before its search.
const BEFORE: &str = " failed before its search";

/// A search that didn't run, said as a note; or a property that already failed.
fn not_searched(searched: &mut Searched, said: &str, why: &str, job: &Job) {
    let note = match said {
        "NOT-A-PROPERTY" => format!("{} isn't a property: it never called forAll", job.name),
        "UNSTARTED" => format!("{} didn't start: {why}", job.name),
        _ => {
            if let Some((_, said)) = why.split_once(BEFORE) {
                searched.already.push(Already {
                    id: job.id.clone(),
                    name: job.name.clone(),
                    said: said.trim_start_matches(": ").to_string(),
                });
                return;
            }
            format!("the search of {} went wrong: {why}", job.name)
        }
    };
    searched.notes.push(note);
}

/// A counterexample `FOUND`: the tries it took and the branches the search had reached, counted,
/// and its id, when it was saved.
fn found(searched: &mut Searched, fields: &[&str], last: Option<(u64, u64)>) -> Option<String> {
    searched.tries += number(fields, 2);
    reached(searched, last);
    fields
        .get(1)
        .filter(|id| **id != "-")
        .map(|id| (*id).to_string())
}

/// The most branches any search reached, of the most loaded.
/// The branches a search `said` it reached, of those loaded, the most any said; none where the
/// search counts none, unguided.
fn reached(searched: &mut Searched, said: Option<(u64, u64)>) {
    if searched.unguided() {
        return;
    }
    if let Some((reached, loaded)) = said {
        searched.reached = searched.reached.max(Some(reached));
        searched.loaded = searched.loaded.max(Some(loaded));
    }
}

/// The worker ended in the middle of a search: a hang, with its input written, or a crash.
fn ended(worker: &mut Worker, job: &Job, shared: &Shared) {
    let status = worker.child.wait().ok().and_then(|status| status.code());
    let files = worker.files.clone();
    let Ok(mut searched) = shared.searched.lock() else {
        return;
    };
    let kind = if status == Some(3) { "hang" } else { "crash" };
    let written = newest(&files.join("fuzz"), kind);
    match (kind, written) {
        ("hang", Some(file)) => {
            shared.met(&mut searched, Met::Hung(job.id.clone(), file));
        }
        (_, Some(file)) => {
            searched.crashes.push(file);
            searched
                .notes
                .push(format!("the worker ended in the middle of {}", job.name));
        }
        (_, None) => searched.notes.push(format!(
            "the worker ended in the middle of {}, and left no input behind",
            job.name
        )),
    }
}

/// The newest input written as `fuzz/<kind>-…`, a hang's or a crash's, under `files`,
/// proptastic's directory, since `since`, or stamped a little before it, as a file system's clock lags the system's.
pub(super) fn left_since(files: &Path, kind: &str, since: SystemTime) -> Option<PathBuf> {
    let since = since.checked_sub(swiftpm::STAMPED_EARLY).unwrap_or(since);
    newest(&files.join("fuzz"), kind).filter(|file| {
        let modified = file.metadata().and_then(|metadata| metadata.modified());
        modified.is_ok_and(|modified| modified.duration_since(since).is_ok())
    })
}

/// The newest file in `dir` named `<kind>-…`.
fn newest(dir: &Path, kind: &str) -> Option<PathBuf> {
    std::fs::read_dir(dir)
        .ok()?
        .filter_map(Result::ok)
        .filter(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .starts_with(&format!("{kind}-"))
        })
        .max_by_key(|entry| entry.metadata().and_then(|m| m.modified()).ok())
        .map(|entry| entry.path())
}

/// A fresh seed for a search.
pub fn seed() -> u64 {
    use std::hash::{BuildHasher as _, Hasher as _};
    let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
    hasher.write_u128(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|since| since.as_nanos())
            .unwrap_or_default(),
    );
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A group whose worker is `sh -c script`, run in a scratch directory of its own, `name`.
    #[cfg(unix)]
    fn group_of(name: &str, script: &str) -> (Group, PathBuf) {
        let dir =
            std::env::temp_dir().join(format!("proptastic-guided-{}-{name}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        let group = Group {
            module: Module {
                dir: dir.clone(),
                files: dir.join("files"),
                path: ":".to_string(),
            },
            task: None,
            command: ["sh", "-c", script].map(str::to_string).to_vec(),
            shown: String::new(),
            on: String::new(),
            records: true,
        };
        (group, dir)
    }

    #[test]
    fn a_worker_takes_the_tries_when_its_ready_says_so() {
        for (ready, takes) in [
            ("READY\t1.1.0\t1\t25\tpoints,coverage\ttries", true),
            ("READY\t1.1.0\t1\t25\tpoints,coverage", false),
            ("READY\t1.1.0\t1\t25\tpoints,coverage\tother", false),
            ("READY\ttries", false),
        ] {
            assert_eq!(takes_tries(ready), takes, "{ready}");
        }
    }

    #[test]
    fn a_find_keeps_the_most_branches_the_search_had_reached() {
        let mut searched = Searched {
            tries: 100,
            reached: Some(7),
            loaded: Some(50),
            ..Searched::default()
        };
        // The last PROGRESS said 12 of 40 branches: more reached than before, fewer loaded.
        let id = found(&mut searched, &["FOUND", "c0ffee", "17"], Some((12, 40)));
        assert_eq!(searched.tries, 117);
        assert_eq!((searched.reached, searched.loaded), (Some(12), Some(50)));
        assert_eq!(id.as_deref(), Some("c0ffee"));
    }

    /// An unguided search counts no branches, at its find either.
    #[test]
    fn an_unguided_search_counts_no_branches() {
        let mut searched = Searched {
            apps: Some(crate::fuzz::Apps::Unguided("why".to_string())),
            ..Searched::default()
        };
        found(&mut searched, &["FOUND", "c0ffee", "17"], Some((12, 40)));
        assert_eq!(searched.tries, 17);
        assert_eq!((searched.reached, searched.loaded), (None, None));
    }

    /// The tests that start a process or wait on the clock: the end-to-end tier.
    mod e2e;
}
