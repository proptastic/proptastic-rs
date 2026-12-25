//! The armed test binaries, run: each property in a process of its own, `--workers` at once, a
//! scoped thread for each worker, its answers in protocol 1's words read as a worker's are
//! ([`guided`]'s), `STOP` on its stdin when every search should stop, and the process stopped when
//! it runs well past its share or doesn't end once it's told to.

use std::collections::VecDeque;
use std::io::{BufRead as _, BufReader, Read, Write as _};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SendError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime};

use proptastic_hosts::Invocation;
use proptastic_hosts::process::{self, Ran, Variable};

use super::Guided;
use crate::fuzz::binaries::{self, Target};
use crate::fuzz::guided::{self, Job, Met, Shared};
use crate::fuzz::live::{Live, Now};
use crate::fuzz::opening::{Search, searching as searching_said};
use crate::fuzz::seeds::Stream;
use crate::fuzz::turns::{self, Time, Went};
use crate::fuzz::{Apps, Plan, Searched, rounds};
use crate::select;
use crashed::Killed;

/// How the search speaks: whether its answer streams, with nothing else on stderr; where it was
/// typed, from which a command is shown; and the directory as typed, after a command it offers.
pub(in crate::fuzz) struct Talk {
    pub(in crate::fuzz) streams: bool,
    pub(in crate::fuzz) cwd: PathBuf,
    pub(in crate::fuzz) dir: String,
}

/// How long the search waits on a test binary.
#[derive(Debug, Clone, Copy)]
pub(in crate::fuzz) struct Timing {
    /// How often it looks at the binaries, and draws the line.
    pub(in crate::fuzz) poll: Duration,
    /// How long a binary may take to end once it's answered, or been told to stop.
    pub(in crate::fuzz) ending: Duration,
    /// How long a binary may run past its share, at least, before it's stopped.
    pub(in crate::fuzz) overrun: Duration,
}

impl Timing {
    pub(in crate::fuzz) const ACTUAL: Timing = Timing {
        poll: Duration::from_millis(200),
        ending: Duration::from_secs(10),
        overrun: binaries::OVERRUN,
    };
}

/// What every slot shares: the search so far, as a worker's, and whether a binary has started a
/// search, or said it can't.
struct Covered {
    shared: Shared,
    started: AtomicBool,
    not_ready: Mutex<Option<String>>,
}

impl Covered {
    fn new(shared: Shared) -> Covered {
        Covered {
            shared,
            started: AtomicBool::new(false),
            not_ready: Mutex::new(None),
        }
    }
}

/// One worker's share of the search: the targets it searches in turn, the time it has for them,
/// how far each search goes, whether a find goes into the corpus, its searches' seeds, and how
/// long it waits on a binary.
struct Slot<'a> {
    index: usize,
    jobs: Vec<(Job, &'a Target<'a>)>,
    time: Time,
    tries: Option<u64>,
    records: bool,
    seeds: Mutex<Stream>,
    timing: Timing,
}

impl Slot<'_> {
    /// The variables `target`'s next search runs with, for its `share`: with a find recorded in
    /// the corpus, unless the environment says whether to.
    fn variables(&self, target: &Target<'_>, share: Option<Duration>) -> Vec<Variable> {
        let seed = self
            .seeds
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .next_seed();
        let mut variables = variables(target, share, self.tries, seed);
        if self.records {
            variables.push(rounds::recorded());
        }
        variables
    }
}

/// Searches each of `targets` in a process of its own, `--workers` at once, showing how it goes on
/// the live line given with the timing:
/// what it searched, or why it couldn't, when the first binary said `NOT-READY`.
pub(in crate::fuzz) fn searching(
    plan: &Plan<'_>,
    targets: &[Target<'_>],
    searched: Searched,
    talk: &Talk,
    (mut live, timing): (Live, Timing),
) -> Guided {
    let workers = plan.workers.min(targets.len()).max(1);
    let covered = Covered::new(Shared::of(plan, searched, workers));
    let slots = slots(plan, targets, workers, timing);
    let opening = Opening {
        plan,
        workers,
        count: targets.len(),
    };
    let mut said = false;
    std::thread::scope(|scope| {
        let handles: Vec<_> = slots
            .iter()
            .map(|slot| scope.spawn(|| run_slot(slot, &covered, talk)))
            .collect();
        while handles.iter().any(|handle| !handle.is_finished()) {
            said = said || first_line(&covered, &mut live, &opening, talk);
            live.show(&guided::totals(&covered.shared));
            std::thread::sleep(timing.poll);
        }
    });
    live.clear();
    if !said {
        first_line(&covered, &mut live, &opening, talk);
    }
    let mut searched = take(&covered.shared.searched);
    searched.elapsed = live.elapsed();
    match take(&covered.not_ready) {
        Some(why) if searched.found.is_empty() && searched.already.is_empty() => {
            Guided::Rounds(why)
        }
        _ => Guided::Searched(Box::new(searched)),
    }
}

/// What the first two lines say of the search: its plan, its workers, and how many properties have
/// a test binary to be searched in.
struct Opening<'a> {
    plan: &'a Plan<'a>,
    workers: usize,
    count: usize,
}

/// Says the first line, and what's searched, once a binary has started its search: whether it was
/// said.
fn first_line(covered: &Covered, live: &mut Live, opening: &Opening<'_>, talk: &Talk) -> bool {
    if !covered.started.load(Ordering::Relaxed) {
        return false;
    }
    if !talk.streams {
        let (whole_binaries, apps) = covered
            .shared
            .searched
            .lock()
            .map_or((false, None), |searched| {
                (searched.whole_binaries, searched.apps.clone())
            });
        let Opening {
            plan,
            workers,
            count,
        } = *opening;
        let first = match apps {
            None => said_first(plan, workers, whole_binaries),
            Some(Apps::Covered(assemblies)) => covered_first(plan, workers, &assemblies),
            Some(Apps::Unguided(why)) => unguided_first(plan, workers, &why),
        };
        live.say(&first);
        live.say(&searching_said(plan, count, Search::Guided(workers)));
    }
    true
}

/// The first line: that the search is coverage-guided, in which crates, or their test binaries
/// where those can't tell proptastic's branches apart, and how.
fn said_first(plan: &Plan<'_>, workers: usize, whole_binaries: bool) -> String {
    let (noun, each) = if workers == 1 {
        ("worker", "a test binary")
    } else {
        ("workers", "each a test binary")
    };
    format!(
        "fuzz: coverage-guided, counting branches in {}: {workers} {noun}, {each} built with \
         coverage counters{}",
        crate::fuzz::counted_in(&plan.cover, whole_binaries),
        plan.seed_said()
    )
}

/// The first line of a search in the test apps, copies of them rewritten with probes: that it's
/// coverage-guided, counting branches in `assemblies`.
fn covered_first(plan: &Plan<'_>, workers: usize, assemblies: &str) -> String {
    let (noun, each) = apps(workers);
    format!(
        "fuzz: coverage-guided, counting branches in {assemblies}: {workers} {noun}, {each} \
         rewritten with probes{}",
        plan.seed_said()
    )
}

/// The first line of a search that counts no branches: that it's unguided, in the test
/// processes, and `why`.
fn unguided_first(plan: &Plan<'_>, workers: usize, why: &str) -> String {
    let (noun, each) = apps(workers);
    format!(
        "fuzz: unguided, in the test processes: {workers} {noun}, {each} drawing at random, as \
         {why}{}",
        plan.seed_said()
    )
}

/// What `workers` are, and what each runs: test apps.
fn apps(workers: usize) -> (&'static str, &'static str) {
    if workers == 1 {
        ("worker", "a test app")
    } else {
        ("workers", "each a test app")
    }
}

/// What `held` holds, taken out.
fn take<T: Default>(held: &Mutex<T>) -> T {
    std::mem::take(&mut *held.lock().unwrap_or_else(PoisonError::into_inner))
}

/// `targets` dealt to `workers` slots in turn, each with the whole of `--for` for its own and its
/// stream of seeds.
fn slots<'a>(
    plan: &Plan<'_>,
    targets: &'a [Target<'a>],
    workers: usize,
    timing: Timing,
) -> Vec<Slot<'a>> {
    (0..workers)
        .map(|index| {
            let jobs: Vec<(Job, &Target<'_>)> = targets
                .iter()
                .enumerate()
                .skip(index)
                .step_by(workers)
                .map(|(at, target)| (job(target, at), target))
                .collect();
            Slot {
                index,
                time: Time::of(plan),
                jobs,
                tries: plan.tries,
                records: plan.records,
                seeds: Mutex::new(Stream::of(plan.seed, index)),
                timing,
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

/// Each of the slot's targets searched in turn ([`turns`]).
fn run_slot(slot: &Slot<'_>, covered: &Covered, talk: &Talk) {
    turns::turns(
        &slot.jobs,
        slot.time,
        &covered.shared,
        |(job, target), share| searched_one((job, target), slot, share, covered, talk),
    );
}

/// One search of `target` for its `share`, in a process of its own, read to its end: how it went.
fn searched_one(
    (job, target): (&Job, &Target<'_>),
    slot: &Slot<'_>,
    share: Option<Duration>,
    covered: &Covered,
    talk: &Talk,
) -> Went {
    let invocation = armed(target);
    let shown = binaries::shown(&invocation, &talk.cwd);
    let variables = slot.variables(target, share);
    let began = SystemTime::now();
    let mut running = match Running::start(&invocation, &variables) {
        Ok(running) => running,
        Err(error) => {
            let said = format!(
                "{} wasn't searched: couldn't run {shown}: {error}",
                job.name
            );
            guided::note(&covered.shared, said);
            return Went::Over;
        }
    };
    let searching = Now {
        searching: job.name.clone(),
        ..Now::default()
    };
    guided::set_now(&covered.shared, slot.index, searching);
    let heard = heard(&mut running, job, slot, covered, share);
    let last = last_now(&covered.shared, slot.index);
    if matches!(heard, Heard::NotReady(_) | Heard::Overran) {
        running.kill();
    }
    let (ran, killed) = running.finish(slot.timing.ending);
    if heard.ended_mid_search()
        && ran.exit == Some(HUNG)
        && found_hang((job, target), covered, began)
    {
        guided::set_now(&covered.shared, slot.index, Now::default());
        return Went::Over;
    }
    let crash = Crash { job, killed, last };
    let found = heard.ended_mid_search()
        && found_crash(&crash, slot.index, covered, || {
            let unarmed = crashed::unarmed(variables);
            crashed::replayed(target, &target.invocation, &unarmed, began)
        });
    guided::set_now(&covered.shared, slot.index, Now::default());
    if found {
        return Went::Over;
    }
    match heard {
        Heard::Answered(went) => return went,
        Heard::NotReady(why) => not_ready(covered, job, why),
        Heard::Overran => {
            let said = binaries::overran_note(target, share.unwrap_or_default(), &talk.dir);
            guided::note(&covered.shared, said);
        }
        Heard::Ended { started } => {
            let crashed = started
                .then(|| guided::left_since(&target.module.files, "crash", began))
                .flatten();
            let input = crashed.map(|file| (crate::fuzz::shown(&file, &talk.cwd), file));
            ended(covered, target, ran, started, (shown, input));
        }
    }
    Went::Over
}

/// What a binary ends with when an input of its search ran past its limit, as a worker does.
const HUNG: i32 = 3;

/// Whether `job`'s binary, which `began` its search then and ended with [`HUNG`], left the input
/// that hung: met as the search's end.
fn found_hang((job, target): (&Job, &Target<'_>), covered: &Covered, began: SystemTime) -> bool {
    let Some(file) = guided::left_since(&target.module.files, "hang", began) else {
        return false;
    };
    let mut searched = covered
        .shared
        .searched
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let met = Met::Hung(job.id.clone(), file);
    covered.shared.met(&mut searched, met);
    true
}

/// What `slot`'s binary last said of its search: its last progress.
fn last_now(shared: &Shared, slot: usize) -> Now {
    shared
        .now
        .lock()
        .map(|now| now[slot].clone())
        .unwrap_or_default()
}

/// A binary that ended in the middle of `job`'s search: how it was killed, and the search's last
/// progress.
struct Crash<'a> {
    job: &'a Job,
    killed: Killed,
    last: Now,
}

/// Whether `crash` was a try that crashed the binary, replayed and reported by the library as the
/// search's find (S18), or as a failure the property already had: the tries up to it counted, and,
/// for a find, what killed the binary said. `replay` runs the binary once more for the property alone, unarmed, while
/// `slot`'s live line says so; not once the search is stopping, as when another find ended it.
fn found_crash(
    crash: &Crash<'_>,
    slot: usize,
    covered: &Covered,
    replay: impl FnOnce() -> Option<crashed::Replayed>,
) -> bool {
    if guided::stopping(&covered.shared) {
        return false;
    }
    let replaying = Now {
        searching: format!("replaying a crash of {}", crash.job.name),
        ..crash.last.clone()
    };
    guided::set_now(&covered.shared, slot, replaying);
    let Some(replayed) = replay() else {
        return false;
    };
    let mut searched = covered
        .shared
        .searched
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    // An older library's running file doesn't say the try's number: the last progress is the
    // nearest there is, and a crash before any progress names no try.
    let progressed = Some(crash.last.tries).filter(|tries| *tries > 0);
    let tries = replayed.tries.or(progressed);
    searched.tries += tries.unwrap_or_default();
    if let Some((reached, loaded)) = crash.last.branches {
        searched.reached = searched.reached.max(Some(reached));
        searched.loaded = searched.loaded.max(Some(loaded));
    }
    let met = covered.shared.found(crash.job, replayed.id.clone());
    if matches!(met, Met::Found(..)) {
        let said = crashed::said(&crash.job.name, crash.killed, tries, &replayed);
        searched.notes.push(said);
    }
    covered.shared.met(&mut searched, met);
    true
}

/// How a test binary's search went.
#[derive(Debug, PartialEq, Eq)]
enum Heard {
    /// It said how its search ended, which went so.
    Answered(Went),
    /// It said it can't search, and why.
    NotReady(String),
    /// It ran past its share, or didn't end once told to stop.
    Overran,
    /// It ended without saying how its search ended; whether it had started one.
    Ended { started: bool },
}

impl Heard {
    /// Whether the binary ended in the middle of its search, as a try that crashes it ends it.
    fn ended_mid_search(&self) -> bool {
        *self == Heard::Ended { started: true }
    }
}

/// What `running` says of `job`'s search, read until it's over: `STOP` sent when every search
/// should stop, and given up on when it runs well past its `share`; with no share, only once it's
/// told to stop.
fn heard(
    running: &mut Running,
    job: &Job,
    slot: &Slot<'_>,
    covered: &Covered,
    share: Option<Duration>,
) -> Heard {
    let timing = slot.timing;
    let mut deadline = share.map(|share| Instant::now() + share + timing.overrun.max(share));
    let mut started = false;
    let mut told = false;
    loop {
        match running.lines.recv_timeout(timing.poll) {
            Ok(line) if !line.contains('\t') => running.held(line),
            Ok(line) => {
                let fields: Vec<&str> = line.split('\t').collect();
                started |= fields[0] == "STARTED";
                if let Some(heard) = answer(&fields, job, slot, covered) {
                    return heard;
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Heard::Ended { started },
        }
        if !told && guided::stopping(&covered.shared) {
            told = running.stop();
            let ending = Instant::now() + timing.ending;
            deadline = Some(deadline.map_or(ending, |deadline| deadline.min(ending)));
        }
        if deadline
            .is_some_and(|deadline| deadline.saturating_duration_since(Instant::now()).is_zero())
        {
            return Heard::Overran;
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
        _ => guided::answered(fields, job, slot.index, &covered.shared).map(Heard::Answered),
    }
}

/// A binary said `NOT-READY`: before any search started, every search ends and fuzz runs rounds;
/// after, this property is said and searched no more.
fn not_ready(covered: &Covered, job: &Job, why: String) {
    if covered.started.load(Ordering::Relaxed) {
        let said = format!("{} wasn't searched: {why}", job.name);
        guided::note(&covered.shared, said);
    } else {
        let mut said = covered
            .not_ready
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        said.get_or_insert(why);
        covered.shared.stop.store(true, Ordering::Relaxed);
    }
}

/// A test binary ended without saying how its search ended: stopped by Ctrl-C, a property it
/// never armed, or a failure of its own, which ends the search: run as `shown`, on the `input` it
/// wrote as it crashed, if it did, said with its file.
fn ended(
    covered: &Covered,
    target: &Target<'_>,
    ran: Ran,
    started: bool,
    (shown, input): (String, Option<(String, PathBuf)>),
) {
    if tastic_terminal::stopping() {
        return;
    }
    if !started && ran.passed() {
        guided::note(&covered.shared, binaries::silent_note(target.property));
        return;
    }
    let mut searched = covered
        .shared
        .searched
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let header = select::header(target.property);
    let mut what = format!("the test binary of {header} failed");
    if let Some((file, path)) = input {
        what += &format!(
            " on an input of its search, which is in {file}, its choices in the corpus's form"
        );
        searched.crashes.push(path);
    }
    searched.host_failed.get_or_insert((what, ran.tail));
    searched.ran = shown;
    covered.shared.stop.store(true, Ordering::Relaxed);
}

/// How `target`'s test binary runs its property armed: alone and exact, its output not captured.
fn armed(target: &Target<'_>) -> Invocation {
    let mut invocation = target.invocation.clone();
    invocation.args.extend(target.armed.iter().cloned());
    invocation
}

/// The variables an armed test binary runs with: the property armed with its search's `seed`, its
/// `share` when it has one, `--tries` when it's given, proptastic's directory, and what cargo
/// tells a test.
fn variables(
    target: &Target<'_>,
    share: Option<Duration>,
    tries: Option<u64>,
    seed: u64,
) -> Vec<Variable> {
    let set = |name: &str, value: String| Variable::Set(name.to_string(), value);
    let tries = match tries {
        Some(tries) => set(
            "PROPTASTIC_TRIES",
            tries.min(u64::from(u32::MAX)).to_string(),
        ),
        None => Variable::Removed("PROPTASTIC_TRIES".to_string()),
    };
    let budget = match share {
        Some(share) => set(
            "PROPTASTIC_BUDGET",
            format!("{}ms", share.as_millis().max(100)),
        ),
        None => Variable::Removed("PROPTASTIC_BUDGET".to_string()),
    };
    let mut variables = vec![
        set("PROPTASTIC_FUZZ", target.property.id.clone()),
        set("PROPTASTIC_FUZZ_SEED", format!("{seed:#x}")),
        budget,
        tries,
        set("PROPTASTIC_COMMANDS", "proptastic".to_string()),
        Variable::Removed("PROPTASTIC_EVENTS".to_string()),
        set("PROPTASTIC_DIR", target.module.files.display().to_string()),
    ];
    variables.extend(target.runner.iter().cloned());
    variables
}

/// An armed test binary, running: its stdin for `STOP`, its stdout's lines as they come, and the
/// last lines of what else it said.
struct Running {
    child: Child,
    stdin: Option<ChildStdin>,
    lines: Receiver<String>,
    tail: Arc<Mutex<VecDeque<String>>>,
    /// What reads its stderr into the tail.
    errors: Option<JoinHandle<()>>,
}

impl Running {
    /// Starts `invocation` with `variables` on top of this process's own, in a process group of
    /// its own, so a person's Ctrl-C reaches fuzz, which sends `STOP`, and not the binary.
    fn start(invocation: &Invocation, variables: &[Variable]) -> std::io::Result<Running> {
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
        let tail = Arc::default();
        let (send, lines) = std::sync::mpsc::channel();
        let stdout = child.stdout.take();
        std::thread::spawn(move || stdout.map(|stdout| sent(stdout, &send)));
        let errors = child.stderr.take().map(|stderr| {
            let tail = Arc::clone(&tail);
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

    /// Sends `STOP`, unbuffered: whether it was sent.
    fn stop(&mut self) -> bool {
        self.stdin
            .as_mut()
            .is_some_and(|stdin| writeln!(stdin, "STOP").is_ok())
    }

    fn kill(&mut self) {
        let _ = self.child.kill();
    }

    /// How it ended, once its output ends, stopped if that takes longer than `ending`; with its
    /// last lines, all of them when it ended of itself; and what ended it.
    fn finish(mut self, ending: Duration) -> (Ran, Killed) {
        drop(self.stdin.take());
        let until = Instant::now() + ending;
        let ended = loop {
            let left = until.saturating_duration_since(Instant::now());
            match self.lines.recv_timeout(left) {
                Ok(line) => self.held(line),
                Err(RecvTimeoutError::Disconnected) => break true,
                Err(RecvTimeoutError::Timeout) => break false,
            }
        };
        self.kill();
        let status = self.child.wait().ok();
        if let Some(errors) = self.errors.take().filter(|_| ended) {
            let _ = errors.join();
        }
        let tail = self.tail.lock().unwrap_or_else(PoisonError::into_inner);
        let ran = Ran {
            exit: status.and_then(|status| status.code()),
            tail: tail.iter().cloned().collect(),
        };
        (ran, killed(status))
    }
}

/// What ended a process that ended with `status`: a signal, where the system says one did, else
/// its exit status.
fn killed(status: Option<std::process::ExitStatus>) -> Killed {
    #[cfg(unix)]
    if let Some(signal) =
        status.and_then(|status| std::os::unix::process::ExitStatusExt::signal(&status))
    {
        return Killed::Signal(signal);
    }
    status
        .and_then(|status| status.code())
        .map_or(Killed::Unknown, Killed::Exit)
}

/// Sends each line of `stream` as it comes, until it ends or no one takes them.
fn sent(stream: impl Read, send: &Sender<String>) -> Result<(), SendError<String>> {
    BufReader::new(stream)
        .lines()
        .map_while(Result::ok)
        .try_for_each(|line| send.send(line))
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

mod crashed;

#[cfg(test)]
mod tests;
