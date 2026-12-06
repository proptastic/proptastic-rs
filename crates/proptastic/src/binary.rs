//! Which test binary a property runs in, by its binary id as nextest names it (the `identity`
//! binding, E2; decision 116): `bank` for the library's unit tests, `bank::transfers` for
//! `tests/transfers.rs`, `bank::bin/teller` for a binary's, and `bank::example/<name>` and
//! `bank::bench/<name>`, the package as `Cargo.toml` spells it. cargo builds a test binary for each
//! target, each with test paths of its own, so the id needs the binary to keep two tests with the
//! same path apart.
//!
//! Under nextest it's `NEXTEST_BINARY_ID`. Under cargo it's worked out from the package,
//! `CARGO_PKG_NAME`, and the file `for_all(…)` was called from, by cargo's layout:
//!
//! - `tests/<stem>.rs` or a file under `tests/<stem>/` is that integration test's, and
//!   `examples/` and `benches/` likewise;
//! - `src/bin/<name>.rs` or a file under `src/bin/<name>/` is that binary's, and `src/main.rs`
//!   the package's own binary's, named after the package;
//! - any other file is the library's when the package has one, `src/lib.rs`, and else the
//!   binary's whose test binary this is, named from the test binary's name without cargo's hash.
//!
//! A target at a path of its own in `Cargo.toml` can mislead that, and `.id(…)` is the way out.
//! A runner that starts the test binary itself, as mutastic does, may set `CARGO_MANIFEST_DIR` and
//! not `CARGO_PKG_NAME`; then the package's name is read from its `Cargo.toml`, so a property keeps
//! the id, and the counterexample, it has under cargo. Without a package to go by, as when a test
//! binary runs outside cargo, there's no binary id.

use std::path::{Component, Path, PathBuf};

/// What a test can see of the binary it runs in.
#[derive(Debug, Default)]
pub(crate) struct Seen {
    /// `NEXTEST_BINARY_ID`, under nextest.
    pub nextest: Option<String>,
    /// `CARGO_PKG_NAME`, which cargo sets when it runs a test binary, else the name in the
    /// package's `Cargo.toml`.
    pub package: Option<String>,
    /// `CARGO_MANIFEST_DIR`, the package's directory.
    pub manifest_dir: Option<PathBuf>,
    /// The test binary's path.
    pub binary: Option<PathBuf>,
}

impl Seen {
    /// What this process sees.
    pub(crate) fn here() -> Self {
        Self::read(
            &|name| std::env::var(name).ok(),
            std::env::current_exe().ok(),
        )
    }

    /// What a process sees whose environment `variable` reads, and whose binary is `binary`. A
    /// blank variable counts as not set.
    pub(crate) fn read(variable: &dyn Fn(&str) -> Option<String>, binary: Option<PathBuf>) -> Self {
        let set = |name| variable(name).filter(|value| !value.is_empty());
        let manifest_dir = set("CARGO_MANIFEST_DIR").map(PathBuf::from);
        let package = set("CARGO_PKG_NAME").or_else(|| {
            let manifest = std::fs::read_to_string(manifest_dir.as_ref()?.join("Cargo.toml"));
            package_name(&manifest.ok()?)
        });
        Self {
            nextest: set("NEXTEST_BINARY_ID"),
            package,
            manifest_dir,
            binary,
        }
    }
}

/// The `name` in a `Cargo.toml`'s `[package]` table, as cargo writes one: `name = "bank"` on a line
/// of its own. A name can't be inherited from the workspace, so it's always there.
fn package_name(manifest: &str) -> Option<String> {
    let mut table = "";
    for line in manifest.lines().map(str::trim) {
        if line.starts_with('[') {
            table = line;
            continue;
        }
        let value = line
            .strip_prefix("name")
            .map(str::trim_start)
            .and_then(|rest| rest.strip_prefix('='));
        if let (Some(value), "[package]") = (value, table) {
            let quoted = value.trim();
            let name = quoted
                .strip_prefix('"')
                .and_then(|rest| rest.split_once('"'))
                .or_else(|| {
                    quoted
                        .strip_prefix('\'')
                        .and_then(|rest| rest.split_once('\''))
                });
            return name.map(|(name, _)| name.to_string());
        }
    }
    None
}

/// The binary id of the test binary that called `for_all(…)` from `file`, the path cargo passed
/// to rustc, as the module's notes say it's found.
pub(crate) fn binary_id(seen: &Seen, file: &str) -> Option<String> {
    if let Some(id) = &seen.nextest {
        return Some(id.clone());
    }
    let package = seen.package.as_deref()?;
    let parts = in_package(Path::new(file), seen.manifest_dir.as_deref());
    let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
    let target = match parts.as_slice() {
        ["tests", rest @ ..] => target_named(rest).map(str::to_string),
        ["examples", rest @ ..] => target_named(rest).map(|name| format!("example/{name}")),
        ["benches", rest @ ..] => target_named(rest).map(|name| format!("bench/{name}")),
        ["src", "bin", rest @ ..] => target_named(rest).map(|name| format!("bin/{name}")),
        ["src", "main.rs"] => Some(format!("bin/{package}")),
        _ => elsewhere(seen, package),
    };
    Some(match target {
        Some(target) => format!("{package}::{target}"),
        None => package.to_string(),
    })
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

/// A file outside the layout's places for targets: the library's when there is one (`None`), else
/// the binary's whose test binary this is.
fn elsewhere(seen: &Seen, package: &str) -> Option<String> {
    let library = seen
        .manifest_dir
        .as_deref()
        .is_some_and(|dir| dir.join("src").join("lib.rs").is_file());
    if library {
        return None;
    }
    let name = seen.binary.as_deref().and_then(unhashed)?;
    let own = name == package.replace('-', "_");
    Some(format!("bin/{}", if own { package } else { name }))
}

/// A test binary's name without the `-<hash>` of 16 hex digits cargo adds: `teller-0123abcd…` is
/// `teller`.
fn unhashed(binary: &Path) -> Option<&str> {
    let stem = binary.file_stem()?.to_str()?;
    Some(match stem.rsplit_once('-') {
        Some((name, hash)) if hash.len() == 16 && hash.bytes().all(|b| b.is_ascii_hexdigit()) => {
            name
        }
        _ => stem,
    })
}

/// `file`'s parts within its package: after the package's directory, whether the path is whole
/// or relative to the workspace's root, whose end the package's directory shares.
fn in_package(file: &Path, manifest_dir: Option<&Path>) -> Vec<String> {
    let relative = manifest_dir
        .and_then(|dir| file.strip_prefix(dir).ok())
        .unwrap_or(file);
    let parts: Vec<String> = relative
        .components()
        .filter_map(|part| match part {
            Component::Normal(part) => Some(part.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect();
    let starts = |at: &usize| starts_a_package(&parts, *at, manifest_dir);
    // The package's directory says how much of the path is the workspace's, so the last start that
    // fits it is the package's; without it, the first place for targets is.
    let start = match manifest_dir {
        Some(_) => (0..parts.len()).rev().find(starts),
        None => (0..parts.len()).find(starts),
    };
    parts[start.unwrap_or(0)..].to_vec()
}

/// Whether the package's files start at `parts[at]`: a place cargo looks for targets starts it,
/// and the directory before it ends as the package's does.
fn starts_a_package(parts: &[String], at: usize, manifest_dir: Option<&Path>) -> bool {
    let layout = ["src", "tests", "examples", "benches"].contains(&parts[at].as_str());
    let before: PathBuf = parts[..at].iter().collect();
    layout && manifest_dir.is_none_or(|dir| dir.ends_with(&before))
}

#[cfg(test)]
mod tests;
