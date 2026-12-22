//! Rounds of the built test binaries: the search on a Rust project, as the Rust edition's `search`
//! binding (E21) has it when the binaries have no coverage counters. cargo builds the members' test
//! binaries once, `cargo test --no-run`, and then each round runs each property chosen in a process
//! of its own, as nextest runs a test, `<binary> <path> --exact` in its package's directory: the
//! round's `PROPTASTIC_SEED`, the next of worker 0's stream ([`super::seeds`]), `PROPTASTIC_TRIES`
//! past any round's reach, its share of the round as `PROPTASTIC_BUDGET`, and
//! `PROPTASTIC_CORPUS_RECORD=true`, so its corpus runs first and what fails goes into it, unless
//! the environment says whether to. A property that failed is in no round after it. With `--tries` and no `--for` it's one round of that many tries,
//! untimed. A process still running well past its share is stopped, and so is one running
//! when Ctrl-C stops the search.
//!
//! It runs where the coverage-guided search ([`super::armed`]) can't: the binaries built with
//! coverage counters said `NOT-READY`, or the build with them failed. This search isn't
//! coverage-guided, and its first line says so, and why.

use std::io::Write as _;
use std::path::Path;
use std::time::{Duration, Instant, SystemTime};

use proptastic_files::manifest::Property;
use proptastic_files::time;
use proptastic_hosts::cargo::{self, Cargo};
use proptastic_hosts::process::{self, Output, Ran, Variable};
use proptastic_hosts::{Host as _, Invocation, Module};

use super::live::{Live, Now};
use super::opening::{self, Search};
use super::rounds::{self, Heard};
use super::seeds::Stream;
use super::{Asked, Plan, Searched};
use crate::failure::{Code, Failure};
use crate::select::{self, Named};

/// How long a test binary may run past its share of a round, at least, to shrink what it found and
/// write it, before it's stopped; one with a longer share may run as long again.
pub const OVERRUN: Duration = Duration::from_secs(10);

/// How often a running test binary is looked at.
const POLL: Duration = Duration::from_millis(20);

/// A round of `plan`'s search: each target's share of it, none under `--tries` alone; and its
/// seed.
#[derive(Clone, Copy)]
struct Round<'a> {
    plan: &'a Plan<'a>,
    share: Option<Duration>,
    seed: u64,
}

/// A property chosen, and how its test binary runs it.
pub(super) struct Target<'a> {
    pub(super) module: &'a Module,
    pub(super) property: &'a Named,
    pub(super) invocation: Invocation,
    /// The words after the invocation's that arm it: libtest's `--nocapture`, so its answers reach
    /// fuzz; none for a Swift test binary, whose output isn't captured.
    pub(super) armed: Vec<String>,
    /// The variables its runner gives it: what cargo and nextest tell a test, or the modules a
    /// Swift search covers.
    pub(super) runner: Vec<Variable>,
}

/// Searches `plan`'s properties by rounds of the test binaries `cargo` builds, having said `why`
/// it isn't coverage-guided.
pub fn search(
    plan: &Plan<'_>,
    cargo: &Cargo,
    asked: &Asked<'_>,
    why: &str,
) -> Result<Searched, Failure> {
    let note = format!("rounds of the test binaries{}{why}", super::NOT_GUIDED);
    let streams = matches!(asked.said.format, "agent" | "jsonl");
    if !streams {
        let _ = writeln!(std::io::stderr(), "fuzz: {note}{}", plan.seed_said());
        let searching = opening::searching(plan, plan.chosen.len(), Search::Rounds);
        let _ = writeln!(std::io::stderr(), "{searching}");
    }
    let mut searched = Searched {
        notes: vec![note],
        ..Searched::default()
    };
    let Some(mut targets) = built(plan, cargo, asked, &mut searched)? else {
        return Ok(searched);
    };
    let began = Instant::now();
    let mut live = Live::new(plan.live, plan.budget).with_tab(plan.tab);
    let mut seeds = Stream::of(plan.seed, 0);
    while !targets.is_empty() {
        let Some(time) = rounds::next_round(plan, began.elapsed(), Duration::ZERO) else {
            break;
        };
        let each = u32::try_from(targets.len()).unwrap_or(u32::MAX);
        let round = Round {
            plan,
            share: time.map(|time| time / each),
            seed: seeds.next_seed(),
        };
        if one_round(&mut targets, round, &mut live, asked, &mut searched)?
            || rounds::counted_once(plan)
        {
            break;
        }
    }
    live.clear();
    searched.elapsed = began.elapsed();
    Ok(searched)
}

/// The test binaries built, and how each property chosen runs in its own; `None` when the build
/// failed or was stopped, as `searched` says.
fn built<'a>(
    plan: &Plan<'a>,
    cargo: &Cargo,
    asked: &Asked<'_>,
    searched: &mut Searched,
) -> Result<Option<Vec<Target<'a>>>, Failure> {
    let building = cargo.test_binaries(&asked.line.build);
    let shown = building.shown(&asked.environment.cwd);
    let output = if matches!(asked.said.format, "agent" | "jsonl") {
        Output::Kept
    } else {
        let _ = writeln!(std::io::stderr(), "proptastic: building {shown}");
        Output::Shown
    };
    let (ran, said) = process::read(&building, &[], output)
        .map_err(|error| Code::Other.with(format!("couldn't run {shown}: {error}")))?;
    searched.ran = shown;
    if tastic_terminal::stopping() {
        return Ok(None);
    }
    if !ran.passed() {
        searched.host_failed = Some(("the build failed".to_string(), ran.tail));
        return Ok(None);
    }
    let binaries = cargo::binaries(&said, &cargo.workspace.packages);
    targets(plan, cargo, &binaries, asked, searched).map(Some)
}

/// How each property chosen runs in its test binary among `binaries`; those cargo built none for
/// are said in `searched`, and when none was built, that's the answer.
pub(super) fn targets<'a>(
    plan: &Plan<'a>,
    cargo: &Cargo,
    binaries: &[cargo::Binary],
    asked: &Asked<'_>,
    searched: &mut Searched,
) -> Result<Vec<Target<'a>>, Failure> {
    let mut targets = Vec::new();
    let mut unbuilt = Vec::new();
    for (module, property) in &plan.chosen {
        match target(module, property, cargo, binaries) {
            Some(target) => targets.push(target),
            None => unbuilt.push(&property.property),
        }
    }
    if targets.is_empty() {
        return Err(none_built(&unbuilt, asked));
    }
    if !unbuilt.is_empty() {
        let them = if unbuilt.len() == 1 { "it" } else { "them" };
        searched.notes.push(format!(
            "cargo built no test binary that runs {}, so fuzz didn't search {them}.",
            select::listed(unbuilt.iter().map(|property| property.id.as_str()))
        ));
    }
    Ok(targets)
}

/// How `property`'s test binary, among `binaries`, runs it alone, in its package's directory; none
/// when cargo didn't build it, or it has no test's path, as a property named by `.id(…)` alone.
fn target<'a>(
    module: &'a Module,
    property: &'a Named,
    cargo: &Cargo,
    binaries: &[cargo::Binary],
) -> Option<Target<'a>> {
    let (binary, path) = property.id.split_once(' ')?;
    let built = binaries.iter().find(|built| built.id == binary)?;
    let invocation = Invocation {
        program: vec![built.executable.display().to_string()],
        args: vec![path.to_string(), "--exact".to_string()],
        dir: cargo.home(module, property),
        elsewhere: "",
    };
    let runner = as_cargo_runs(&invocation.dir, binary).to_vec();
    Some(Target {
        module,
        property,
        invocation,
        armed: vec!["--nocapture".to_string()],
        runner,
    })
}

/// None of the properties chosen has a test binary cargo built.
fn none_built(unbuilt: &[&Property], asked: &Asked<'_>) -> Failure {
    Code::Other.with(format!(
        "cargo built no test binary for any of the properties chosen: {}. If they're gone or \
         renamed, run every test once, and register the properties afresh:\n  proptastic run{}",
        select::listed(unbuilt.iter().map(|property| property.id.as_str())),
        super::dir_word(asked.words)
    ))
}

/// One `round`, each target given its share: whether the search is over, by a find where the others
/// don't go on past one, a test binary that failed, or Ctrl-C. A target whose property failed is
/// searched no more, nor is one that runs no property or is stopped past its share, which is
/// said.
fn one_round(
    targets: &mut Vec<Target<'_>>,
    round: Round<'_>,
    live: &mut Live,
    asked: &Asked<'_>,
    searched: &mut Searched,
) -> Result<bool, Failure> {
    let mut index = 0;
    while index < targets.len() {
        let target = &targets[index];
        let start = time::Instant::from_system(SystemTime::now())
            .ok_or_else(|| Code::Other.with("this computer's clock is before 1970."))?;
        let (ran, overran) = ran(target, round, live, asked, searched)?;
        let heard = rounds::heard(
            round.plan,
            (target.module, target.property),
            start,
            searched,
        );
        match heard {
            Heard::Failed if round.plan.ends_with(searched) => return Ok(true),
            Heard::Failed => {
                targets.remove(index);
            }
            // Ctrl-C ends the search, whatever the test binary said as it was stopped.
            _ if tastic_terminal::stopping() => return Ok(true),
            Heard::Passed => index += 1,
            Heard::Silent if overran => {
                searched.notes.push(overran_note(
                    target,
                    round.share.unwrap_or_default(),
                    &super::dir_word(asked.words),
                ));
                targets.remove(index);
            }
            Heard::Silent if !ran.passed() => {
                let what = format!(
                    "the test binary of {} failed",
                    select::header(target.property)
                );
                searched.host_failed = Some((what, ran.tail));
                return Ok(true);
            }
            Heard::Silent => {
                searched.notes.push(silent_note(target.property));
                targets.remove(index);
            }
        }
    }
    Ok(false)
}

/// `target`'s test binary run for its share of `round`, the line drawn as it runs: how it ended,
/// and whether it was stopped for running past its share.
fn ran(
    target: &Target<'_>,
    round: Round<'_>,
    live: &mut Live,
    asked: &Asked<'_>,
    searched: &mut Searched,
) -> Result<(Ran, bool), Failure> {
    searched.ran = shown(&target.invocation, &asked.environment.cwd);
    let mut running = process::start(&target.invocation, &variables(target, round))
        .map_err(|error| Code::Other.with(format!("couldn't run {}: {error}", searched.ran)))?;
    let deadline = round
        .share
        .map(|share| Instant::now() + share + OVERRUN.max(share));
    let now = Now {
        tries: searched.tries,
        searching: select::header(target.property),
        ..Now::default()
    };
    let mut overran = false;
    while !running.ended() {
        if tastic_terminal::stopping()
            || deadline.is_some_and(|deadline| {
                deadline.saturating_duration_since(Instant::now()).is_zero()
            })
        {
            overran = !tastic_terminal::stopping();
            running.stop();
            break;
        }
        live.show(&now);
        std::thread::sleep(POLL);
    }
    Ok((running.finish(), overran))
}

/// The variables `target`'s test binary runs with: a round's, and what cargo and nextest tell a
/// test of its package and binary, so its id is the one the manifest has.
fn variables(target: &Target<'_>, round: Round<'_>) -> Vec<Variable> {
    let mut variables = rounds::variables(round.plan, round.share, round.seed);
    variables.extend(target.runner.iter().cloned());
    variables
}

/// What cargo and nextest tell a test in `dir` of its package and binary `binary`, so its id is the
/// one the manifest has.
pub(super) fn as_cargo_runs(dir: &Path, binary: &str) -> [Variable; 3] {
    let set = |name: &str, value: String| Variable::Set(name.to_string(), value);
    let (package, _) = cargo::target(binary);
    [
        set("CARGO_MANIFEST_DIR", dir.display().to_string()),
        set("CARGO_PKG_NAME", package.to_string()),
        set("NEXTEST_BINARY_ID", binary.to_string()),
    ]
}

/// `invocation`, a test binary's, as a person runs it from `here`: in its package's directory,
/// the binary by its path from there.
pub(super) fn shown(invocation: &Invocation, here: &Path) -> String {
    let program = invocation.program.join(" ");
    let binary = super::shown(Path::new(&program), &invocation.dir);
    let words: Vec<String> = std::iter::once(binary)
        .chain(invocation.args.iter().cloned())
        .map(|word| proptastic_hosts::quoted(&word))
        .collect();
    let dir = super::shown(&invocation.dir, here);
    if dir.is_empty() {
        words.join(" ")
    } else {
        format!(
            "cd {} && {}",
            proptastic_hosts::quoted(&dir),
            words.join(" ")
        )
    }
}

/// `target` ran past its share of a round, and was stopped; `dir` is the directory as typed, after
/// a command.
pub(super) fn overran_note(target: &Target<'_>, share: Duration, dir: &str) -> String {
    let past = OVERRUN.max(share);
    format!(
        "{} ran {} past its share of a round, {}, so fuzz stopped it and searched it no more: a \
         try may hang, or its shrinking run long. To run it alone: proptastic run --only={}{}",
        select::header(target.property),
        super::live::elapsed(past),
        super::live::elapsed(share),
        proptastic_hosts::quoted(&target.property.id),
        dir
    )
}

/// `property`'s test binary ran, and passed, and it said nothing.
pub(super) fn silent_note(property: &Property) -> String {
    format!(
        "{} didn't run when its test binary ran its test, so fuzz searched it no more: if it's \
         gone or renamed, run every test once to register the properties afresh.",
        select::header(property)
    )
}
