//! The library's public names, read from its sources as rustfmt lays them out: each `pub` item
//! at a file's top, each `pub fn` in an inherent `impl` or a macro, each method of a `pub trait`,
//! and each name a `pub use` re-exports, less what `#[doc(hidden)]` or `#[cfg(test)]` hides.
//!
//! rustdoc's JSON would say the same with no reading of layout, but it is unstable, behind
//! `-Z unstable-options` on a nightly toolchain, and its format moves from one release to the
//! next; the library is built on stable, 1.85 and on. rustfmt's layout is held by `just lint`,
//! so a name the scan misses is a name laid out as rustfmt never lays one out.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// What the scan found, by kind.
#[derive(Debug, Default)]
pub struct Surface {
    /// Free functions and methods: the words an author writes.
    pub functions: BTreeSet<String>,
    /// Structs, enums, traits and type aliases, and the derives re-exported beside them.
    pub types: BTreeSet<String>,
    /// The types `proptastic::domains` re-exports: those the domain functions return (R8).
    pub domain_types: BTreeSet<String>,
    /// Public constants, as `alphabets::LOWERCASE`.
    pub constants: BTreeSet<String>,
    /// Public modules, as `proptastic::domains`.
    pub modules: BTreeSet<String>,
    /// The lower-case names a `pub use` re-exports, a function's or a module's.
    reexported: BTreeSet<String>,
}

/// Which of a surface's sets a name goes in.
type Kind = fn(&mut Surface) -> &mut BTreeSet<String>;

/// Where the item a line is in belongs.
#[derive(Clone, PartialEq)]
enum Owner {
    /// A file's top, or an item whose insides add no names.
    Top,
    /// An inherent `impl` of the type named, whose `pub fn`s are its methods.
    Impl(String),
    /// A `pub trait`, whose every `fn` is a method an author may call.
    Trait,
    /// A `macro_rules!`, whose `pub fn`s are methods of the public types it's called for.
    Macro,
}

/// One file's lines, read in order.
struct Reading<'a> {
    surface: &'a mut Surface,
    hidden: &'a BTreeSet<String>,
    owner: Owner,
    /// The attributes and doc comments since the last item.
    attributes: Vec<String>,
}

impl Surface {
    /// The public names of the crate whose sources are under `src`.
    pub fn of(src: &Path) -> Self {
        let files = sources(src);
        let mut surface = Self::default();
        let hidden = hidden_reexports(&files);
        for file in &files {
            let text = std::fs::read_to_string(file).unwrap();
            let mut reading = Reading {
                surface: &mut surface,
                hidden: &hidden,
                owner: Owner::Top,
                attributes: Vec::new(),
            };
            let lines: Vec<&str> = text.lines().collect();
            for (at, line) in lines.iter().enumerate() {
                reading.line(line, &lines[at..]);
            }
        }
        let domains = std::fs::read_to_string(src.join("domains.rs")).unwrap();
        let statements = domains.match_indices("\npub use ");
        let names = statements.flat_map(|(at, _)| reexports(&domains[at..]));
        surface.domain_types = names.filter(|name| starts_upper(name)).collect();
        // A module a `pub use` re-exports, as `domains::alphabets`, is a module, not a function;
        // a function declared with a module's name, as `internet::domains`, is still a function.
        let modules = &surface.modules;
        let reexported = &surface.reexported;
        surface
            .functions
            .retain(|name| !(modules.contains(name) && reexported.contains(name)));
        surface
    }
}

impl Reading<'_> {
    fn line(&mut self, line: &str, rest: &[&str]) {
        let trimmed = line.trim_start();
        if trimmed.starts_with("#[") || trimmed.starts_with("//") {
            self.attributes.push(trimmed.to_string());
            return;
        }
        let hidden = self
            .attributes
            .iter()
            .any(|said| said.contains("doc(hidden)") || said.contains("cfg(test)"));
        self.attributes.clear();
        if line.starts_with(char::is_whitespace) {
            self.inside(trimmed, hidden);
        } else if !line.is_empty() {
            self.top(line, rest, hidden);
        }
    }

    /// A line at a file's top, which starts an item or ends one.
    fn top(&mut self, line: &str, rest: &[&str], hidden: bool) {
        self.owner = Owner::Top;
        if line.starts_with("impl") {
            self.owner = impl_of(rest).map_or(Owner::Top, Owner::Impl);
        } else if line.starts_with("macro_rules!") {
            self.owner = Owner::Macro;
        } else if let Some(name) = item(line, "pub trait ") {
            self.owner = Owner::Trait;
            self.add(hidden, |surface| &mut surface.types, name);
        } else if line.starts_with("pub use ") && !hidden {
            for name in reexports(&rest.join("\n")) {
                self.reexported(name);
            }
        } else {
            self.declared(line, hidden);
        }
    }

    /// A `pub` item at a file's top: a function, a type, a constant or a module.
    fn declared(&mut self, line: &str, hidden: bool) {
        let kinds: [(&str, Kind); 7] = [
            ("pub fn ", |surface| &mut surface.functions),
            ("pub const fn ", |surface| &mut surface.functions),
            ("pub struct ", |surface| &mut surface.types),
            ("pub enum ", |surface| &mut surface.types),
            ("pub type ", |surface| &mut surface.types),
            ("pub const ", |surface| &mut surface.constants),
            ("pub mod ", |surface| &mut surface.modules),
        ];
        for (start, kind) in kinds {
            if let Some(name) = item(line, start) {
                self.add(hidden, kind, name);
                return;
            }
        }
    }

    /// A line inside an item: a method, if the item has public ones.
    fn inside(&mut self, trimmed: &str, hidden: bool) {
        let method = match &self.owner {
            Owner::Impl(owner) if self.hidden.contains(owner) => None,
            Owner::Impl(_) | Owner::Macro => {
                item(trimmed, "pub fn ").or_else(|| item(trimmed, "pub const fn "))
            }
            Owner::Trait => item(trimmed, "fn "),
            Owner::Top => None,
        };
        if let Some(name) = method {
            self.add(hidden, |surface| &mut surface.functions, name);
        }
    }

    fn reexported(&mut self, name: String) {
        if name == "self" || self.hidden.contains(&name) {
            return;
        }
        let kind: Kind = if name.bytes().all(|b| b.is_ascii_uppercase() || b == b'_') {
            |surface| &mut surface.constants
        } else if starts_upper(&name) {
            |surface| &mut surface.types
        } else {
            self.surface.reexported.insert(name.clone());
            |surface| &mut surface.functions
        };
        self.add(false, kind, name);
    }

    fn add(&mut self, hidden: bool, kind: Kind, name: String) {
        if !hidden {
            kind(self.surface).insert(name);
        }
    }
}

/// Every `.rs` file under `src`, but the unit tests': a `tests.rs`, or a file under `tests/`.
fn sources(src: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut dirs = vec![src.to_path_buf()];
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            if path.is_dir() && name != "tests" {
                dirs.push(path);
            } else if name.ends_with(".rs") && name != "tests.rs" {
                files.push(path);
            }
        }
    }
    files.sort();
    files
}

/// The names `#[doc(hidden)] pub use` re-exports, for the derives: their methods are hidden too.
fn hidden_reexports(files: &[PathBuf]) -> BTreeSet<String> {
    let mut hidden = BTreeSet::new();
    for file in files {
        let text = std::fs::read_to_string(file).unwrap();
        for (at, _) in text.match_indices("#[doc(hidden)]\npub use ") {
            let statement = &text[at + "#[doc(hidden)]\n".len()..];
            hidden.extend(reexports(statement));
        }
    }
    hidden
}

/// The names the `pub use` statement at the start of `text` brings in: `pub use a::{B, c};`
/// brings in `B` and `c`.
fn reexports(text: &str) -> Vec<String> {
    let Some(used) = text.trim_start().strip_prefix("pub use ") else {
        return Vec::new();
    };
    let statement = used.split(';').next().unwrap_or(used);
    let listed = match statement.split_once('{') {
        Some((_, listed)) => listed.trim_end_matches(|c: char| c == '}' || c.is_whitespace()),
        None => statement.rsplit("::").next().unwrap_or(statement),
    };
    listed
        .split(',')
        .map(|name| {
            name.rsplit(" as ")
                .next()
                .unwrap_or(name)
                .trim()
                .to_string()
        })
        .filter(|name| !name.is_empty())
        .collect()
}

/// The name an item that starts `line` with `start` declares: `pub fn lists<T>(…)` is `lists`.
fn item(line: &str, start: &str) -> Option<String> {
    let rest = line.strip_prefix(start)?;
    let name: String = rest
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '_')
        .collect();
    (!name.is_empty()).then_some(name)
}

/// The type an inherent `impl` whose header starts `rest` is for; none for a trait's.
fn impl_of(rest: &[&str]) -> Option<String> {
    let header: String = rest
        .iter()
        .take_while(|line| !line.ends_with('{') && !line.ends_with(';'))
        .chain(
            rest.iter()
                .find(|line| line.ends_with('{') || line.ends_with(';')),
        )
        .copied()
        .collect::<Vec<&str>>()
        .join(" ");
    let header = header.split(" where ").next().unwrap_or(&header);
    if header.contains(" for ") {
        return None;
    }
    let after = header.strip_prefix("impl")?;
    let after = skip_generics(after.trim_start());
    let path = after.trim_start().split(['<', ' ', '{']).next()?;
    Some(path.rsplit("::").next()?.to_string())
}

/// `text` after the angle brackets it starts with, if it starts with any.
fn skip_generics(text: &str) -> &str {
    if !text.starts_with('<') {
        return text;
    }
    let mut depth = 0;
    let mut before = ' ';
    for (at, c) in text.char_indices() {
        match (before, c) {
            (_, '<') => depth += 1,
            ('-', '>') => {}
            (_, '>') => depth -= 1,
            _ => {}
        }
        before = c;
        if depth == 0 {
            return &text[at + 1..];
        }
    }
    ""
}

fn starts_upper(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_uppercase())
}
