//! The coverage-guided search on a Swift package, as the Swift edition's `search` binding (E21)
//! has it: as on Rust, there's no worker, as the test binary is the process that searches, inside
//! `check`; so fuzz builds the package's tests with sanitizer coverage (E22) in a scratch path of
//! its own, `.build/proptastic-coverage`, with the flags proptastic-swift's `just probes` uses and
//! `PROPTASTIC_INSTRUMENTED` set, which leaves the library's macros out of the build.
//!
//! Each property then runs in a process of its own, the package's test binary started as `swift
//! test` starts it on Linux, for that test alone ([`swiftpm::alone`]), in the package's root:
//! `PROPTASTIC_FUZZ` its id, `PROPTASTIC_FUZZ_SEED` the next seed of its worker's stream,
//! `PROPTASTIC_FUZZ_COVER` the modules whose branches count, `PROPTASTIC_BUDGET` its share of
//! `--for`, `PROPTASTIC_TRIES` under `--tries`, and `STOP` on its stdin when the search ends early.
//! It answers in protocol 1's words on its stdout, read as Rust's armed binaries are
//! ([`super::armed`]).
//!
//! Where it can't search, it says why, and fuzz runs host rounds, `swift test` with a filter for
//! each property ([`super::rounds`]): the build with the counters failed, it made no test binary,
//! the first binary said `NOT-READY`, or the system isn't Linux, where a SwiftPM test binary is a
//! program of its own; on macOS it's a bundle `xctest` loads, which this doesn't start yet.

use std::io::Write as _;

use proptastic_hosts::Invocation;
use proptastic_hosts::process::{self, Output, Variable};
use proptastic_hosts::swiftpm::{self, SwiftPM};

use super::armed::Guided;
use super::armed::processes::{self, Talk, Timing};
use super::binaries::Target;
use super::live::Live;
use super::{Asked, Plan, Searched};
use crate::failure::Failure;

/// Why the search runs rounds on a system that isn't Linux.
const NOT_LINUX: &str = "the coverage-guided search on SwiftPM starts the package's test binary \
                         as Linux runs it, and on macOS a test bundle runs under xctest, which \
                         fuzz doesn't start yet";

/// Searches `plan`'s properties in the test binary `swift` builds with coverage counters; or why
/// it can't.
pub fn search(plan: &Plan<'_>, swift: &SwiftPM, asked: &Asked<'_>) -> Result<Guided, Failure> {
    if !cfg!(target_os = "linux") {
        return Ok(Guided::Rounds(NOT_LINUX.to_string()));
    }
    let mut searched = Searched {
        valid: Some(0),
        reached: Some(0),
        loaded: Some(0),
        ..Searched::default()
    };
    let building = swift.covered_build(&asked.line.build);
    let shown = building.shown(&asked.environment.cwd);
    searched.ran.clone_from(&shown);
    if let Err(why) = built(&building, &shown, asked) {
        return Ok(Guided::Rounds(why));
    }
    if tastic_terminal::stopping() {
        return Ok(Guided::Searched(Box::new(searched)));
    }
    let Some(binary) = swift.covered_binary() else {
        return Ok(Guided::Rounds(format!(
            "{shown} made no test binary, in {}",
            swiftpm::COVERAGE
        )));
    };
    let targets = targets(plan, swift, &binary.display().to_string());
    let talk = Talk {
        streams: streams(asked),
        cwd: asked.environment.cwd.clone(),
        dir: super::dir_word(asked.words),
    };
    let live = Live::new(plan.live, plan.budget).with_tab(plan.tab);
    Ok(processes::searching(
        plan,
        &targets,
        searched,
        &talk,
        (live, Timing::ACTUAL),
    ))
}

/// `building` run, said first where the answer doesn't stream; why fuzz runs rounds when it fails.
fn built(building: &Invocation, shown: &str, asked: &Asked<'_>) -> Result<(), String> {
    if !streams(asked) {
        let _ = writeln!(std::io::stderr(), "proptastic: building {shown}");
    }
    let instrumented = [Variable::Set(
        swiftpm::INSTRUMENTED.to_string(),
        "1".to_string(),
    )];
    let ran = process::run(building, &instrumented, Output::Kept)
        .map_err(|error| format!("couldn't run {shown}: {error}"))?;
    if ran.passed() || tastic_terminal::stopping() {
        return Ok(());
    }
    let last = ran
        .tail
        .iter()
        .rev()
        .find(|line| line.contains("error:"))
        .or(ran.tail.last())
        .map_or("it said nothing", |line| line.trim());
    Err(format!("the build with coverage counters failed: {last}"))
}

/// How each property chosen runs alone in `binary`, the package's test binary with coverage
/// counters, in the package's root, its search covering `plan`'s modules.
fn targets<'a>(plan: &Plan<'a>, swift: &SwiftPM, binary: &str) -> Vec<Target<'a>> {
    let cover = Variable::Set("PROPTASTIC_FUZZ_COVER".to_string(), plan.cover.clone());
    plan.chosen
        .iter()
        .map(|(module, property)| Target {
            module,
            property,
            invocation: Invocation {
                program: vec![binary.to_string()],
                args: swiftpm::alone(&property.id),
                dir: swift.root.clone(),
                elsewhere: "",
            },
            armed: Vec::new(),
            runner: vec![cover.clone()],
        })
        .collect()
}

/// The modules a Swift search covers unless `--cover` says: each chosen property's test module,
/// `LedgerTests`, and, where its name ends `Tests`, the module it tests, `Ledger`, as the library
/// covers them unless told; a comma between each.
pub fn modules(chosen: &[&crate::select::Known]) -> String {
    let mut modules: Vec<String> = Vec::new();
    for (_, property) in chosen {
        let module = property.class.split('.').next().unwrap_or_default();
        let tested = module.strip_suffix("Tests").unwrap_or_default();
        for name in [module, tested] {
            if !name.is_empty() && !modules.iter().any(|had| had == name) {
                modules.push(name.to_string());
            }
        }
    }
    modules.join(",")
}

/// Whether the answer streams, as an agent's or JSON lines, with nothing else said on stderr.
fn streams(asked: &Asked<'_>) -> bool {
    matches!(asked.said.format, "agent" | "jsonl")
}

#[cfg(test)]
mod tests;
