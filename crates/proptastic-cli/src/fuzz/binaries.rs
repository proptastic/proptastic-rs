//! Rounds of the built test binaries: the search on a Rust project, as the Rust edition's `search`
//! binding (E21) has it when the binaries have no coverage counters. cargo builds the members' test
//! binaries once, `cargo test --no-run`, and then each round runs each property chosen in a process
//! of its own, as nextest runs a test, `<binary> <path> --exact` in its package's directory: a
//! fresh `PROPTASTIC_SEED`, `PROPTASTIC_TRIES` past any round's reach (or `--tries`), its share of
//! the round as `PROPTASTIC_BUDGET`, and `PROPTASTIC_CORPUS_RECORD=true`, so its corpus runs first
//! and what fails goes into it. A process still running well past its share is stopped, and so is
//! one running when Ctrl-C stops the search.
//!
//! cargo builds the binaries without the counters the coverage-guided search reads, so this search
//! isn't coverage-guided, and its first line says so, and why.

use std::io::Write as _;
use std::path::Path;
use std::time::{Duration, Instant, SystemTime};

use proptastic_files::manifest::Property;
use proptastic_files::time;
use proptastic_hosts::cargo::{self, Cargo};
use proptastic_hosts::process::{self, Output, Ran, Variable};
use proptastic_hosts::{Host, Invocation, Module};

use super::live::{Live, Now};
use super::rounds::{self, Heard};
use super::{Asked, Plan, Searched};
use crate::failure::{Code, Failure};
use crate::select;

/// Why a search of a Rust project runs in rounds.
pub const WHY: &str = "cargo test built the test binaries without coverage counters";

/// How long a test binary may run past its share of a round, at least, to shrink what it found and
/// write it, before it's stopped; one with a longer share may run as long again.
pub const OVERRUN: Duration = Duration::from_secs(10);

/// The shortest round started: what's left of `--for` below it is too little to search in.
const LEAST: Duration = Duration::from_millis(100);

/// How often a running test binary is looked at.
const POLL: Duration = Duration::from_millis(20);

/// A round: each target's share of it, and the tries each makes, `--tries`'s, else past reach.
#[derive(Debug, Clone, Copy)]
struct Round {
    share: Duration,
    tries: Option<u64>,
}

/// A property chosen, and how its test binary runs it.
struct Target<'a> {
    module: &'a Module,
    property: &'a Property,
    invocation: Invocation,
    /// Its binary id, `bank::transfers`.
    binary: String,
}

/// Searches `plan`'s properties by rounds of the test binaries `cargo` builds.
pub fn search(plan: &Plan<'_>, cargo: &Cargo, asked: &Asked<'_>) -> Result<Searched, Failure> {
    let note = format!("rounds of the test binaries{}{WHY}", super::NOT_GUIDED);
    let streams = matches!(asked.said.format, "agent" | "jsonl");
    if !streams {
        let _ = writeln!(std::io::stderr(), "fuzz: {note}");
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
    loop {
        let left = plan.budget.map_or(super::SLICE, |budget| {
            budget.saturating_sub(began.elapsed())
        });
        if left < LEAST || targets.is_empty() {
            break;
        }
        let round = Round {
            share: left.min(super::SLICE) / u32::try_from(targets.len()).unwrap_or(u32::MAX),
            tries: plan.tries,
        };
        if one_round(&mut targets, round, &mut live, asked, &mut searched)? {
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
    let building = cargo
        .build(&asked.line.build)
        .ok_or_else(|| Code::Internal.with("cargo has no command to build its test binaries."))?;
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
    let mut targets = Vec::new();
    let mut unbuilt = Vec::new();
    for (module, property) in &plan.chosen {
        match target(module, property, cargo, &binaries) {
            Some(target) => targets.push(target),
            None => unbuilt.push(property),
        }
    }
    if targets.is_empty() {
        return Err(none_built(&unbuilt, asked));
    }
    if !unbuilt.is_empty() {
        searched.notes.push(format!(
            "cargo built no test binary for {}, so fuzz didn't search it.",
            select::listed(unbuilt.iter().map(|property| property.id.as_str()))
        ));
    }
    Ok(Some(targets))
}

/// How `property`'s test binary, among `binaries`, runs it alone, in its package's directory; none
/// when cargo didn't build it, or it has no test's path, as a property named by `.id(…)` alone.
fn target<'a>(
    module: &'a Module,
    property: &'a Property,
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
    Some(Target {
        module,
        property,
        invocation,
        binary: binary.to_string(),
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

/// One `round`, each target given its share: whether the search is over, by a counterexample, a
/// failure before it, a test binary that failed, or Ctrl-C. A target that runs no property, or
/// that's stopped past its share, is said, and searched no more.
fn one_round(
    targets: &mut Vec<Target<'_>>,
    round: Round,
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
        match rounds::heard(target.module, target.property, start, searched) {
            Heard::Over => return Ok(true),
            Heard::Passed => index += 1,
            Heard::Silent if tastic_terminal::stopping() => return Ok(true),
            Heard::Silent if overran => {
                searched
                    .notes
                    .push(overran_note(target, round.share, asked));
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
        if tastic_terminal::stopping() {
            return Ok(true);
        }
    }
    Ok(false)
}

/// `target`'s test binary run for its share of `round`, the line drawn as it runs: how it ended,
/// and whether it was stopped for running past its share.
fn ran(
    target: &Target<'_>,
    round: Round,
    live: &mut Live,
    asked: &Asked<'_>,
    searched: &mut Searched,
) -> Result<(Ran, bool), Failure> {
    searched.ran = shown(&target.invocation, &asked.environment.cwd);
    let mut running = process::start(&target.invocation, &variables(target, round))
        .map_err(|error| Code::Other.with(format!("couldn't run {}: {error}", searched.ran)))?;
    let deadline = Instant::now() + round.share + OVERRUN.max(round.share);
    let now = Now {
        tries: searched.tries,
        searching: select::header(target.property),
        ..Now::default()
    };
    let mut overran = false;
    while !running.ended() {
        if tastic_terminal::stopping() || Instant::now() >= deadline {
            overran = !tastic_terminal::stopping();
            running.stop();
            break;
        }
        live.show(&now);
        std::thread::sleep(POLL);
    }
    let ran = running
        .finish()
        .map_err(|error| Code::Other.with(format!("couldn't run {}: {error}", searched.ran)))?;
    Ok((ran, overran))
}

/// The variables `target`'s test binary runs with: a round's, and what cargo and nextest tell a
/// test of its package and binary, so its id is the one the manifest has.
fn variables(target: &Target<'_>, round: Round) -> Vec<Variable> {
    let set = |name: &str, value: String| Variable::Set(name.to_string(), value);
    let (package, _) = cargo::target(&target.binary);
    let mut variables = rounds::variables(round.tries, round.share);
    variables.extend([
        set(
            "CARGO_MANIFEST_DIR",
            target.invocation.dir.display().to_string(),
        ),
        set("CARGO_PKG_NAME", package.to_string()),
        set("NEXTEST_BINARY_ID", target.binary.clone()),
    ]);
    variables
}

/// `invocation`, a test binary's, as a person runs it from `here`: in its package's directory,
/// the binary by its path from there.
fn shown(invocation: &Invocation, here: &Path) -> String {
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

/// `target` ran past its share of a round, and was stopped.
fn overran_note(target: &Target<'_>, share: Duration, asked: &Asked<'_>) -> String {
    let past = OVERRUN.max(share);
    format!(
        "{} ran {} past its share of a round, {}, so fuzz stopped it and searched it no more: a \
         try may hang, or its shrinking run long. To run it alone: proptastic run --only={}{}",
        select::header(target.property),
        super::live::elapsed(past),
        super::live::elapsed(share),
        proptastic_hosts::quoted(&target.property.id),
        super::dir_word(asked.words)
    )
}

/// `property`'s test binary ran, and passed, and it said nothing.
fn silent_note(property: &Property) -> String {
    format!(
        "{} didn't run when its test binary ran its test, so fuzz searched it no more: if it's \
         gone or renamed, run every test once to register the properties afresh.",
        select::header(property)
    )
}
