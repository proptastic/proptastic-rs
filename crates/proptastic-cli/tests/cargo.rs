//! The Cargo fixtures `tests/e2e/cargo.rs` runs `proptastic` on, checked without building them:
//! each one's lock file has only versions the workspace's own build fetched.
#![cfg(unix)]

use std::path::{Path, PathBuf};

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/cargo-bank")
}

fn layouts() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/cargo-layouts")
}

/// Each package and its version in the lock file `text`.
fn locked(text: &str) -> Vec<(String, String)> {
    let mut packages = Vec::new();
    let mut name = None;
    for line in text.lines() {
        if let Some(value) = line.strip_prefix("name = ") {
            name = Some(value.trim_matches('"').to_string());
        } else if let (Some(value), Some(name)) = (line.strip_prefix("version = "), name.take()) {
            packages.push((name, value.trim_matches('"').to_string()));
        }
    }
    packages
}

#[test]
fn the_fixtures_lock_has_the_workspaces_versions() {
    // The fixture builds offline, from what the workspace's own build fetched: a version the
    // workspace doesn't lock isn't there to build. After moving a version, copy the workspace's
    // Cargo.lock over the fixture's and run `cargo metadata --offline` in it.
    let read = |path: &Path| std::fs::read_to_string(path).unwrap();
    let ours = locked(&read(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.lock"),
    ));
    for (fixture, members) in [
        (fixture(), ["bank", "teller"]),
        (layouts(), ["dates", "hexdump"]),
    ] {
        let theirs = locked(&read(&fixture.join("Cargo.lock")));
        let strays: Vec<&(String, String)> = theirs
            .iter()
            .filter(|(name, _)| !members.contains(&name.as_str()))
            .filter(|package| !ours.contains(package))
            .collect();
        assert!(theirs.len() > 2, "{theirs:?}");
        assert_eq!(
            strays,
            Vec::<&(String, String)>::new(),
            "{}",
            fixture.display()
        );
    }
}
