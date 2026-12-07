//! nextest, where it's installed, as the Rust edition's `hosts` binding (E19) has it: `cargo
//! nextest run`, every test of the members in scope on a first run; after, the properties chosen
//! by a filterset, `binary_id(bank::transfers) & test(=keeps_the_total)` for each, joined by `|`,
//! as the library's rerun line under nextest names one (E3). nextest runs each test in a process of
//! its own, which the library allows for: its manifest is written under a lock, and the binary id
//! is nextest's own, `NEXTEST_BINARY_ID`.
//!
//! nextest is installed where `cargo nextest` runs: `cargo-nextest` in cargo's home's `bin`, or on
//! the PATH, where cargo looks for a subcommand it hasn't.

use std::path::{Path, PathBuf};

/// The program cargo runs for `cargo nextest`.
pub const PROGRAM: &str = "cargo-nextest";

/// cargo's subcommand for nextest.
pub const SUBCOMMAND: &str = "nextest";

/// Whether `cargo nextest` runs: `cargo-nextest` is in `bin` of cargo's home, `cargo_home`
/// (`CARGO_HOME`), else `.cargo` in `home` (`HOME`), or on `path`, the PATH's value.
pub fn installed(path: Option<&str>, cargo_home: Option<&str>, home: Option<&str>) -> bool {
    let cargos = cargo_home
        .map(PathBuf::from)
        .or_else(|| home.map(|home| Path::new(home).join(".cargo")))
        .map(|cargos| cargos.join("bin").display().to_string());
    [cargos.as_deref(), path]
        .into_iter()
        .flatten()
        .any(|dirs| crate::on_path(PROGRAM, dirs).is_some())
}

/// nextest's filterset for `tests`, each a binary id and a test's path, each test exact:
/// `binary_id(bank) & test(=tests::total) | binary_id(bank::transfers) & test(=keeps)`.
pub fn filterset<'a>(tests: impl IntoIterator<Item = (&'a str, &'a str)>) -> String {
    tests
        .into_iter()
        .map(|(binary, path)| format!("binary_id({binary}) & test(={path})"))
        .collect::<Vec<_>>()
        .join(" | ")
}

#[cfg(test)]
#[cfg(unix)]
mod tests {
    use super::*;
    use crate::script::script;

    #[test]
    fn each_test_is_its_binarys_and_exact_joined_by_or() {
        assert_eq!(
            filterset([("bank", "tests::total"), ("bank::transfers", "keeps")]),
            "binary_id(bank) & test(=tests::total) | binary_id(bank::transfers) & test(=keeps)"
        );
        assert_eq!(filterset([]), "");
    }

    /// The tests that start a process or wait on the clock: the end-to-end tier.
    mod e2e;
}
