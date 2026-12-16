//! The coverage-guided search on a Rust project, as the Rust edition's `search` binding (E21) has
//! it: there's no worker, as the test binary is the process that searches (decision 69's loop in
//! `check`), so fuzz builds the test targets that hold the properties with coverage counters and
//! arms one property in each process it starts.
//!
//! The build is cargo's, `cargo test --no-run` of each property's package and target alone, with
//! proptastic itself as its `RUSTC_WORKSPACE_WRAPPER` ([`wrap`]): the probes' wrapper rules add
//! sanitizer coverage at level 3, with inline 8-bit counters, the PC table and trace-compares, to
//! the workspace's own crates, never to proptastic's own, build scripts or proc macros (E22).
//! It has a target directory of its own, `target/proptastic/fuzz`, as cargo fingerprints the
//! wrapper's path but not what it adds. A binary cargo builds beside the tests that doesn't
//! depend on the library is handed the probes' rlib to link, built first and found in cargo's
//! JSON.
//!
//! Each property then runs in a process of its own, `<binary> <path> --exact --nocapture` in its
//! package's directory, as the counters are the process's: `PROPTASTIC_FUZZ` its id,
//! `PROPTASTIC_FUZZ_SEED` the next seed of its worker's stream ([`super::seeds`]),
//! `PROPTASTIC_BUDGET` its share of `--for`, none under `--tries` alone, and `STOP` on its stdin
//! when the search ends early. It answers in protocol 1's words (R15), read as a worker's
//! are. `--workers=N` runs N at once, each on its own properties.
//!
//! Where it can't search, it says why, and fuzz runs rounds of the plain test binaries
//! ([`super::binaries`]): the build with the counters failed, a `RUSTC_WORKSPACE_WRAPPER` of the
//! person's own is set, or the first binary said `NOT-READY`.

use std::ffi::{OsStr, OsString};
use std::io::Write as _;
use std::path::Path;

use proptastic_hosts::cargo::{self, Cargo};
use proptastic_hosts::process::{self, Output, Variable};
use proptastic_probes::wrapper;

use super::binaries;
use super::live::Live;
use super::{Asked, Plan, Searched};
use crate::failure::Failure;

pub(super) mod processes;

use processes::{Talk, Timing};

/// Set, to the probes' rlib or empty, when proptastic runs as cargo's `RUSTC_WORKSPACE_WRAPPER`.
pub const WRAPPING: &str = "PROPTASTIC_FUZZ_WRAPPING";

/// cargo's variable for a wrapper of the workspace's own crates.
const WRAPPER: &str = "RUSTC_WORKSPACE_WRAPPER";

/// The target directory the binaries with coverage counters are built in, in the workspace's.
pub const TARGET: &str = "proptastic/fuzz";

/// What the coverage-guided search came to: what it searched, or why it couldn't, so fuzz runs
/// rounds instead.
pub enum Guided {
    Searched(Box<Searched>),
    Rounds(String),
}

/// Runs rustc as [`wrap`] does when `rlib`, [`WRAPPING`]'s value, says proptastic was started
/// as cargo's wrapper: rustc's exit; else none.
pub fn wrapping(rlib: Option<OsString>, args: &[OsString]) -> Option<u8> {
    rlib.map(|rlib| wrap(args, &rlib))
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
    let executables = targets
        .iter()
        .filter_map(|target| target.invocation.program.first())
        .map(Path::new);
    searched.whole_binaries = whole_binaries(executables);
    let talk = Talk {
        streams: streams(asked),
        cwd: asked.environment.cwd.clone(),
        dir: super::dir_word(asked.words),
    };
    let live = Live::new(plan.live, plan.budget).with_tab(plan.tab);
    let shown = (live, Timing::ACTUAL);
    Ok(processes::searching(plan, &targets, searched, &talk, shown))
}

/// Whether any of the test binaries `executables` can't tell its branches from proptastic's, as its
/// symbols can't be read, so the branches counted are every probe of the binaries (decision 165).
/// Each is read once, however many properties it holds.
fn whole_binaries<'a>(executables: impl Iterator<Item = &'a Path>) -> bool {
    let each: std::collections::BTreeSet<&Path> = executables.collect();
    !each.into_iter().all(proptastic_probes::attributable)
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
    // Where the system can't say, it's on the PATH.
    let ours = std::env::current_exe().unwrap_or_else(|_| "proptastic".into());
    let chosen: Vec<_> = plan
        .chosen
        .iter()
        .map(|(module, p)| (module, &p.property))
        .collect();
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

#[cfg(test)]
mod tests;
