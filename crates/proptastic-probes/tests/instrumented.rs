//! End to end: builds `tests/fixture`, a crate under test, with sanitizer coverage on stable, and
//! runs its tests, which read the probes as a search will: the counters move for a branch taken,
//! a count wraps into its bucket, the compares arrive, and the binary's region is kept once.
//!
//! This test binary is that build's `RUSTC_WORKSPACE_WRAPPER` too, through [`wrapper::rustc`], as
//! the CLI's `fuzz` will be: so it has its own `main` (`harness = false`). The build has a target
//! directory of its own, as Cargo fingerprints a wrapper's path but not what it adds, and takes
//! none of the flags a coverage or mutation run gives the outer build.

use std::env;
use std::ffi::OsString;
use std::path::Path;
use std::process::{Command, ExitCode};

use proptastic_probes::wrapper;

/// Set when this binary runs as the fixture's wrapper.
const WRAPPING: &str = "PROPTASTIC_PROBES_TEST_WRAPPING";

/// The test's name, which starts `e2e::`, as the end-to-end tier's do.
const NAME: &str = "e2e::an_instrumented_build_reads_its_probes";

fn main() -> ExitCode {
    let args: Vec<OsString> = env::args_os().skip(1).collect();
    if env::var_os(WRAPPING).is_some() {
        return wrap(args);
    }
    let chosen = chosen(NAME, &args);
    if args.iter().any(|arg| arg == "--list") {
        if chosen {
            println!("{NAME}: test");
        }
        return ExitCode::SUCCESS;
    }
    if !chosen {
        println!("\nrunning 0 tests");
        return ExitCode::SUCCESS;
    }
    println!("\nrunning 1 test");
    let passed = env::current_exe()
        .and_then(|this| fixture(&this).status())
        .is_ok_and(|status| status.success());
    println!("test {NAME} ... {}", if passed { "ok" } else { "FAILED" });
    if passed {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// libtest's options whose value is the next argument, `--format terse`, which isn't a filter.
const TAKE_A_VALUE: [&str; 6] = [
    "--format",
    "--color",
    "--test-threads",
    "--logfile",
    "--shuffle-seed",
    "-Z",
];

/// Whether libtest's arguments choose the test `name`: any filter in its name, or none given, and
/// no `--skip` in it, so `--skip e2e::` leaves it out of the unit tier as it does libtest's.
fn chosen(name: &str, args: &[OsString]) -> bool {
    let mut filters = Vec::new();
    let mut skips = Vec::new();
    let mut words = args.iter().map(|arg| arg.to_string_lossy());
    while let Some(word) = words.next() {
        if word == "--skip" {
            skips.extend(words.next());
        } else if TAKE_A_VALUE.contains(&&*word) {
            words.next();
        } else if !word.starts_with('-') {
            filters.push(word);
        }
    }
    let filtered = filters.is_empty() || filters.iter().any(|filter| name.contains(&**filter));
    filtered && !skips.iter().any(|skip| name.contains(&**skip))
}

/// Runs rustc as Cargo asked, with coverage where the wrapper's rules add it.
fn wrap(args: Vec<OsString>) -> ExitCode {
    let Some(mut rustc) = wrapper::rustc(args) else {
        eprintln!("instrumented: run as RUSTC_WORKSPACE_WRAPPER, rustc's path first");
        return ExitCode::from(2);
    };
    match rustc.status() {
        Ok(status) if status.success() => ExitCode::SUCCESS,
        Ok(_) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("instrumented: couldn't run rustc: {error}");
            ExitCode::from(2)
        }
    }
}

/// `cargo test` on the fixture, with `this` binary as its wrapper, in a target directory of its own.
fn fixture(this: &Path) -> Command {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixture/Cargo.toml");
    let target = Path::new(env!("CARGO_TARGET_TMPDIR")).join("probes-fixture");
    let cargo = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let mut command = Command::new(cargo);
    command
        .args(["test", "--locked", "--offline", "--manifest-path"])
        .arg(manifest)
        .arg("--target-dir")
        .arg(target)
        .args(["--", "--test-threads=1"])
        .env("RUSTC_WORKSPACE_WRAPPER", this)
        .env(WRAPPING, "1");
    for (name, _) in env::vars_os() {
        if outer_build_only(&name) {
            command.env_remove(name);
        }
    }
    command
}

/// Whether a variable is the outer build's alone: its flags, from a coverage or a mutation run,
/// and its target directory.
fn outer_build_only(name: &OsString) -> bool {
    let name = name.to_string_lossy();
    [
        "RUSTFLAGS",
        "CARGO_ENCODED_RUSTFLAGS",
        "RUSTDOCFLAGS",
        "CARGO_ENCODED_RUSTDOCFLAGS",
        "CARGO_TARGET_DIR",
        "CARGO_BUILD_TARGET_DIR",
        "CARGO_BUILD_RUSTFLAGS",
    ]
    .contains(&name.as_ref())
        || name.starts_with("CARGO_LLVM_COV")
}
