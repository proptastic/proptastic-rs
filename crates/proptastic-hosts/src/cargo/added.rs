//! The test binaries to run whole beside the properties chosen, so that a property written since
//! the manifest was runs and is registered, as a Java class changed since is run whole: each
//! binary of a member in scope with a source changed since that calls `for_all(`. libtest can't
//! choose a test by its file, so its whole binary runs.
//!
//! A file's binary is the library's rule for it under cargo, from cargo's layout (the contract's
//! `identity` binding, E2): `tests/<stem>.rs` or a file under `tests/<stem>/` is that integration
//! test's, `examples/` and `benches/` likewise, `src/bin/<name>.rs` or a file under
//! `src/bin/<name>/` that binary's, `src/main.rs` the package's own binary's, and any other file
//! under `src` the library's, or the package's binary's when it has no library.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::Package;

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
        let found = files
            .iter()
            .filter_map(|file| file.strip_prefix(&package.dir).ok())
            .map(|within| binary_of(package, within));
        for binary in found {
            if !binaries.contains(&binary) {
                binaries.push(binary);
            }
        }
    }
    binaries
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

/// The binary id of the test binary `file`, a path within `package`'s directory, is built into.
pub(crate) fn binary_of(package: &Package, file: &Path) -> String {
    let parts: Vec<String> = file
        .components()
        .map(|part| part.as_os_str().to_string_lossy().into_owned())
        .collect();
    let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
    let name = &package.name;
    let target = match parts.as_slice() {
        ["tests", rest @ ..] => target_named(rest).map(str::to_string),
        ["examples", rest @ ..] => target_named(rest).map(|stem| format!("example/{stem}")),
        ["benches", rest @ ..] => target_named(rest).map(|stem| format!("bench/{stem}")),
        ["src", "bin", rest @ ..] => target_named(rest).map(|stem| format!("bin/{stem}")),
        ["src", "main.rs"] => Some(format!("bin/{name}")),
        _ if package.dir.join("src").join("lib.rs").is_file() => None,
        _ => Some(format!("bin/{name}")),
    };
    match target {
        Some(target) => format!("{name}::{target}"),
        None => name.clone(),
    }
}

/// The target a file in `tests/`, `examples/`, `benches/` or `src/bin/` belongs to: `<name>.rs`'s,
/// or the directory's it's under.
fn target_named<'a>(rest: &[&'a str]) -> Option<&'a str> {
    match rest {
        [file] => file.strip_suffix(".rs"),
        [dir, _, ..] => Some(dir),
        [] => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A package `bank` in a directory of its own under the system's temporary one, with `files`.
    fn package(name: &str, files: &[&str]) -> Package {
        let dir =
            std::env::temp_dir().join(format!("proptastic-added-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for file in files {
            let path = dir.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "fn main() {}\n").unwrap();
        }
        Package {
            name: "bank".to_string(),
            dir,
        }
    }

    #[test]
    fn a_file_is_its_binarys_by_cargos_layout() {
        let bank = package("layout", &["src/lib.rs"]);
        for (file, binary) in [
            ("tests/transfers.rs", "bank::transfers"),
            ("tests/integration/properties.rs", "bank::integration"),
            ("examples/demo.rs", "bank::example/demo"),
            ("benches/speed/main.rs", "bank::bench/speed"),
            ("src/bin/teller.rs", "bank::bin/teller"),
            ("src/bin/teller/receipt.rs", "bank::bin/teller"),
            ("src/main.rs", "bank::bin/bank"),
            ("src/account.rs", "bank"),
            ("src/lib.rs", "bank"),
        ] {
            assert_eq!(binary_of(&bank, Path::new(file)), binary, "{file}");
        }
        let binary_only = package("binary", &["src/main.rs"]);
        assert_eq!(
            binary_of(&binary_only, Path::new("src/cli.rs")),
            "bank::bin/bank"
        );
        std::fs::remove_dir_all(&bank.dir).unwrap();
        std::fs::remove_dir_all(&binary_only.dir).unwrap();
    }

    #[test]
    fn only_rust_files_changed_since_that_call_for_all_are_found() {
        let bank = package("changed", &["src/lib.rs"]);
        let before = SystemTime::now() - std::time::Duration::from_secs(60);
        let write = |file: &str, text: &str| {
            let path = bank.dir.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        write(
            "tests/transfers.rs",
            "fn t() { for_all(0..9).check(|_| ()); }\n",
        );
        write("tests/plain.rs", "fn t() { assert!(true); }\n");
        write("tests/notes.md", "for_all(…)\n");
        write(
            "src/account.rs",
            "fn t() { for_all(0..9).check(|_| ()); }\n",
        );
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
        let bank = package("nested", &["src/lib.rs"]);
        let before = SystemTime::now() - std::time::Duration::from_secs(60);
        let property = "fn t() { for_all(0..9).check(|_| ()); }\n";
        for file in [
            "tests/zeta.rs",
            "tests/integration/main.rs",
            "tests/integration/dates.rs",
            "tests/alpha.rs",
            "tests/notes/readme.txt",
        ] {
            let path = bank.dir.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, property).unwrap();
        }
        assert_eq!(
            changed(&[&bank], before),
            ["bank::alpha", "bank::integration", "bank::zeta"]
        );
        std::fs::remove_dir_all(&bank.dir).unwrap();
    }

    #[test]
    fn a_file_changed_when_the_manifest_was_written_isnt_newer() {
        let bank = package("same", &["src/lib.rs"]);
        let path = bank.dir.join("tests/transfers.rs");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "fn t() { for_all(0..9).check(|_| ()); }\n").unwrap();
        let written = path.metadata().unwrap().modified().unwrap();
        assert!(changed(&[&bank], written).is_empty());
        std::fs::remove_dir_all(&bank.dir).unwrap();
    }
}
