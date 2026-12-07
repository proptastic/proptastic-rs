//! What a `RUSTC_WORKSPACE_WRAPPER` adds to build with these probes (E22): sanitizer coverage at
//! level 3, with inline 8-bit counters, the PC table and trace-compares, on the workspace's own
//! crates only. Cargo hands a workspace wrapper the workspace's crates and never std or the
//! dependencies, so the coverage is the user's code and std's code inlined into it.
//!
//! The CLI's `fuzz` builds the instrumented test binary as its own wrapper (RH6); these are the
//! rules it follows, kept beside the callbacks they need, so the two can't drift apart. Every flag
//! is a stable `-C` option: no nightly, and no `RUSTC_BOOTSTRAP`.
//!
//! Four kinds of crate are never instrumented:
//! - this one, whose comparison callbacks would call themselves: a debug build overflows its
//!   stack;
//! - proptastic's other library crates, in a workspace that holds them: the search runs inside
//!   them, between a reset of the counters and a snapshot, so their branches and comparisons would
//!   be counted as the code under test's, and drown it;
//! - build scripts, which nothing links the callbacks into;
//! - proc macros, which run inside the compiler.

use std::ffi::{OsStr, OsString};
use std::path::Path;
use std::process::Command;

/// The flags each instrumented crate gets. Pruning is off: with it, sanitizer coverage leaves out
/// a block another dominates, and with it a comparison whose branch only leaves a loop early, as
/// `if bytes[at] != MAGIC[at] { return None }` does, so the search never saw the value a header's
/// loop waits for. The symbols are mangled as v0, as a recent toolchain does by default and the
/// library's MSRV, 1.85, doesn't: only a v0 name says which types a generic was compiled for, so
/// only it tells std's code compiled for proptastic's types from std's compiled for the crate's
/// (decision 165).
pub const FLAGS: [&str; 7] = [
    "-Csymbol-mangling-version=v0",
    "-Cpasses=sancov-module",
    "-Cllvm-args=-sanitizer-coverage-level=3",
    "-Cllvm-args=-sanitizer-coverage-prune-blocks=0",
    "-Cllvm-args=-sanitizer-coverage-inline-8bit-counters",
    "-Cllvm-args=-sanitizer-coverage-pc-table",
    "-Cllvm-args=-sanitizer-coverage-trace-compares",
];

/// proptastic's library crates, as rustc is given their names: this one, and those the search
/// runs in.
const PROPTASTIC: [&str; 4] = [
    "proptastic_probes",
    "proptastic",
    "proptastic_files",
    "proptastic_macros",
];

/// The name Cargo gives the crate when it asks rustc what it can build, not a crate of the user's.
const CARGO_PROBE: &str = "___";

/// Whether the crate rustc's `args` build is instrumented: any the workspace has but proptastic's
/// library crates, build scripts and proc macros. A call with no crate, as `rustc -vV`, isn't.
pub fn instruments(args: &[OsString]) -> bool {
    let Some(name) = values_after(args, "--crate-name").next() else {
        return false;
    };
    let proc_macro = values_after(args, "--crate-type").any(|kind| kind == "proc-macro");
    let build_script = name
        .to_str()
        .is_some_and(|name| name.starts_with("build_script_"));
    let proptastic = name.to_str().is_some_and(is_proptastic);
    !(proptastic || name == CARGO_PROBE || build_script || proc_macro)
}

/// Whether the package or crate `name`, as Cargo or rustc spells it, is one of proptastic's
/// library crates, which are never instrumented.
pub fn is_proptastic(name: &str) -> bool {
    let crate_name = name.replace('-', "_");
    PROPTASTIC.contains(&crate_name.as_str())
}

/// The command a wrapper runs for the arguments Cargo gives it, rustc's path then rustc's own:
/// rustc with them, and [`FLAGS`] after when [`instruments`] says so. None without rustc's path.
pub fn rustc(args: impl IntoIterator<Item = OsString>) -> Option<Command> {
    let mut args = args.into_iter();
    let mut command = Command::new(args.next()?);
    let args: Vec<OsString> = args.collect();
    command.args(&args);
    if instruments(&args) {
        command.args(FLAGS);
    }
    Some(command)
}

/// What hands the linker the probes' `rlib` for the crate rustc's `args` build, when it's an
/// instrumented binary (`--crate-type bin`): one that doesn't depend on the library, as a binary
/// cargo builds beside a package's integration tests, can't link without the callbacks. The
/// linker takes from an archive only what is still undefined, so a binary that has the probes
/// already takes nothing from it. A test binary has them through the library, and a library isn't
/// linked, so neither needs it.
pub fn link_arg(args: &[OsString], rlib: &Path) -> Option<OsString> {
    let binary = values_after(args, "--crate-type").any(|kind| kind == "bin");
    (binary && instruments(args)).then(|| {
        let mut arg = OsString::from("-Clink-arg=");
        arg.push(rlib);
        arg
    })
}

/// The value after each `flag` in `args`.
fn values_after<'a>(args: &'a [OsString], flag: &'a str) -> impl Iterator<Item = &'a OsStr> {
    args.windows(2)
        .filter(move |pair| pair[0] == flag)
        .map(|pair| pair[1].as_os_str())
}

#[cfg(test)]
mod tests;
