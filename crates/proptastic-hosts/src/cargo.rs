//! Cargo, as the CLI routes a Rust project to it (the contract's decision 121): `cargo metadata`
//! says the workspace's root, its target directory, and whether `proptastic`, the library, is in
//! its dependency graph. A project without it has no property to run.
//!
//! The members' own dependencies are read first, `--no-deps`, which resolves nothing: a member
//! that is the library or depends on it settles it, and so does a workspace whose members depend on
//! nothing. Only a member that depends on something else, which might bring the library in, has
//! cargo resolve the whole graph.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

/// The library's package, as a project's dependencies name it.
pub const LIBRARY: &str = "proptastic";

/// A Cargo workspace, as `cargo metadata` reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Workspace {
    /// The directory of its root `Cargo.toml`.
    pub root: PathBuf,
    /// Where cargo builds it: `target` in the root, unless the build or `CARGO_TARGET_DIR` says
    /// another.
    pub target: PathBuf,
    /// Whether the library is in its dependency graph, so that its tests can have properties.
    pub proptastic: bool,
    /// Its members, in the order cargo lists them.
    pub packages: Vec<Package>,
}

/// A member of a workspace: its name, as `Cargo.toml` spells it, its directory, and its targets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package {
    /// The package's name, as `Cargo.toml` spells it.
    pub name: String,
    /// The package's directory, where its `Cargo.toml` is.
    pub dir: PathBuf,
    /// Its targets, as `cargo metadata` lists them.
    pub targets: Vec<Target>,
    /// The features it has on unless asked otherwise: those `default` turns on, and those they do.
    pub defaults: BTreeSet<String>,
}

/// A target of a package, as `cargo metadata` says it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    /// Its kind as cargo says it first: `lib`, `bin`, `test`, `example`, `bench`, `proc-macro`,
    /// `custom-build`.
    pub kind: String,
    /// Its name, as `Cargo.toml` spells it.
    pub name: String,
    /// Its crate's root, `src_path`.
    pub root: PathBuf,
}

/// Why cargo couldn't read a workspace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unread {
    /// There's no `cargo` on the PATH.
    NoCargo,
    /// cargo ran and failed, or said what it couldn't read: what it said.
    Failed(String),
}

/// The workspace `dir` is in, read by the `cargo` on `path`, the PATH's value.
pub fn workspace(dir: &Path, path: Option<&str>) -> Result<Workspace, Unread> {
    let cargo = path
        .and_then(|path| crate::on_path("cargo", path))
        .ok_or(Unread::NoCargo)?;
    let members = metadata(&cargo, dir, &["--no-deps"])?;
    let (Some(root), Some(target)) = (
        members["workspace_root"].as_str(),
        members["target_directory"].as_str(),
    ) else {
        return Err(Unread::Failed(
            "cargo metadata named no workspace root or target directory".to_string(),
        ));
    };
    let proptastic = match direct(&members) {
        Some(settled) => settled,
        None => named(&metadata(&cargo, dir, &[])?),
    };
    Ok(Workspace {
        root: PathBuf::from(root),
        target: PathBuf::from(target),
        proptastic,
        packages: members_of(&members),
    })
}

/// The packages `metadata` lists, each by its name, the directory of its `Cargo.toml`, and its
/// targets.
fn members_of(metadata: &Value) -> Vec<Package> {
    packages(metadata)
        .filter_map(|package| {
            let name = package["name"].as_str()?;
            let manifest = Path::new(package["manifest_path"].as_str()?);
            Some(Package {
                name: name.to_string(),
                dir: manifest.parent()?.to_path_buf(),
                targets: targets_of(package),
                defaults: defaults_of(package),
            })
        })
        .collect()
}

/// The features `cargo metadata` says `package` turns on by default, and those they turn on.
fn defaults_of(package: &Value) -> BTreeSet<String> {
    let mut on = BTreeSet::new();
    let mut waiting = vec!["default".to_string()];
    while let Some(feature) = waiting.pop() {
        let turns_on = package["features"][&feature].as_array();
        if on.insert(feature) {
            let turns_on = turns_on.into_iter().flatten().filter_map(Value::as_str);
            waiting.extend(turns_on.map(str::to_string));
        }
    }
    on.remove("default");
    on
}

/// The targets `cargo metadata` says `package` has.
fn targets_of(package: &Value) -> Vec<Target> {
    let targets = package["targets"].as_array().into_iter().flatten();
    targets
        .filter_map(|target| {
            Some(Target {
                kind: target["kind"][0].as_str()?.to_string(),
                name: target["name"].as_str()?.to_string(),
                root: PathBuf::from(target["src_path"].as_str()?),
            })
        })
        .collect()
}

/// What `cargo metadata` says of the workspace `dir` is in, with `extra` after its format. Its
/// error is quoted in proptastic's, so it comes without colour, whatever `CARGO_TERM_COLOR` says.
fn metadata(cargo: &str, dir: &Path, extra: &[&str]) -> Result<Value, Unread> {
    let output = Command::new(cargo)
        .args(["metadata", "--format-version", "1"])
        .args(extra)
        .env("CARGO_TERM_COLOR", "never")
        .current_dir(dir)
        .output()
        .map_err(|error| Unread::Failed(format!("couldn't run {cargo}: {error}")))?;
    if !output.status.success() {
        let said = String::from_utf8_lossy(&output.stderr);
        return Err(Unread::Failed(said.trim().to_string()));
    }
    serde_json::from_slice(&output.stdout)
        .map_err(|error| Unread::Failed(format!("cargo metadata wrote no JSON: {error}")))
}

/// Whether the library is in the graph, by the members alone: yes when one is the library or
/// depends on it, no when none depends on anything, and `None` when that takes the whole graph.
fn direct(members: &Value) -> Option<bool> {
    if named(members) || packages(members).any(|member| depends(member).any(is_library)) {
        return Some(true);
    }
    packages(members)
        .all(|member| depends(member).next().is_none())
        .then_some(false)
}

/// Whether one of the packages `metadata` lists is the library.
fn named(metadata: &Value) -> bool {
    packages(metadata).any(is_library)
}

fn is_library(package: &Value) -> bool {
    package["name"] == LIBRARY
}

fn packages(metadata: &Value) -> impl Iterator<Item = &Value> {
    metadata["packages"].as_array().into_iter().flatten()
}

fn depends(package: &Value) -> impl Iterator<Item = &Value> {
    package["dependencies"].as_array().into_iter().flatten()
}

mod added;
mod built;
mod host;
pub mod nextest;

pub use built::{Binary, binaries, binary_id, rlib, target};
pub use host::{Cargo, MANIFEST_PATH, PROBES};

#[cfg(test)]
mod tests;
