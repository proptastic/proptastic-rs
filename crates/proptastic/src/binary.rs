//! Which test binary a property runs in, by its binary id as nextest names it (the `identity`
//! binding, E2; decision 116): `bank` for the library's unit tests, `bank::transfers` for
//! `tests/transfers.rs`, `bank::bin/teller` for a binary's, and `bank::example/<name>` and
//! `bank::bench/<name>`, the package as `Cargo.toml` spells it. cargo builds a test binary for each
//! target, each with test paths of its own, so the id needs the binary to keep two tests with the
//! same path apart.
//!
//! Under nextest it's `NEXTEST_BINARY_ID`. Under cargo it's the package's, `CARGO_PKG_NAME`, and
//! the test binary's own name without cargo's hash, which is its target's crate name, the target's
//! name with each `-` as `_` (decision 125): matched with the package's targets, as `Cargo.toml`
//! names them or cargo's layout finds them ([`targets`]), it says the target, and how nextest
//! spells it. `time`'s `[[test]] name = "tests"` at `tests/integration/main.rs` is `time::tests`,
//! wherever in it `for_all(…)` is called, as nextest names it, so a property has one id under both.
//!
//! The file `for_all(…)` was called from decides only what the name can't. A library and a binary
//! of one name, as `hexyl`'s, build unit-test binaries of one name, so a property there is the
//! binary's when its file is the binary's root or a module that root declares, followed through
//! its `mod` lines ([`proptastic_files::modules`]), and the library's otherwise. A binary no
//! target is named for, as rustdoc's for a doctest, is the library's; so is every binary when the
//! package's directory, `CARGO_MANIFEST_DIR`, isn't known. `.id(…)` names a property, never its
//! binary.
//!
//! A runner that starts the test binary itself, as mutastic does, may set `CARGO_MANIFEST_DIR` and
//! not `CARGO_PKG_NAME`; then the package's name is read from its `Cargo.toml`, so a property keeps
//! the id, and the counterexample, it has under cargo. Without a package to go by, as when a test
//! binary runs outside cargo, there's no binary id.

use std::path::{Component, Path, PathBuf};

use proptastic_files::modules;

use targets::{Kind, Target, package_name};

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

/// The binary id of the test binary that called `for_all(…)` from `file`, the path cargo passed
/// to rustc, as the module's notes say it's found.
pub(crate) fn binary_id(seen: &Seen, file: &str) -> Option<String> {
    if let Some(id) = &seen.nextest {
        return Some(id.clone());
    }
    let package = seen.package.as_deref()?;
    let target = seen
        .binary
        .as_deref()
        .and_then(unhashed)
        .and_then(|name| named(seen, package, name, file));
    Some(target.map_or_else(|| package.to_string(), |target| target.binary_id(package)))
}

/// The target of `package` whose test binary is `name`, where `seen` shows the package's
/// directory: of a library and a binary by that name, the binary when `file` is among its
/// sources, and the library when it isn't.
fn named(seen: &Seen, package: &str, name: &str, file: &str) -> Option<Target> {
    let dir = seen.manifest_dir.as_deref()?;
    let manifest = std::fs::read_to_string(dir.join("Cargo.toml")).unwrap_or_default();
    let mut alike: Vec<Target> = targets::targets(dir, package, &manifest)
        .into_iter()
        .filter(|target| target.crate_name() == name)
        .collect();
    if alike.len() > 1 {
        let file = dir.join(in_package(Path::new(file), dir));
        let holds = |target: &Target| modules::reaches(&dir.join(&target.root), &file);
        // The binary whose sources hold the file first, then the library.
        alike.sort_by_key(|target| (!holds(target), target.kind != Kind::Lib));
    }
    alike.into_iter().next()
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

/// `file`'s path within its package, in `dir`: after the package's directory, whether the path is
/// whole or relative to the workspace's root, whose end the package's directory shares.
fn in_package(file: &Path, dir: &Path) -> PathBuf {
    let relative = file.strip_prefix(dir).unwrap_or(file);
    let parts: Vec<String> = relative
        .components()
        .filter_map(|part| match part {
            Component::Normal(part) => Some(part.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect();
    // The package's directory says how much of the path is the workspace's, so the last start that
    // fits it is the package's.
    let start = (0..parts.len())
        .rev()
        .find(|at| starts_a_package(&parts, *at, dir));
    parts[start.unwrap_or(0)..].iter().collect()
}

/// Whether the package's files start at `parts[at]`: a place cargo looks for targets starts it,
/// and the directory before it ends as the package's does.
fn starts_a_package(parts: &[String], at: usize, dir: &Path) -> bool {
    let layout = ["src", "tests", "examples", "benches"].contains(&parts[at].as_str());
    let before: PathBuf = parts[..at].iter().collect();
    layout && dir.ends_with(&before)
}

mod targets;

#[cfg(test)]
mod tests;
