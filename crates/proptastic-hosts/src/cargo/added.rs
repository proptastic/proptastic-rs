//! The test binaries to run whole beside the properties chosen, so that a property written since
//! the manifest was runs and is registered, as a Java class changed since is run whole: each
//! binary of a member in scope with a source changed since that calls `for_all(`. libtest can't
//! choose a test by its file, so its whole binary runs.
//!
//! A file's binaries are those of the package's targets, as `cargo metadata` says them, whose
//! crate it's a source of: the target's root, or a file its `mod` lines reach, as the library
//! tells a binary from a library of one name (the contract's decision 125). So `time`'s
//! `tests/integration/properties.rs`, a module of `[[test]] name = "tests"` at
//! `tests/integration/main.rs`, is `time::tests`'s, and a module shared by several tests is each
//! one's. A file no crate is seen to reach, as through a `mod` inside an inline module, is the
//! binaries' whose root is in the nearest directory above it.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use proptastic_files::modules;

use super::{Package, Target, binary_id};

/// What a source that has a property calls.
const CALL: &str = "for_all(";

/// The directories cargo finds targets in.
const PLACES: [&str; 4] = ["src", "tests", "examples", "benches"];

/// The binary ids of `packages`' test binaries with a source changed since `since` that calls
/// `for_all(`, each once, in the packages' order and their files'.
pub fn changed(packages: &[&Package], since: SystemTime) -> Vec<String> {
    let mut binaries = Vec::new();
    for package in packages {
        let mut files = BTreeSet::new();
        for place in PLACES {
            sources(&package.dir.join(place), since, &mut files);
        }
        let crates = crates(package);
        for binary in files.iter().flat_map(|file| binaries_of(&crates, file)) {
            if !binaries.contains(&binary) {
                binaries.push(binary);
            }
        }
    }
    binaries
}

/// A test binary of a package: its binary id, its crate's root, and the files its crate reaches.
struct Crate {
    binary: String,
    root: PathBuf,
    files: BTreeSet<PathBuf>,
}

/// The crates of `package`'s targets that cargo builds a test binary of: all but its build
/// script.
fn crates(package: &Package) -> Vec<Crate> {
    let tested = |target: &&Target| target.kind != "custom-build";
    package
        .targets
        .iter()
        .filter(tested)
        .map(|target| Crate {
            binary: binary_id(&package.name, &target.kind, &target.name),
            root: modules::normal(&target.root),
            files: modules::reached(&target.root),
        })
        .collect()
}

/// The binary ids of the crates `file` is a source of, or, where none is seen to reach it, of
/// those whose root is in the nearest directory above it.
fn binaries_of(crates: &[Crate], file: &Path) -> Vec<String> {
    let file = modules::normal(file);
    let reaching: Vec<String> = crates
        .iter()
        .filter(|c| c.files.contains(&file))
        .map(|c| c.binary.clone())
        .collect();
    if !reaching.is_empty() {
        return reaching;
    }
    let depth = |c: &Crate| {
        let dir = c.root.parent().filter(|dir| file.starts_with(dir))?;
        Some(dir.components().count())
    };
    let nearest = crates.iter().filter_map(depth).max();
    crates
        .iter()
        .filter(|c| nearest.is_some() && depth(c) == nearest)
        .map(|c| c.binary.clone())
        .collect()
}

/// The `.rs` files under `dir` changed since `since` and calling `for_all(`, kept in order.
fn sources(dir: &Path, since: SystemTime, found: &mut BTreeSet<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for path in entries.filter_map(Result::ok).map(|entry| entry.path()) {
        if path.is_dir() {
            sources(&path, since, found);
            continue;
        }
        let rust = path.extension().is_some_and(|ending| ending == "rs");
        let newer = path
            .metadata()
            .and_then(|metadata| metadata.modified())
            .is_ok_and(|modified| modified > since);
        if rust && newer && std::fs::read_to_string(&path).is_ok_and(|t| t.contains(CALL)) {
            found.insert(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROPERTY: &str = "fn t() { for_all(0..9).check(|_| ()); }\n";

    /// A package `bank` in a directory of its own under the system's temporary one, for the test
    /// `case`, with each of `files`, a path and its text, and `targets`, each a kind, a name and
    /// a root.
    fn package(case: &str, files: &[(&str, &str)], targets: &[(&str, &str, &str)]) -> Package {
        let dir =
            std::env::temp_dir().join(format!("proptastic-added-{case}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for (file, text) in files {
            let path = dir.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let targets = targets
            .iter()
            .map(|(kind, name, root)| Target {
                kind: kind.to_string(),
                name: name.to_string(),
                root: dir.join(root),
            })
            .collect();
        Package {
            defaults: Default::default(),
            name: "bank".to_string(),
            dir,
            targets,
        }
    }

    /// The binaries `file`, within `package`, is built into.
    fn binaries(package: &Package, file: &str) -> Vec<String> {
        binaries_of(&crates(package), &package.dir.join(file))
    }

    #[test]
    fn a_file_is_the_binary_s_whose_crate_reaches_it() {
        let bank = package(
            "reached",
            &[
                ("src/lib.rs", "mod account;\n"),
                ("src/account.rs", ""),
                ("src/main.rs", "#[cfg(test)]\nmod tests;\n"),
                ("src/tests.rs", ""),
                ("src/notes.rs", ""),
                ("tests/integration/main.rs", "mod properties;\n"),
                ("tests/integration/properties.rs", ""),
                ("tests/integration/stray/deep.rs", ""),
                ("tests/transfers.rs", "mod common;\n"),
                ("tests/fees.rs", "mod common;\n"),
                ("tests/common/mod.rs", ""),
                ("examples/demo.rs", ""),
                ("build.rs", ""),
            ],
            &[
                ("lib", "bank", "src/lib.rs"),
                ("bin", "bank", "src/main.rs"),
                ("test", "tests", "tests/integration/main.rs"),
                ("test", "transfers", "tests/transfers.rs"),
                ("test", "fees", "tests/fees.rs"),
                ("example", "demo", "examples/demo.rs"),
                ("custom-build", "build-script-build", "build.rs"),
            ],
        );
        for (file, expected) in [
            ("src/account.rs", &["bank"][..]),
            ("src/lib.rs", &["bank"]),
            ("src/tests.rs", &["bank::bin/bank"]),
            ("src/notes.rs", &["bank", "bank::bin/bank"]),
            ("tests/integration/properties.rs", &["bank::tests"]),
            ("tests/integration/stray/deep.rs", &["bank::tests"]),
            ("tests/common/mod.rs", &["bank::transfers", "bank::fees"]),
            ("examples/demo.rs", &["bank::example/demo"]),
            ("elsewhere/x.rs", &[]),
        ] {
            assert_eq!(binaries(&bank, file), expected, "{file}");
        }
        std::fs::remove_dir_all(&bank.dir).unwrap();
    }

    #[test]
    fn only_rust_files_changed_since_that_call_for_all_are_found() {
        let bank = package(
            "changed",
            &[
                ("src/lib.rs", "mod account;\n"),
                ("tests/transfers.rs", PROPERTY),
                ("tests/plain.rs", "fn t() { assert!(true); }\n"),
                ("tests/notes.md", "for_all(…)\n"),
                ("src/account.rs", PROPERTY),
            ],
            &[
                ("lib", "bank", "src/lib.rs"),
                ("test", "transfers", "tests/transfers.rs"),
                ("test", "plain", "tests/plain.rs"),
            ],
        );
        let before = SystemTime::now() - std::time::Duration::from_secs(60);
        let packages = [&bank];
        assert_eq!(changed(&packages, before), ["bank", "bank::transfers"]);
        assert!(
            changed(
                &packages,
                SystemTime::now() + std::time::Duration::from_secs(60)
            )
            .is_empty()
        );
        std::fs::remove_dir_all(&bank.dir).unwrap();
    }

    #[test]
    fn a_binarys_files_in_a_directory_are_found_once_in_order() {
        let bank = package(
            "nested",
            &[
                ("tests/zeta.rs", PROPERTY),
                ("tests/integration/main.rs", PROPERTY),
                ("tests/integration/dates.rs", PROPERTY),
                ("tests/alpha.rs", PROPERTY),
                ("tests/notes/readme.txt", PROPERTY),
            ],
            &[
                ("test", "zeta", "tests/zeta.rs"),
                ("test", "integration", "tests/integration/main.rs"),
                ("test", "alpha", "tests/alpha.rs"),
            ],
        );
        let before = SystemTime::now() - std::time::Duration::from_secs(60);
        assert_eq!(
            changed(&[&bank], before),
            ["bank::alpha", "bank::integration", "bank::zeta"]
        );
        std::fs::remove_dir_all(&bank.dir).unwrap();
    }

    #[test]
    fn a_file_changed_when_the_manifest_was_written_isnt_newer() {
        let bank = package(
            "same",
            &[("tests/transfers.rs", PROPERTY)],
            &[("test", "transfers", "tests/transfers.rs")],
        );
        let path = bank.dir.join("tests/transfers.rs");
        let written = path.metadata().unwrap().modified().unwrap();
        assert!(changed(&[&bank], written).is_empty());
        std::fs::remove_dir_all(&bank.dir).unwrap();
    }
}
