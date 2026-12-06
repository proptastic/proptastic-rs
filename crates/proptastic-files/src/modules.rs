//! Which source files a Rust crate is built from: its root, and each file a `mod` line reaches
//! from it, as rustc finds them. The library tells a binary's unit tests from its library's by
//! it, where the two are named alike, and the CLI which test binary a source is built into: one
//! rule, so the two agree (the contract's decision 125).
//!
//! `mod name;` in the crate's root or in a `mod.rs` is `name.rs` or `name/mod.rs` beside it; in
//! any other file, `foo.rs`, it's under `foo/`. A `#[path = "…"]` on its line or the lines above
//! says the file instead, from the directory the declaring file is in. The sources are read a
//! line at a time, never parsed: a `mod` inside an inline module's braces, or one a macro writes,
//! isn't followed, and a file that isn't there is left out.

use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};

/// A `mod` line: the module's name and the `#[path]` it was given.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Declared {
    name: String,
    path: Option<String>,
}

/// The files of the crate whose root is `root`: the root and every file its `mod` lines reach,
/// each [`normal`]; none when there's no root.
pub fn reached(root: &Path) -> BTreeSet<PathBuf> {
    let mut reached = BTreeSet::new();
    let mut waiting = vec![(normal(root), true)];
    while let Some((file, is_root)) = waiting.pop() {
        if reached.contains(&file) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&file) else {
            continue;
        };
        for declared in declared(&text) {
            if let Some(found) = found(&file, is_root, &declared) {
                waiting.push((found, false));
            }
        }
        reached.insert(file);
    }
    reached
}

/// Whether `file` is one of the files of the crate whose root is `root`.
pub fn reaches(root: &Path, file: &Path) -> bool {
    reached(root).contains(&normal(file))
}

/// `path` with each `.` taken out and each `..` taking the part before it away, without asking
/// the file system, so two spellings of one file compare equal.
pub fn normal(path: &Path) -> PathBuf {
    let mut parts: Vec<Component<'_>> = Vec::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir if matches!(parts.last(), Some(Component::Normal(_))) => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    parts.iter().collect()
}

/// The modules `text`, a source file, declares in a file of their own, in order.
fn declared(text: &str) -> Vec<Declared> {
    let mut found = Vec::new();
    let mut path = None;
    for line in text.lines() {
        let (given, rest) = attributes(line.trim());
        path = given.or(path);
        if rest.is_empty() || rest.starts_with("//") {
            continue;
        }
        if let Some(name) = module(rest) {
            found.push(Declared {
                name: name.to_string(),
                path: path.clone(),
            });
        }
        path = None;
    }
    found
}

/// The `#[path = "…"]` among the attributes `line` starts with, and what's after them.
fn attributes(mut line: &str) -> (Option<String>, &str) {
    let mut path = None;
    while let Some(rest) = line.strip_prefix("#[") {
        let Some((attribute, after)) = rest.split_once(']') else {
            break;
        };
        path = quoted_path(attribute).or(path);
        line = after.trim_start();
    }
    (path, line)
}

/// The file an attribute's text, `path = "tests.rs"`, names, when it's a `#[path]`.
fn quoted_path(attribute: &str) -> Option<String> {
    let value = attribute.trim().strip_prefix("path")?.trim_start();
    let quoted = value.strip_prefix('=')?.trim();
    let (path, _) = quoted.strip_prefix('"')?.split_once('"')?;
    Some(path.to_string())
}

/// The name a line declares a module of its own file by, `pub(crate) mod tests;`: none for an
/// inline module, `mod tests {`, or any other line.
fn module(line: &str) -> Option<&str> {
    let mut rest = line;
    if let Some(after) = rest.strip_prefix("pub") {
        rest = after.trim_start();
        if let Some(scoped) = rest.strip_prefix('(') {
            rest = scoped.split_once(')')?.1.trim_start();
        }
    }
    let (name, _) = rest.strip_prefix("mod ")?.split_once(';')?;
    let name = name.trim();
    let name = name.strip_prefix("r#").unwrap_or(name);
    let plain = !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    plain.then_some(name)
}

/// The file `declared` is, as `file`, the crate's root when `is_root` says, declares it.
fn found(file: &Path, is_root: bool, declared: &Declared) -> Option<PathBuf> {
    let dir = file.parent()?;
    if let Some(path) = &declared.path {
        let named = normal(&dir.join(path));
        return named.is_file().then_some(named);
    }
    let owns_its_dir = is_root || file.file_name().is_some_and(|name| name == "mod.rs");
    let base = if owns_its_dir {
        dir.to_path_buf()
    } else {
        dir.join(file.file_stem()?)
    };
    let name = &declared.name;
    [
        base.join(format!("{name}.rs")),
        base.join(name).join("mod.rs"),
    ]
    .into_iter()
    .find(|candidate| candidate.is_file())
}

#[cfg(test)]
mod tests;
