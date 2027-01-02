//! The test sources that make a property, found by the words of their code alone: a call in a
//! comment or a string isn't one. Nothing is compiled, so a word of the same name from elsewhere
//! counts as one.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use proptastic_files::manifest::Property;
use proptastic_files::modules;
use proptastic_hosts::cargo::{Package, Workspace};

use super::causes::{self, Builds, Cause};

/// A language's words, as a finding says them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Language {
    Jvm,
    Rust,
    Swift,
    Csharp,
    Fsharp,
}

impl Language {
    /// The language of the file `path`, by its name's ending.
    pub(super) fn of(path: &str) -> Option<Self> {
        match path.rsplit_once('.')?.1 {
            "java" | "kt" | "groovy" => Some(Self::Jvm),
            "rs" => Some(Self::Rust),
            "swift" => Some(Self::Swift),
            "cs" => Some(Self::Csharp),
            "fs" => Some(Self::Fsharp),
            _ => None,
        }
    }

    /// What makes a property.
    pub(super) fn makes(self) -> &'static str {
        match self {
            Self::Rust => "for_all",
            Self::Csharp => "ForAll",
            _ => "forAll",
        }
    }

    /// The word `name` of a chain, as its code has it: `.seed(…)`, C#'s `.Seed(…)`, F#'s `seed`.
    pub(super) fn chained(self, name: &str) -> String {
        match self {
            Self::Csharp => format!(".{}(…)", capitalised(name)),
            Self::Fsharp => name.to_string(),
            _ => format!(".{name}(…)"),
        }
    }

    /// The word `name`, as its code has it: `assume`, C#'s `Assume`.
    pub(super) fn word(self, name: &str) -> String {
        match self {
            Self::Csharp => capitalised(name),
            _ => name.to_string(),
        }
    }
}

fn capitalised(name: &str) -> String {
    let (first, rest) = name.split_at(name.len().min(1));
    format!("{}{rest}", first.to_ascii_uppercase())
}

/// A test source that makes a property.
#[derive(Debug, Clone)]
pub(super) struct Calls {
    /// Its path from the project's directory, with `/`.
    path: String,
    pub(super) language: Language,
    /// Whether anything in it ends a chain, so its properties run.
    pub(super) ends: bool,
    /// What its text or the build's says keeps its properties out of a run.
    pub(super) kept_out: Option<Cause>,
}

impl Calls {
    /// The file's name; in Rust, where many are `tests.rs`, its path.
    pub(super) fn name(&self) -> &str {
        match self.language {
            Language::Rust => &self.path,
            _ => file_name(&self.path),
        }
    }

    /// The class a JVM file is named for: `com.example.SortTest`.
    pub(super) fn class(&self) -> Option<String> {
        let inside = under_a_source_set(&self.path)?;
        Some(inside.rsplit_once('.')?.0.replace('/', "."))
    }

    /// Whether `property`, one of a manifest's, is made in it: by the place the manifest has for
    /// it, whose path is from a source root, a package or a module the edition chooses.
    pub(super) fn has(&self, property: &Property) -> bool {
        let placed = property.at.as_ref().is_some_and(|at| {
            let at = at.path.replace('\\', "/");
            let named_alone = matches!(
                self.language,
                Language::Swift | Language::Csharp | Language::Fsharp
            );
            self.path == at
                || self.path.ends_with(&format!("/{at}"))
                || at.ends_with(&format!("/{}", self.path))
                || named_alone && file_name(&at) == file_name(&self.path)
        });
        placed
            || self.class().is_some_and(|class| {
                property
                    .class
                    .strip_prefix(&class)
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with('$'))
            })
    }
}

fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// What's under a JVM test source set's root, `src/test/java/`, in `path`: none for the code under
/// test, in `main`, or for what isn't a source.
fn under_a_source_set(path: &str) -> Option<&str> {
    let mut rest = path;
    loop {
        let after = match rest.strip_prefix("src/") {
            Some(after) => after,
            None => {
                rest = rest.split_once('/')?.1;
                continue;
            }
        };
        let (set, inside) = after.split_once('/')?;
        let (language, file) = inside.split_once('/')?;
        if matches!(language, "java" | "kotlin" | "groovy") {
            return (set != "main").then_some(file);
        }
        rest = after;
    }
}

/// The test sources of a Rust project that make a property, in the order of their paths: those the
/// crates of its members within `dir` reach, as cargo runs no other file's tests.
pub(super) fn in_crates(workspace: &Workspace, dir: &Path) -> Vec<Calls> {
    let inside = |package: &&Package| package.dir.starts_with(dir);
    let every = !workspace.packages.iter().any(|package| inside(&package));
    let files: BTreeSet<PathBuf> = workspace
        .packages
        .iter()
        .filter(|package| every || inside(package))
        .flat_map(|package| &package.targets)
        .filter(|target| !matches!(target.kind.as_str(), "example" | "bench" | "custom-build"))
        .flat_map(|target| modules::reached(&target.root))
        .collect();
    let root = if every { &workspace.root } else { dir };
    let packages = workspace
        .packages
        .iter()
        .filter(|package| every || inside(package));
    let mut found: Vec<Calls> = files
        .iter()
        .filter_map(|file| read(root, file, &Builds::default()))
        .collect();
    for package in packages {
        gated(package, root, &mut found);
        found.extend(unreached(package, root));
    }
    found.sort_by(|a, b| a.path.cmp(&b.path));
    found.dedup_by(|a, b| a.path == b.path);
    helpers(&files, root, &mut found);
    found
}

/// Takes back what `found` says of a function that's no test where another of `files` calls it: it
/// makes a property for the test that does.
fn helpers<'a>(
    files: impl IntoIterator<Item = &'a PathBuf> + Copy,
    root: &Path,
    found: &mut [Calls],
) {
    for calls in found {
        let Some(Cause::Unmarked { function, .. }) = &calls.kept_out else {
            continue;
        };
        let called = files.into_iter().any(|file| {
            let other = inside(root, file).is_none_or(|path| path != calls.path);
            let language = Language::of(&file.to_string_lossy());
            other
                && language
                    .zip(std::fs::read_to_string(file).ok())
                    .is_some_and(|(language, text)| {
                        words(&code(&text, language), function).next().is_some()
                    })
        });
        if called {
            calls.kept_out = None;
        }
    }
}

/// Says which of `found`, in `package`, are compiled only with a feature that's off by default.
fn gated(package: &Package, root: &Path, found: &mut [Calls]) {
    for calls in found {
        let file = root.join(&calls.path);
        if !file.starts_with(&package.dir) {
            continue;
        }
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        let off = causes::feature(&text).filter(|feature| !package.defaults.contains(*feature));
        if let Some(feature) = off {
            calls.kept_out = Some(Cause::Feature(feature.to_string()));
        }
    }
}

/// The sources of `package` that make a property and that no `mod` names, so cargo compiles none
/// of them: it has them in `src` or `tests`, and no target reaches them.
fn unreached(package: &Package, root: &Path) -> Vec<Calls> {
    let roots = package.targets.iter().map(|target| &target.root);
    let reached: BTreeSet<PathBuf> = roots.flat_map(|root| modules::reached(root)).collect();
    let mut files = BTreeSet::new();
    for sources in ["src", "tests"] {
        walk(&package.dir.join(sources), false, true, &mut files);
    }
    files
        .iter()
        .filter(|file| file.extension().is_some_and(|ending| ending == "rs"))
        .filter(|file| !reached.contains(&modules::normal(file)))
        .filter_map(|file| {
            let mut calls = read(root, file, &Builds::default())?;
            calls.kept_out = Some(named_by(file, &package.dir, root));
            Some(calls)
        })
        .collect()
}

/// The line that would have cargo compile `file`, and the file above it in `package`, where that's
/// there: `mod price_props;` in `src/lib.rs`.
fn named_by(file: &Path, package: &Path, root: &Path) -> Cause {
    let own = |path: &Path| {
        path.file_stem()
            .map(|name| name.to_string_lossy().into_owned())
    };
    let dir = file.parent().unwrap_or(package);
    // `a/mod.rs` is the module `a`, of the directory above
    let (name, dir) = match own(file) {
        Some(name) if name == "mod" => (own(dir), dir.parent().unwrap_or(package)),
        name => (name, dir),
    };
    let above: Vec<PathBuf> = if dir == package.join("src") {
        vec![dir.join("lib.rs"), dir.join("main.rs")]
    } else if dir == package.join("tests") {
        Vec::new()
    } else {
        vec![dir.with_extension("rs"), dir.join("mod.rs")]
    };
    let into = above.iter().find(|above| above.is_file());
    Cause::Unreached {
        line: format!("mod {};", name.unwrap_or_default()),
        into: into.and_then(|above| inside(root, above)),
    }
}

/// The test sources under `dir` that make a property, in the order of their paths. What a build
/// writes, and a build of its own below, are left out.
pub(super) fn under(dir: &Path, languages: &[Language]) -> Vec<Calls> {
    let mut files = BTreeSet::new();
    let jvm = languages.contains(&Language::Jvm);
    walk(dir, jvm, false, &mut files);
    let builds = Builds::of(dir, &files);
    let mut found: Vec<Calls> = files
        .iter()
        .filter(|file| {
            Language::of(&file.to_string_lossy()).is_some_and(|l| languages.contains(&l))
        })
        .filter(|file| {
            !jvm || inside(dir, file).is_some_and(|path| under_a_source_set(&path).is_some())
        })
        .filter_map(|file| {
            let mut calls = read(dir, file, &builds)?;
            if calls.kept_out.is_none() && calls.language == Language::Jvm {
                let text = std::fs::read_to_string(file).ok()?;
                calls.kept_out = builds.no_platform(&text);
            }
            Some(calls)
        })
        .collect();
    helpers(&files, dir, &mut found);
    found
}

/// The directories builds write to, and where others' code is fetched to.
const BUILT: &[&str] = &[
    "build",
    "target",
    "bin",
    "obj",
    "out",
    "node_modules",
    "DerivedData",
    "Pods",
    "Carthage",
];

/// What a directory with a build of its own has in it.
const BUILDS: &[&str] = &[
    "settings.gradle",
    "settings.gradle.kts",
    "gradlew",
    "mvnw",
    "Package.swift",
    "Cargo.toml",
];

/// The files under `dir`. In a JVM project, `build` is a package like any other once in `src`.
fn walk(dir: &Path, jvm: bool, in_src: bool, files: &mut BTreeSet<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_file() {
            files.insert(path);
        } else if kind.is_dir()
            && !name.starts_with('.')
            && (in_src || !BUILT.contains(&name.as_str()))
            && !BUILDS.iter().any(|build| path.join(build).exists())
        {
            walk(&path, jvm, in_src || jvm && name == "src", files);
        }
    }
}

/// `file`'s path from `root`, with `/`.
fn inside(root: &Path, file: &Path) -> Option<String> {
    let path = file.strip_prefix(root).ok()?;
    Some(path.to_string_lossy().replace('\\', "/"))
}

/// `file` under `root`, when it's a source that makes a property.
fn read(root: &Path, file: &Path, builds: &Builds) -> Option<Calls> {
    let path = inside(root, file).unwrap_or_else(|| file.display().to_string());
    let language = Language::of(&path)?;
    let text = std::fs::read_to_string(file).ok()?;
    let code = code(&text, language);
    makes_one(&code, language).then(|| Calls {
        ends: ends_one(&code, language),
        kept_out: causes::of(&text, &code, language, &|tag| builds.leave_out(tag)),
        path,
        language,
    })
}

/// Whether `code` calls what makes a property: its own declaration, an import and a longer word
/// don't.
fn makes_one(code: &str, language: Language) -> bool {
    words(code, language.makes()).any(|(before, after)| {
        let declared = before
            .split_whitespace()
            .next_back()
            .is_some_and(|word| matches!(word, "fn" | "func" | "fun" | "let" | "inline"));
        let after = after.trim_start();
        // Rust's types follow `::`
        let after = after
            .strip_prefix("::")
            .filter(|types| types.starts_with('<'))
            .unwrap_or(after);
        let next = after.chars().next();
        let called = match language {
            // F#'s takes its argument after a space, often a name
            Language::Fsharp => next.is_some_and(|c| c == '(' || c == '<' || c.is_alphabetic()),
            _ => matches!(next, Some('(' | '<')),
        };
        called && !declared
    })
}

/// Whether anything in `code` ends a chain: `.check`, `.check_equals`, `.follows`.
fn ends_one(code: &str, language: Language) -> bool {
    ["check", "follows"].iter().any(|name| {
        let word = language.word(name);
        code.match_indices(&word).any(|(at, _)| {
            let before = code[..at].trim_end();
            before.ends_with('.') || language == Language::Fsharp && !code[..at].ends_with(joins)
        })
    })
}

/// Each place `word` is in `code` as a word of its own, with what's before it and after.
pub(super) fn words<'a>(code: &'a str, word: &'a str) -> impl Iterator<Item = (&'a str, &'a str)> {
    code.match_indices(word).filter_map(move |(at, _)| {
        let (before, after) = (&code[..at], &code[at + word.len()..]);
        (!before.ends_with(joins) && !after.starts_with(joins)).then_some((before, after))
    })
}

pub(super) fn joins(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// `text` without its comments, strings and characters, each a space.
pub(super) fn code(text: &str, language: Language) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let skipped = not_code(rest, language);
        if skipped > 0 {
            out.push(' ');
            rest = &rest[skipped..];
        } else {
            out.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    out
}

/// How much of the start of `text` is a comment, a string or a character: 0 when it's code.
fn not_code(text: &str, language: Language) -> usize {
    if text.starts_with("//") {
        return text.find('\n').unwrap_or(text.len());
    }
    if text.starts_with("/*") {
        return comment(
            text,
            "/*",
            "*/",
            matches!(language, Language::Rust | Language::Swift),
        );
    }
    // F#'s `(*)` is multiplication
    if language == Language::Fsharp && text.starts_with("(*") && !text.starts_with("(*)") {
        return comment(text, "(*", "*)", true);
    }
    if text.starts_with("\"\"\"") {
        return closed(text, 3, "\"\"\"");
    }
    if let Some(length) = raw(text, language) {
        return length;
    }
    if text.starts_with('"') {
        return string(text);
    }
    if text.starts_with('\'') {
        return character(text);
    }
    0
}

/// A comment's length, one within it nested where the language nests them; the rest when nothing
/// closes it.
fn comment(text: &str, open: &str, close: &str, nests: bool) -> usize {
    let mut depth = 1_usize;
    let mut at = open.len();
    while let Some(next) = text[at..].chars().next() {
        if text[at..].starts_with(close) {
            at += close.len();
            depth -= 1;
            if depth == 0 {
                return at;
            }
        } else if nests && text[at..].starts_with(open) {
            at += open.len();
            depth += 1;
        } else {
            at += next.len_utf8();
        }
    }
    at
}

/// The length to `close`, looked for from `from` on; the rest when it isn't there.
fn closed(text: &str, from: usize, close: &str) -> usize {
    text[from..]
        .find(close)
        .map_or(text.len(), |at| from + at + close.len())
}

/// The length of a string a backslash escapes nothing in: Rust's `r#"…"#`, Swift's `#"…"#`, and
/// C#'s and F#'s `@"…"`, where two quotes are one.
fn raw(text: &str, language: Language) -> Option<usize> {
    match language {
        Language::Rust | Language::Swift => {
            let word = if language == Language::Rust {
                text.strip_prefix("br").or_else(|| text.strip_prefix('r'))?
            } else {
                text
            };
            let inside = word.trim_start_matches('#');
            let hashes = word.len() - inside.len();
            if !inside.starts_with('"') || language == Language::Swift && hashes == 0 {
                return None;
            }
            let from = text.len() - inside.len() + 1;
            Some(closed(text, from, &format!("\"{}", "#".repeat(hashes))))
        }
        Language::Csharp | Language::Fsharp => {
            let from = ["@\"", "$@\"", "@$\""]
                .iter()
                .find(|open| text.starts_with(**open))?
                .len();
            let mut at = from;
            while let Some(quote) = text[at..].find('"') {
                at += quote + 1;
                if !text[at..].starts_with('"') {
                    return Some(at);
                }
                at += 1;
            }
            Some(text.len())
        }
        Language::Jvm => None,
    }
}

/// The length of `"…"`, a character after a backslash in it.
fn string(text: &str) -> usize {
    let mut escaped = true; // the opening quote
    for (at, c) in text.char_indices() {
        if escaped {
            escaped = false;
        } else if c == '\\' {
            escaped = true;
        } else if c == '"' {
            return at + 1;
        }
    }
    text.len()
}

/// The length of `'x'` or `'\n'`; 0 for a lifetime or a type's parameter.
fn character(text: &str) -> usize {
    let mut inside = text.chars().skip(1);
    match (inside.next(), inside.next()) {
        // the escaped character, which may be a quote, then to the closing one
        (Some('\\'), Some(escaped)) => closed(text, 2 + escaped.len_utf8(), "'"),
        (Some(one), Some('\'')) => one.len_utf8() + 2,
        _ => 0,
    }
}

#[cfg(test)]
mod tests;
