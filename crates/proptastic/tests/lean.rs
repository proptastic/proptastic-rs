//! `lean(…)` against a real Lean (decision 36): `tests/lean`, a Lake project whose program says
//! whether a year is a leap year, is built with `lake build` and followed, by its path and by its
//! name where models go. The model's unit tests stand a `sh` program in for one Lake built; these
//! run what Lake builds, so the program's name, where Lake puts it and the version read from the
//! lakefile are Lake's own.
//!
//! Lean isn't on every machine, so these pass with nothing run where there's no `lake` on the
//! PATH. CI installs Lean and sets `PROPTASTIC_TEST_LEAN=required`, so there they never skip.
#![cfg(unix)]
#![expect(
    clippy::unwrap_used,
    reason = "a helper here asserts as the tests it serves do: a step that fails fails the test"
)]

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use proptastic::{for_all, lean};

/// The Lake project's sources, copied to be built: everything in `tests/lean` but what Lake wrote.
const SOURCES: [&str; 5] = [
    "lakefile.toml",
    "lean-toolchain",
    "lake-manifest.json",
    "Leap.lean",
    "Main.lean",
];

/// Whether `year` is a leap year, as the code says it.
fn is_leap(year: u32) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

/// Whether `lake` is on the PATH; when it isn't, that `PROPTASTIC_TEST_LEAN=required` doesn't ask
/// for it.
fn lake_installed() -> bool {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let installed = std::env::split_paths(&path).any(|dir| dir.join("lake").is_file());
    let required =
        std::env::var_os("PROPTASTIC_TEST_LEAN").is_some_and(|value| value == "required");
    assert!(
        installed || !required,
        "PROPTASTIC_TEST_LEAN=required, and there's no lake on the PATH"
    );
    installed
}

/// Where models go for these tests, `models` in a directory of their own, with `tests/lean` copied
/// to `models/lean` and built there, once for every test: none when Lean isn't installed.
fn models() -> Option<&'static Path> {
    static BUILT: OnceLock<Option<PathBuf>> = OnceLock::new();
    BUILT
        .get_or_init(|| lake_installed().then(built))
        .as_deref()
}

fn built() -> PathBuf {
    let models = Path::new(env!("CARGO_TARGET_TMPDIR")).join("lean-models");
    let project = models.join("lean");
    let _ = std::fs::remove_dir_all(&models);
    std::fs::create_dir_all(&project).unwrap();
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/lean");
    for source in SOURCES {
        std::fs::copy(fixture.join(source), project.join(source)).unwrap();
    }
    let output = Command::new("lake")
        .arg("build")
        .current_dir(&project)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "lake build failed:\n{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    models
}

/// The tests that start a process or wait on the clock: the end-to-end tier.
#[path = "lean/e2e.rs"]
mod e2e;

#[test]
#[ignore = "run by its test in a child process, with PROPTASTIC_MODELS set"]
fn followed_by_name() {
    for_all(1..=2400_u32)
        .seed(0x5eed)
        .tries(1_000)
        .follows(lean("LeapYear"), is_leap);
}
