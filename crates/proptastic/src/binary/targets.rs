//! A package's targets, as cargo finds them: the `[lib]`, `[[bin]]`, `[[test]]`, `[[example]]` and
//! `[[bench]]` tables of its `Cargo.toml`, each by its `name` and `path`, then those cargo's
//! layout finds at a path no table has: `src/lib.rs`, `src/main.rs` (the package's own binary),
//! and `<name>.rs` or `<name>/main.rs` in `src/bin`, `tests`, `examples` and `benches`.
//!
//! `Cargo.toml` is read a line at a time, as cargo writes it, not parsed: a table's keys on lines
//! of their own after its header, each value a string in quotes.

use std::path::{Path, PathBuf};

/// What a target builds, as cargo calls it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Lib,
    Bin,
    Test,
    Example,
    Bench,
}

/// The places cargo's layout finds each kind of target in, beside `src/lib.rs` and `src/main.rs`.
const PLACES: [(&str, Kind); 4] = [
    ("src/bin", Kind::Bin),
    ("tests", Kind::Test),
    ("examples", Kind::Example),
    ("benches", Kind::Bench),
];

/// A target of a package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Target {
    pub kind: Kind,
    /// Its name, as `Cargo.toml` spells it, and nextest after it.
    pub name: String,
    /// Its crate's root, within the package's directory.
    pub root: PathBuf,
}

impl Target {
    /// The name cargo builds its crate, and its test binary, by: its name with each `-` as `_`.
    pub(crate) fn crate_name(&self) -> String {
        self.name.replace('-', "_")
    }

    /// Its test binary's id, as nextest names it, in `package`: `bank` for the library's,
    /// `bank::transfers` for a test's, `bank::bin/teller`, `bank::example/statement` and
    /// `bank::bench/interest`.
    pub(crate) fn binary_id(&self, package: &str) -> String {
        let name = &self.name;
        match self.kind {
            Kind::Lib => package.to_string(),
            Kind::Bin => format!("{package}::bin/{name}"),
            Kind::Test => format!("{package}::{name}"),
            Kind::Example => format!("{package}::example/{name}"),
            Kind::Bench => format!("{package}::bench/{name}"),
        }
    }
}

/// A table of a `Cargo.toml`: its header, and its `name` and `path`.
#[derive(Debug, Default)]
struct Table {
    header: String,
    name: Option<String>,
    path: Option<String>,
}

/// The targets of `package`, in `dir`, whose `Cargo.toml` is `manifest`: its tables', then the
/// layout's at a root no table has.
pub(crate) fn targets(dir: &Path, package: &str, manifest: &str) -> Vec<Target> {
    let mut targets: Vec<Target> = tables(manifest)
        .into_iter()
        .filter_map(|table| tabled(dir, package, table))
        .collect();
    for found in layout(dir, package) {
        if !targets.iter().any(|target| target.root == found.root) {
            targets.push(found);
        }
    }
    targets
}

/// The `name` in a `Cargo.toml`'s `[package]` table, as cargo writes one: `name = "bank"` on a line
/// of its own. A name can't be inherited from the workspace, so it's always there.
pub(crate) fn package_name(manifest: &str) -> Option<String> {
    tables(manifest)
        .into_iter()
        .find(|table| table.header == "[package]")?
        .name
}

/// The target a table of `package`'s, in `dir`, says, when it's one: a target's table without a
/// `name` isn't, but the library's takes the package's.
fn tabled(dir: &Path, package: &str, table: Table) -> Option<Target> {
    let kind = match table.header.as_str() {
        "[lib]" => Kind::Lib,
        "[[bin]]" => Kind::Bin,
        "[[test]]" => Kind::Test,
        "[[example]]" => Kind::Example,
        "[[bench]]" => Kind::Bench,
        _ => return None,
    };
    let name = match (table.name, kind) {
        (Some(name), _) => name,
        (None, Kind::Lib) => package.to_string(),
        (None, _) => return None,
    };
    let root = match table.path {
        Some(path) => PathBuf::from(path),
        None => default_root(dir, kind, &name, package),
    };
    Some(Target { kind, name, root })
}

/// Where cargo looks for a target `name` of `kind` its table gives no `path`: the first of its
/// places that's there, else the first.
fn default_root(dir: &Path, kind: Kind, name: &str, package: &str) -> PathBuf {
    let mut candidates = vec![];
    match PLACES.iter().find(|(_, of)| *of == kind) {
        Some((place, _)) => {
            candidates.push(Path::new(place).join(format!("{name}.rs")));
            candidates.push(Path::new(place).join(name).join("main.rs"));
        }
        None => candidates.push(PathBuf::from("src/lib.rs")),
    }
    if kind == Kind::Bin && name == package {
        candidates.push(PathBuf::from("src/main.rs"));
    }
    let found = candidates.iter().find(|root| dir.join(root).is_file());
    found.unwrap_or(&candidates[0]).clone()
}

/// The targets cargo's layout finds in `dir`, `package`'s directory.
fn layout(dir: &Path, package: &str) -> Vec<Target> {
    let mut found = Vec::new();
    for (root, kind) in [("src/lib.rs", Kind::Lib), ("src/main.rs", Kind::Bin)] {
        if dir.join(root).is_file() {
            found.push(Target {
                kind,
                name: package.to_string(),
                root: PathBuf::from(root),
            });
        }
    }
    for (place, kind) in PLACES {
        for (name, root) in roots(&dir.join(place)) {
            let root = Path::new(place).join(root);
            found.push(Target { kind, name, root });
        }
    }
    found
}

/// The roots of the targets in a place, `tests`, by name: `<name>.rs`, and `<name>/main.rs`, in
/// order of their names.
fn roots(place: &Path) -> Vec<(String, PathBuf)> {
    let Ok(entries) = std::fs::read_dir(place) else {
        return Vec::new();
    };
    let mut roots: Vec<(String, PathBuf)> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let path = entry.path();
            let name = path.file_name()?.to_str()?.to_string();
            if path.is_dir() {
                let root = Path::new(&name).join("main.rs");
                return path.join("main.rs").is_file().then_some((name, root));
            }
            let stem = name.strip_suffix(".rs")?.to_string();
            Some((stem, PathBuf::from(name)))
        })
        .collect();
    roots.sort();
    roots
}

/// The tables of `manifest`, a `Cargo.toml`, each with its `name` and `path`: the first of each.
/// The lines before the first header are a table with no header.
fn tables(manifest: &str) -> Vec<Table> {
    let mut tables = Vec::new();
    let mut table = Table::default();
    for line in manifest.lines().map(str::trim) {
        if line.starts_with('[') {
            let header = line.split('#').next().unwrap_or_default().trim_end();
            let next = Table {
                header: header.to_string(),
                ..Table::default()
            };
            tables.push(std::mem::replace(&mut table, next));
        } else if let Some(name) = string(line, "name") {
            table.name.get_or_insert(name);
        } else if let Some(path) = string(line, "path") {
            table.path.get_or_insert(path);
        }
    }
    tables.push(table);
    tables
}

/// The string `line` gives `key`, `name = "bank"`, in double quotes or single.
fn string(line: &str, key: &str) -> Option<String> {
    let value = line.strip_prefix(key)?.trim_start().strip_prefix('=')?;
    let quoted = value.trim();
    let name = quoted
        .strip_prefix('"')
        .and_then(|rest| rest.split_once('"'))
        .or_else(|| {
            quoted
                .strip_prefix('\'')
                .and_then(|rest| rest.split_once('\''))
        });
    name.map(|(name, _)| name.to_string())
}
