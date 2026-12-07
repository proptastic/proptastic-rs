//! A pin resolves a zone against the copy of the tz database its value was drawn from, jiff's
//! bundled copy, whatever the system's says (decision 168, R44). The case is a crate of its own,
//! `tests/system-tzdb`, whose jiff reads the system's copy, `TZDIR` first, as a person's own tests
//! do: here that would make every test read the machine's database. It runs with a `TZDIR` that
//! holds a London with Tokyo's rules, so a pin read through `TimeZone::get` or `.parse()` would
//! replay another value.
#![cfg(feature = "zones")]

use std::ffi::OsString;
use std::path::Path;
use std::process::Command;

#[test]
fn pins_read_the_bundled_tz_database_whatever_the_system_s_copy_says() {
    let tzdir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("system-tzdb-zoneinfo");
    let _ = std::fs::remove_dir_all(&tzdir);
    std::fs::create_dir_all(tzdir.join("Europe")).unwrap();
    let (_, tokyo) = jiff_tzdb::get("Asia/Tokyo").unwrap();
    std::fs::write(tzdir.join("Europe").join("London"), tokyo).unwrap();
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/system-tzdb");
    let mut command = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
    command
        .args([
            "test",
            "--locked",
            "--offline",
            "--test",
            "pins",
            "--manifest-path",
        ])
        .arg(fixture.join("Cargo.toml"))
        .arg("--target-dir")
        .arg(Path::new(env!("CARGO_TARGET_TMPDIR")).join("system-tzdb"))
        .args(["--", "pins_read_the_bundled_copy", "--exact", "--ignored"])
        .env("TZDIR", &tzdir);
    for (name, _) in std::env::vars_os() {
        if outer_build_only(&name) {
            command.env_remove(name);
        }
    }
    // proptastic is the fixture's dependency, and its lints are capped there as Cargo caps a
    // dependency's from crates.io: a mutation tester's copy of it, built without the tester, then
    // builds as a person's would.
    command.env("RUSTFLAGS", "--cap-lints=warn");
    let output = command.output().unwrap();
    let printed = String::from_utf8_lossy(&output.stdout);
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{printed}\n{errors}");
    assert!(printed.contains("1 passed"), "{printed}");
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
        || name.starts_with("PROPTASTIC_")
}
