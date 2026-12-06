//! The coverage-guided search on a Rust project, as the Rust edition's `search` binding (E21) has
//! it: there's no worker, as the test binary is the process that searches (decision 69's loop in
//! `check`), so fuzz builds the test targets that hold the properties with coverage counters and
//! arms one property in each process it starts.
//!
//! The build is cargo's, `cargo test --no-run` of each property's package and target alone, with
//! proptastic itself as its `RUSTC_WORKSPACE_WRAPPER` ([`wrap`]): the probes' wrapper rules add
//! sanitizer coverage at level 3, with inline 8-bit counters, the PC table and trace-compares, to
//! the workspace's own crates, never to build scripts, proc macros or `proptastic-probes` (E22).
//! It has a target directory of its own, `target/proptastic/fuzz`, as cargo fingerprints the
//! wrapper's path but not what it adds. A binary cargo builds beside the tests that doesn't
//! depend on the library is handed the probes' rlib to link, built first and found in cargo's
//! JSON.
//!
//! Each property then runs in a process of its own, `<binary> <path> --exact --nocapture` in its
//! package's directory, as the counters are the process's: `PROPTASTIC_FUZZ` its id,
//! `PROPTASTIC_FUZZ_SEED` a fresh seed, `PROPTASTIC_BUDGET` its share of `--for`, and `STOP` on its
//! stdin when the search ends early. It answers in protocol 1's words (R15), read as a worker's
//! are. `--workers=N` runs N at once, each on its own properties.
//!
//! Where it can't search, it says why, and fuzz runs rounds of the plain test binaries
//! ([`super::binaries`]): the build with the counters failed, a `RUSTC_WORKSPACE_WRAPPER` of the
//! person's own is set, or the first binary said `NOT-READY`.

use std::collections::VecDeque;
use std::ffi::{OsStr, OsString};
use std::io::{BufRead as _, BufReader, Read, Write as _};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use proptastic_hosts::cargo::{self, Cargo};
use proptastic_hosts::process::{self, Output, Ran, Variable};
use proptastic_probes::wrapper;

use super::binaries::{self, Target};
use super::guided::{self, Job, Shared};
use super::live::{Live, Now};
use super::{Asked, Plan, Searched};
use crate::failure::Failure;
use crate::select;

/// Set, to the probes' rlib or empty, when proptastic runs as cargo's `RUSTC_WORKSPACE_WRAPPER`.
pub const WRAPPING: &str = "PROPTASTIC_FUZZ_WRAPPING";

/// cargo's variable for a wrapper of the workspace's own crates.
const WRAPPER: &str = "RUSTC_WORKSPACE_WRAPPER";

/// The target directory the binaries with coverage counters are built in, in the workspace's.
pub const TARGET: &str = "proptastic/fuzz";

/// How long a test binary may take to end once it's answered, or been told to stop.
const ENDING: Duration = Duration::from_secs(10);

/// How often the search is looked at.
const POLL: Duration = Duration::from_millis(200);

/// What the coverage-guided search came to: what it searched, or why it couldn't, so fuzz runs
/// rounds instead.
pub enum Guided {
    Searched(Box<Searched>),
    Rounds(String),
}

/// Runs rustc as cargo asked, `args` being rustc's path then its own: with the coverage flags where
/// the wrapper's rules add them, and, for a binary, `rlib`, the probes', to link, unless it's
/// empty. Its exit is rustc's.
pub fn wrap(args: &[OsString], rlib: &OsStr) -> u8 {
    let link = args
        .get(1..)
        .filter(|_| !rlib.is_empty())
        .and_then(|own| wrapper::link_arg(own, Path::new(rlib)));
    let Some(mut rustc) = wrapper::rustc(args.iter().cloned()) else {
        let _ = writeln!(
            std::io::stderr(),
            "proptastic: fuzz runs this as cargo's {WRAPPER}, with rustc's path first."
        );
        return 2;
    };
    rustc.args(link);
    match rustc.status() {
        Ok(status) => status
            .code()
            .and_then(|code| u8::try_from(code).ok())
            .unwrap_or(1),
        Err(error) => {
            let _ = writeln!(std::io::stderr(), "proptastic: couldn't run rustc: {error}");
            2
        }
    }
}

/// Searches `plan`'s properties in test binaries `cargo` builds with coverage counters; or why it
/// can't.
pub fn search(plan: &Plan<'_>, cargo: &Cargo, asked: &Asked<'_>) -> Result<Guided, Failure> {
    if let Some(theirs) = asked.environment.get(WRAPPER) {
        return Ok(Guided::Rounds(format!(
            "{WRAPPER} is set, to {theirs}, and the coverage counters need proptastic's own"
        )));
    }
    let mut searched = Searched {
        valid: Some(0),
        reached: Some(0),
        loaded: Some(0),
        ..Searched::default()
    };
    let binaries = match built(plan, cargo, asked, &mut searched) {
        Ok(binaries) => binaries,
        Err(Unbuilt::Why(why)) => return Ok(Guided::Rounds(why)),
        Err(Unbuilt::Stopped) => return Ok(Guided::Searched(Box::new(searched))),
    };
    let targets = binaries::targets(plan, cargo, &binaries, asked, &mut searched)?;
    Ok(searching(plan, &targets, searched, asked))
}

/// Why the binaries with counters weren't built.
enum Unbuilt {
    Why(String),
    Stopped,
}

/// The test binaries with coverage counters, built. A binary cargo builds beside the tests that
/// doesn't depend on the library can't link the callbacks, so when the build fails, and made the
/// probes' rlib as it went on past the failure, it's built again with the rlib handed to the
/// linker of each binary: only the binaries that failed are built again.
fn built(
    plan: &Plan<'_>,
    cargo: &Cargo,
    asked: &Asked<'_>,
    searched: &mut Searched,
) -> Result<Vec<cargo::Binary>, Unbuilt> {
    let target = cargo.workspace.target.join(TARGET);
    let ours = std::env::current_exe()
        .map_err(|error| Unbuilt::Why(format!("proptastic can't find its own program: {error}")))?;
    let chosen: Vec<_> = plan.chosen.iter().map(|(module, p)| (module, p)).collect();
    let building = cargo.covered_binaries(&chosen, &target, &asked.line.build);
    if !streams(asked) {
        let shown = building.shown(&asked.environment.cwd);
        let _ = writeln!(std::io::stderr(), "proptastic: building {shown}");
    }
    let said = match ran_build(&building, &ours, None, asked, searched)? {
        Ok(said) => said,
        Err((said, last)) => {
            let rlib = cargo::rlib(&said, cargo::PROBES).ok_or_else(|| failed(&last))?;
            ran_build(&building, &ours, Some(&rlib), asked, searched)?
                .map_err(|(_, last)| failed(&last))?
        }
    };
    Ok(cargo::binaries(&said, &cargo.workspace.packages))
}

/// The build with coverage counters failed, as its `last` error says.
fn failed(last: &str) -> Unbuilt {
    Unbuilt::Why(format!("the build with coverage counters failed: {last}"))
}

/// `building` run with `ours` as its wrapper, handing binaries `rlib`: what it said; or, when it
/// failed, that and the line that says why. Its output is kept, as a build that fails is said as
/// why fuzz runs rounds.
fn ran_build(
    building: &proptastic_hosts::Invocation,
    ours: &Path,
    rlib: Option<&Path>,
    asked: &Asked<'_>,
    searched: &mut Searched,
) -> Result<Result<String, (String, String)>, Unbuilt> {
    let shown = building.shown(&asked.environment.cwd);
    let variables = [
        Variable::Set(WRAPPER.to_string(), ours.display().to_string()),
        Variable::Set(
            WRAPPING.to_string(),
            rlib.map(|rlib| rlib.display().to_string())
                .unwrap_or_default(),
        ),
    ];
    let (ran, said) = process::read(building, &variables, Output::Kept)
        .map_err(|error| Unbuilt::Why(format!("couldn't run {shown}: {error}")))?;
    searched.ran = shown;
    if tastic_terminal::stopping() {
        return Err(Unbuilt::Stopped);
    }
    Ok(if ran.passed() {
        Ok(said)
    } else {
        Err((said, last_error(&ran.tail).to_string()))
    })
}

/// The line of a failed build's last lines that says why: its last error, else its last line.
fn last_error(tail: &[String]) -> &str {
    tail.iter()
        .rev()
        .find(|line| line.trim_start().starts_with("error"))
        .or(tail.last())
        .map_or("it said nothing", |line| line.trim())
}

/// Whether the answer streams, as an agent's or JSON lines, with nothing else said on stderr.
fn streams(asked: &Asked<'_>) -> bool {
    matches!(asked.said.format, "agent" | "jsonl")
}

/// What every slot shares: the search so far, as a worker's, and whether a binary has started a
/// search, or said it can't.
struct Covered {
    shared: Shared,
    started: AtomicBool,
    not_ready: Mutex<Option<String>>,
}

/// One slot's share of the search: the targets it searches in turn, and how long and how far
/// each search goes.
struct Slot<'a> {
    index: usize,
    jobs: Vec<(Job, &'a Target<'a>)>,
    share: Option<Duration>,
    tries: Option<u64>,
}

/// Searches each of `targets` in a process of its own, `--workers` at once, showing how it goes.
fn searching(
    plan: &Plan<'_>,
    targets: &[Target<'_>],
    searched: Searched,
    asked: &Asked<'_>,
) -> Guided {
    let workers = plan.workers.min(targets.len()).max(1);
    let covered = Covered {
        shared: Shared {
            searched: Mutex::new(searched),
            now: Mutex::new(vec![Now::default(); workers]),
            stop: AtomicBool::new(false),
        },
        started: AtomicBool::new(false),
        not_ready: Mutex::new(None),
    };
    let slots = slots(plan, targets, workers);
    let mut live = Live::new(plan.live, plan.budget).with_tab(plan.tab);
    let mut said = false;
    std::thread::scope(|scope| {
        let handles: Vec<_> = slots
            .iter()
            .map(|slot| scope.spawn(|| run_slot(slot, &covered, asked)))
            .collect();
        while handles.iter().any(|handle| !handle.is_finished()) {
            if !said && covered.started.load(Ordering::Relaxed) {
                live.clear();
                say_first_line(plan, workers, asked);
                said = true;
            }
            live.show(&guided::totals(&covered.shared));
            std::thread::sleep(POLL);
        }
    });
    live.clear();
    if !said && covered.started.load(Ordering::Relaxed) {
        say_first_line(plan, workers, asked);
    }
    let mut searched = take(&covered.shared.searched);
    searched.elapsed = live.elapsed();
    match take(&covered.not_ready) {
        Some(why) if searched.found.is_none() && searched.before.is_none() => Guided::Rounds(why),
        _ => Guided::Searched(Box::new(searched)),
    }
}

/// What `held` holds, taken out.
fn take<T: Default>(held: &Mutex<T>) -> T {
    std::mem::take(&mut *held.lock().unwrap_or_else(PoisonError::into_inner))
}

/// `targets` dealt to `workers` slots in turn, each with its share of `--for`.
fn slots<'a>(plan: &Plan<'_>, targets: &'a [Target<'a>], workers: usize) -> Vec<Slot<'a>> {
    (0..workers)
        .map(|index| {
            let jobs: Vec<(Job, &Target<'_>)> = targets
                .iter()
                .enumerate()
                .skip(index)
                .step_by(workers)
                .map(|(at, target)| (job(target, at), target))
                .collect();
            let each = u32::try_from(jobs.len().max(1)).unwrap_or(u32::MAX);
            Slot {
                index,
                jobs,
                share: plan.budget.map(|budget| budget / each),
                tries: plan.tries,
            }
        })
        .collect()
}

/// The search of `target`, the `at`th, as a worker's job.
fn job(target: &Target<'_>, at: usize) -> Job {
    let (_, path) = target
        .property
        .id
        .split_once(' ')
        .unwrap_or(("", &target.property.id));
    Job {
        id: target.property.id.clone(),
        test: path.to_string(),
        name: select::header(target.property),
        group: at,
    }
}

/// The first line: that the search is coverage-guided, in which crates, and how.
fn say_first_line(plan: &Plan<'_>, workers: usize, asked: &Asked<'_>) {
    if streams(asked) {
        return;
    }
    let (noun, each) = if workers == 1 {
        ("worker", "a test binary")
    } else {
        ("workers", "each a test binary")
    };
    let _ = writeln!(
        std::io::stderr(),
        "fuzz: coverage-guided, counting branches in {}: {workers} {noun}, {each} built with \
         coverage counters",
        super::crates(&plan.cover)
    );
}

/// Each of the slot's targets searched in turn, for its share of `--for`, or a minute at a time
/// round and round until stopped. A target that can't be searched is searched no more.
fn run_slot(slot: &Slot<'_>, covered: &Covered, asked: &Asked<'_>) {
    let mut left: Vec<&(Job, &Target<'_>)> = slot.jobs.iter().collect();
    let rounds = if slot.share.is_some() { 1 } else { usize::MAX };
    for _ in 0..rounds {
        let mut index = 0;
        while index < left.len() {
            if guided::stopping(&covered.shared) {
                return;
            }
            let (job, target) = left[index];
            if searched_one(job, target, slot, covered, asked) {
                index += 1;
            } else {
                left.remove(index);
            }
        }
        if left.is_empty() {
            return;
        }
    }
}

/// One search of `target`, in a process of its own, read to its end: whether to search it again.
fn searched_one(
    job: &Job,
    target: &Target<'_>,
    slot: &Slot<'_>,
    covered: &Covered,
    asked: &Asked<'_>,
) -> bool {
    let share = slot.share.unwrap_or(super::SLICE);
    let invocation = armed(target);
    let shown = binaries::shown(&invocation, &asked.environment.cwd);
    let variables = variables(target, share, slot.tries);
    let mut running = match Running::start(&invocation, &variables) {
        Ok(running) => running,
        Err(error) => {
            guided::note(
                &covered.shared,
                format!(
                    "{} wasn't searched: couldn't run {shown}: {error}",
                    job.name
                ),
            );
            return false;
        }
    };
    let searching = Now {
        searching: job.name.clone(),
        ..Now::default()
    };
    guided::set_now(&covered.shared, slot.index, searching);
    let heard = heard(&mut running, job, slot, covered, share);
    guided::set_now(&covered.shared, slot.index, Now::default());
    let ran = running.finish();
    match heard {
        Heard::Answered => true,
        Heard::NotReady(why) => not_ready(covered, job, why),
        Heard::Overran => {
            guided::note(
                &covered.shared,
                binaries::overran_note(target, share, asked),
            );
            false
        }
        Heard::Ended { started } => ended(covered, target, ran, started, shown),
    }
}

/// How a test binary's search went.
enum Heard {
    /// It said how its search ended.
    Answered,
    /// It said it can't search, and why.
    NotReady(String),
    /// It ran past its share, and was stopped.
    Overran,
    /// It ended without saying how its search ended; whether it had started one.
    Ended { started: bool },
}

/// What `running` says of `job`'s search, read until it's over: `STOP` sent when every search
/// should stop, and the process stopped when it runs well past its `share`.
fn heard(
    running: &mut Running,
    job: &Job,
    slot: &Slot<'_>,
    covered: &Covered,
    share: Duration,
) -> Heard {
    let mut deadline = Instant::now() + share + binaries::OVERRUN.max(share);
    let mut started = false;
    let mut told = false;
    loop {
        match running.lines.recv_timeout(POLL) {
            Ok(line) if !line.contains('\t') => running.held(line),
            Ok(line) => {
                let fields: Vec<&str> = line.split('\t').collect();
                started |= fields[0] == "STARTED";
                if let Some(heard) = answer(&fields, job, slot, covered) {
                    running.kill_unless_answered(&heard);
                    return heard;
                }
            }
            Err(RecvTimeoutError::Timeout) => {
                if guided::stopping(&covered.shared) && !told {
                    told = running.stop();
                    deadline = deadline.min(Instant::now() + ENDING);
                }
                if Instant::now() >= deadline {
                    running.kill();
                    return Heard::Overran;
                }
            }
            Err(RecvTimeoutError::Disconnected) => return Heard::Ended { started },
        }
    }
}

/// What one of a binary's answers says of `job`'s search: `None` while it goes on.
fn answer(fields: &[&str], job: &Job, slot: &Slot<'_>, covered: &Covered) -> Option<Heard> {
    match fields[0] {
        "STARTED" => {
            covered.started.store(true, Ordering::Relaxed);
            None
        }
        "NOT-READY" => Some(Heard::NotReady(fields[1..].join(" "))),
        _ => guided::answered(fields, job, slot.index, &covered.shared).map(|_| Heard::Answered),
    }
}

/// A binary said `NOT-READY`: before any search started, every search ends and fuzz runs rounds;
/// after, this property is said and searched no more.
fn not_ready(covered: &Covered, job: &Job, why: String) -> bool {
    if covered.started.load(Ordering::Relaxed) {
        guided::note(
            &covered.shared,
            format!("{} wasn't searched: {why}", job.name),
        );
    } else {
        let mut said = covered
            .not_ready
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        said.get_or_insert(why);
        covered.shared.stop.store(true, Ordering::Relaxed);
    }
    false
}

/// A test binary ended without saying how its search ended: stopped by Ctrl-C, a property it
/// never armed, or a failure of its own, which ends the search.
fn ended(covered: &Covered, target: &Target<'_>, ran: Ran, started: bool, shown: String) -> bool {
    if tastic_terminal::stopping() {
        return false;
    }
    if !started && ran.passed() {
        guided::note(&covered.shared, binaries::silent_note(target.property));
        return false;
    }
    let mut searched = covered
        .shared
        .searched
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let what = format!(
        "the test binary of {} failed",
        select::header(target.property)
    );
    searched.host_failed.get_or_insert((what, ran.tail));
    searched.ran = shown;
    covered.shared.stop.store(true, Ordering::Relaxed);
    false
}

/// How `target`'s test binary runs its property armed: alone and exact, its output not captured.
fn armed(target: &Target<'_>) -> proptastic_hosts::Invocation {
    let mut invocation = target.invocation.clone();
    invocation.args.push("--nocapture".to_string());
    invocation
}

/// The variables an armed test binary runs with: the property armed with a fresh seed, its
/// `share`, `--tries` when it's given, proptastic's directory, and what cargo tells a test.
fn variables(target: &Target<'_>, share: Duration, tries: Option<u64>) -> Vec<Variable> {
    let set = |name: &str, value: String| Variable::Set(name.to_string(), value);
    let tries = match tries {
        Some(tries) => set(
            "PROPTASTIC_TRIES",
            tries.min(u64::from(u32::MAX)).to_string(),
        ),
        None => Variable::Removed("PROPTASTIC_TRIES".to_string()),
    };
    let mut variables = vec![
        set("PROPTASTIC_FUZZ", target.property.id.clone()),
        set("PROPTASTIC_FUZZ_SEED", format!("{:#x}", guided::seed())),
        set(
            "PROPTASTIC_BUDGET",
            format!("{}ms", share.as_millis().max(100)),
        ),
        tries,
        set("PROPTASTIC_COMMANDS", "proptastic".to_string()),
        Variable::Removed("PROPTASTIC_EVENTS".to_string()),
        set("PROPTASTIC_DIR", target.module.files.display().to_string()),
    ];
    variables.extend(binaries::as_cargo_runs(target));
    variables
}

/// An armed test binary, running: its stdin for `STOP`, its stdout's lines as they come, and the
/// last lines of what else it said.
struct Running {
    child: Child,
    stdin: Option<ChildStdin>,
    lines: Receiver<String>,
    tail: std::sync::Arc<Mutex<VecDeque<String>>>,
    /// What reads its stderr into the tail.
    errors: Option<std::thread::JoinHandle<()>>,
}

impl Running {
    /// Starts `invocation` with `variables` on top of this process's own, in a process group of
    /// its own, so a person's Ctrl-C reaches fuzz, which sends `STOP`, and not the binary.
    fn start(
        invocation: &proptastic_hosts::Invocation,
        variables: &[Variable],
    ) -> std::io::Result<Running> {
        let Some((program, rest)) = invocation.program.split_first() else {
            return Err(std::io::Error::other("no program to run"));
        };
        let mut command = Command::new(program);
        command
            .args(rest)
            .args(&invocation.args)
            .current_dir(&invocation.dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        for variable in variables {
            match variable {
                Variable::Set(name, value) => command.env(name, value),
                Variable::Removed(name) => command.env_remove(name),
            };
        }
        let mut child = command.spawn()?;
        let tail = std::sync::Arc::default();
        let (send, lines) = std::sync::mpsc::channel();
        if let Some(stdout) = child.stdout.take() {
            std::thread::spawn(move || {
                BufReader::new(stdout)
                    .lines()
                    .map_while(Result::ok)
                    .map(|line| send.send(line))
                    .take_while(Result::is_ok)
                    .for_each(drop);
            });
        }
        let errors = child.stderr.take().map(|stderr| {
            let tail = std::sync::Arc::clone(&tail);
            std::thread::spawn(move || hold(stderr, &tail))
        });
        Ok(Running {
            stdin: child.stdin.take(),
            child,
            lines,
            tail,
            errors,
        })
    }

    /// Keeps `line` among the last it said.
    fn held(&self, line: String) {
        keep(&self.tail, line);
    }

    /// Sends `STOP`: whether it was sent.
    fn stop(&mut self) -> bool {
        self.stdin
            .as_mut()
            .is_some_and(|stdin| writeln!(stdin, "STOP").is_ok() && stdin.flush().is_ok())
    }

    fn kill(&mut self) {
        let _ = self.child.kill();
    }

    /// Stops it at once when it can't search, as it would run its tries as a round; one that
    /// answered ends of itself.
    fn kill_unless_answered(&mut self, heard: &Heard) {
        if matches!(heard, Heard::NotReady(_)) {
            self.kill();
        }
    }

    /// How it ended, once it has, stopped when it takes longer than it should, with its last
    /// lines once its stderr is read to its end: a process it started may hold that open, so not
    /// for longer than a second.
    fn finish(mut self) -> Ran {
        drop(self.stdin.take());
        let ending = Instant::now() + ENDING;
        while matches!(self.child.try_wait(), Ok(None)) && Instant::now() < ending {
            std::thread::sleep(Duration::from_millis(20));
        }
        self.kill();
        let status = self.child.wait().ok();
        let read = Instant::now() + Duration::from_secs(1);
        while self
            .errors
            .as_ref()
            .is_some_and(|errors| !errors.is_finished())
            && Instant::now() < read
        {
            std::thread::sleep(Duration::from_millis(10));
        }
        let tail = self.tail.lock().unwrap_or_else(PoisonError::into_inner);
        Ran {
            exit: status.and_then(|status| status.code()),
            tail: tail.iter().cloned().collect(),
        }
    }
}

/// Reads `stream` to its end, keeping its last lines in `tail`.
fn hold(stream: impl Read, tail: &Mutex<VecDeque<String>>) {
    for line in BufReader::new(stream).lines().map_while(Result::ok) {
        keep(tail, line);
    }
}

/// Keeps `line` in `tail`, the oldest let go past [`process::TAIL`].
fn keep(tail: &Mutex<VecDeque<String>>, line: String) {
    let mut held = tail.lock().unwrap_or_else(PoisonError::into_inner);
    if held.len() == process::TAIL {
        held.pop_front();
    }
    held.push_back(line);
}

#[cfg(test)]
mod tests;
