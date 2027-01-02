//! Why a test file's properties didn't run, as its own text and the build's say it. A run that
//! passes with no property in it leaves nothing on record, so running again says no more: what
//! helps is the line that keeps the file's properties out.
//!
//! Each cause is a fact of the text, said only where it's true of every call in the file. Where
//! none is, nothing is guessed.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use super::calls::{Language, joins, words};

/// What keeps a file's properties out of a run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Cause {
    /// No `mod` names a Rust file, so cargo never compiles it: the module's line, and the file to
    /// put it in where that's known.
    Unreached { line: String, into: Option<String> },
    /// It's compiled only with a cargo feature that's off by default.
    Feature(String),
    /// Its tests are marked to be passed over, by this mark: `#[ignore]`, `@Disabled`.
    Ignored(&'static str),
    /// It has a tag the build leaves out.
    Tagged(String),
    /// The function that makes its property isn't one the test framework runs: its name, and what
    /// would make it one, `put @Test on sorts`.
    Unmarked { function: String, fix: String },
    /// Gradle looks for JUnit 4's tests, as this build file says no other.
    NoPlatform(String),
}

/// What a JVM project's build files say of which tests run.
#[derive(Debug, Default)]
pub(super) struct Builds {
    /// Each one's name and text.
    files: Vec<(String, String)>,
    /// Whether these are all there are: no build above or beside this one has a say.
    all: bool,
}

impl Builds {
    /// The build files among `files`, those of the project at `dir`.
    pub(super) fn of(dir: &Path, files: &BTreeSet<PathBuf>) -> Self {
        let named = files.iter().map(|file| {
            let name = file.file_name().unwrap_or_default().to_string_lossy();
            (file, name.into_owned())
        });
        let files: Vec<(String, String)> = named
            .filter(|(_, name)| name == "pom.xml" || name.contains(".gradle"))
            .map(|(file, name)| {
                let text = std::fs::read(file).unwrap_or_default();
                (name, String::from_utf8_lossy(&text).into_owned())
            })
            .collect();
        let settings = |dir: &Path| {
            ["settings.gradle", "settings.gradle.kts"]
                .iter()
                .any(|name| dir.join(name).is_file())
        };
        let apart = files.iter().any(|(_, text)| text.contains("includeBuild"));
        let inside = dir.ancestors().skip(1).any(settings);
        Self {
            all: !apart && !inside && !dir.join("buildSrc").exists(),
            files,
        }
    }

    /// Whether the build leaves out the tests with `tag`: Gradle's `excludeTags`, or Surefire's
    /// `excludedGroups`.
    pub(super) fn leave_out(&self, tag: &str) -> bool {
        self.files.iter().any(|(_, text)| {
            let gradle = text.split("excludeTags").skip(1).any(|after| {
                let list = after.split([')', '\n']).next().unwrap_or_default();
                list.split(['"', '\'']).any(|word| word == tag)
            });
            let maven = text.split("<excludedGroups>").skip(1).any(|after| {
                let list = after.split('<').next().unwrap_or_default();
                list.split([',', '|']).any(|word| word.trim() == tag)
            });
            gradle || maven
        })
    }

    /// Whether Gradle finds none of the tests in `text`: they're JUnit 5's, and no build file
    /// chooses a test framework, so it looks for JUnit 4's.
    pub(super) fn no_platform(&self, text: &str) -> Option<Cause> {
        let chosen = ["useJUnit", "useTestNG", "useSpock", "useKotlinTest"];
        let chooses = |text: &str| chosen.iter().any(|name| text.contains(name));
        let (build, _) = self
            .files
            .iter()
            .find(|(name, _)| name.starts_with("build.gradle"))?;
        let unsaid = self.all && !self.files.iter().any(|(_, text)| chooses(text));
        (unsaid && text.contains("org.junit.jupiter")).then(|| Cause::NoPlatform(build.to_string()))
    }
}

/// What keeps the properties of a file out, `text` its source and `code` that without comments and
/// strings; `tagged` says whether the build leaves a tag out.
pub(super) fn of(
    text: &str,
    code: &str,
    language: Language,
    tagged: &dyn Fn(&str) -> bool,
) -> Option<Cause> {
    let calls: Vec<Call> = words(code, language.makes())
        .filter(|(_, after)| after.trim_start().starts_with(['(', '<', ':']))
        .map(|(before, _)| Call::at(before, language))
        .collect();
    if calls.is_empty() {
        return None;
    }
    if let Some(mark) = ignores(language)
        .iter()
        .find(|mark| calls.iter().all(|call| call.has(mark.written)))
    {
        return Some(Cause::Ignored(mark.said));
    }
    if calls.iter().all(|call| call.has("@Tag")) {
        let tag = tags(text).find(|tag| tagged(tag));
        if let Some(tag) = tag {
            return Some(Cause::Tagged(tag.to_string()));
        }
    }
    let unmarked: Option<Vec<&str>> = calls
        .iter()
        .map(|call| call.unmarked(code, language))
        .collect();
    let (functions, fix) = unmarked.zip(marked_by(text, language))?;
    functions.first().map(|function| Cause::Unmarked {
        fix: format!("{fix} {function}"),
        function: (*function).to_string(),
    })
}

/// The feature a Rust file is compiled only with, by the `#![cfg(feature = "…")]` at its top.
pub(super) fn feature(text: &str) -> Option<&str> {
    let gate = text.lines().find_map(|line| {
        let gate = line.trim().strip_prefix("#![cfg(feature")?.trim_start();
        gate.strip_prefix('=')?.trim_start().strip_prefix('"')
    })?;
    let (feature, after) = gate.split_once('"')?;
    after.trim_start().starts_with(")]").then_some(feature)
}

/// A mark that passes a test over.
struct Mark {
    written: &'static str,
    said: &'static str,
}

fn ignores(language: Language) -> &'static [Mark] {
    const fn mark(written: &'static str, said: &'static str) -> Mark {
        Mark { written, said }
    }
    match language {
        Language::Rust => const { &[mark("#[ignore", "#[ignore]")] },
        Language::Jvm => const { &[mark("@Disabled", "@Disabled"), mark("@Ignore", "@Ignore")] },
        Language::Swift => const { &[mark(".disabled", ".disabled(…)")] },
        Language::Csharp => const { &[mark("Skip", "Skip"), mark("[Ignore", "[Ignore]")] },
        Language::Fsharp => &[],
    }
}

/// What makes a function a test in the framework `text` uses, as an edit its name ends: `put @Test
/// on`; none for one that isn't known here.
fn marked_by(text: &str, language: Language) -> Option<&'static str> {
    let known: &[(&str, &str)] = match language {
        Language::Rust => &[("", "put #[test] on")],
        Language::Jvm => &[("org.junit.jupiter.api", "put @Test on")],
        Language::Swift => &[
            ("import Testing", "put @Test on"),
            ("import XCTest", "start with test the name of"),
        ],
        Language::Csharp => &[
            ("using Xunit", "put [Fact] on"),
            ("using NUnit", "put [Test] on"),
            ("using Microsoft.VisualStudio", "put [TestMethod] on"),
        ],
        Language::Fsharp => &[],
    };
    let mut known = known.iter();
    known.find_map(|(name, fix)| text.contains(name).then_some(*fix))
}

/// The tags in `text`: `slow`, of `@Tag("slow")`.
fn tags(text: &str) -> impl Iterator<Item = &str> {
    text.match_indices("@Tag(").filter_map(|(at, open)| {
        let tag = text[at + open.len()..].trim_start().strip_prefix('"');
        tag.and_then(|tag| tag.split('"').next())
    })
}

/// A call that makes a property, by the function it's in.
struct Call {
    /// The function's name, where it's in one that's known.
    name: Option<String>,
    /// What's before the function's name: its marks and its words.
    marks: String,
    /// What's before each class it's in.
    classes: Vec<String>,
}

impl Call {
    /// The call after `before`, all of the file's code that precedes it.
    fn at(before: &str, language: Language) -> Self {
        let headers = headers(before);
        let mut call = Call {
            name: None,
            marks: String::new(),
            classes: Vec::new(),
        };
        let mut in_class = false;
        for header in headers {
            let first = call.name.is_none();
            let named = first.then(|| function(header, language, in_class));
            if let Some((marks, name)) = named.flatten() {
                call.name = Some(name.to_string());
                call.marks = marks.to_string();
            }
            in_class = ["class", "interface", "record", "enum", "object", "struct"]
                .iter()
                .any(|word| words(header, word).next().is_some());
            if in_class {
                call.classes.push(header.to_string());
            }
        }
        call
    }

    fn has(&self, mark: &str) -> bool {
        let marked = |text: &str| {
            text.match_indices(mark)
                .any(|(at, _)| !text[at + mark.len()..].starts_with(joins))
        };
        marked(&self.marks) || self.classes.iter().any(|class| marked(class))
    }

    /// Its function, when it's one no framework runs: it has no mark that could make it a test, and
    /// nothing else in `code` calls it.
    fn unmarked(&self, code: &str, language: Language) -> Option<&str> {
        let name = self.name.as_deref()?;
        let by_name = matches!(language, Language::Swift | Language::Jvm);
        let unmarked = words(code, name).count() == 1
            && !(by_name && name.starts_with("test"))
            && marks(&self.marks, language).all(|mark| INERT.contains(&mark))
            && self
                .classes
                .iter()
                .all(|class| !class.contains("@Test") && !class.contains("[Test"));
        unmarked.then_some(name)
    }
}

/// The marks that make nothing a test.
const INERT: &[&str] = &[
    // Rust
    "allow",
    "expect",
    "cfg",
    "inline",
    "doc",
    "must_use",
    // JUnit
    "Tag",
    "DisplayName",
    "Timeout",
    "SuppressWarnings",
    // xUnit and NUnit
    "Trait",
    "Category",
    "Description",
    // Swift
    "MainActor",
];

/// The names of the marks in `text`: `test` of `#[tokio::test]`, `Test` of `@Test`. Of several in
/// one pair of brackets, as C# has them, what's between the first's name and the last's end.
fn marks(text: &str, language: Language) -> impl Iterator<Item = &str> {
    let open = match language {
        Language::Rust => "#[",
        Language::Csharp => "[",
        _ => "@",
    };
    text.match_indices(open).map(move |(at, _)| {
        let path = text[at + open.len()..].trim_start();
        let end = path
            .find(|c: char| !joins(c) && c != ':' && c != '.')
            .unwrap_or(path.len());
        let list = path.split(']').next().unwrap_or_default();
        if language == Language::Csharp && several(list) {
            return list;
        }
        path[..end].rsplit([':', '.']).next().unwrap_or_default()
    })
}

/// Whether `list` has a comma outside its round brackets.
fn several(list: &str) -> bool {
    let mut depth = 0_usize;
    list.chars().any(|c| {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ => {}
        }
        c == ',' && depth == 0
    })
}

/// A function's marks and words, then its name, when `header` is one's: by its word, `fn`, or in
/// Java and C# by its place, straight in a class.
fn function(header: &str, language: Language, in_class: bool) -> Option<(&str, &str)> {
    let word = match language {
        Language::Rust => "fn",
        Language::Swift => "func",
        Language::Jvm => "fun",
        Language::Csharp | Language::Fsharp => "",
    };
    if !word.is_empty() {
        if let Some((marks, after)) = words(header, word).next() {
            let name = after.split(['(', '<']).next().unwrap_or_default();
            return Some((marks, name.trim().trim_matches('`')));
        }
        if language != Language::Jvm {
            return None;
        }
    }
    if !in_class {
        return None;
    }
    // The first `name(` that isn't a mark's.
    let mut depth = 0_usize;
    let mut assigned = false;
    for (at, c) in header.char_indices() {
        match c {
            '(' if depth == 0 => {
                let before = header[..at].trim_end();
                let words = before.trim_end_matches(joins);
                let name = &before[words.len()..];
                let mark = words.trim_end().ends_with(['@', '.', '[', ',']);
                if !mark && !name.is_empty() {
                    return (!assigned).then_some((words, name));
                }
                depth += 1;
            }
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            '=' if depth == 0 => assigned = true,
            _ => {}
        }
    }
    None
}

/// What's before each brace `code` ends inside of, from its last statement or block on, the
/// outermost first; then what's after the last, a function with no braces of its own.
fn headers(code: &str) -> Vec<&str> {
    // Where the statement being read starts, and how many round brackets it's in.
    let mut open: Vec<(usize, usize)> = vec![(0, 0)];
    let mut headers = Vec::new();
    for (at, c) in code.char_indices() {
        let Some((start, round)) = open.last_mut() else {
            break;
        };
        match c {
            '(' => *round += 1,
            ')' => *round = round.saturating_sub(1),
            ';' if *round == 0 => *start = at,
            '{' => {
                let (before, _) = code.split_at(at);
                headers.push(&before[*start..]);
                open.push((at, 0));
            }
            '}' => {
                open.pop();
                headers.pop();
                if let Some((start, 0)) = open.last_mut() {
                    *start = at;
                }
            }
            _ => {}
        }
    }
    headers.push(&code[open.last().map_or(0, |last| last.0)..]);
    headers
}

#[cfg(test)]
mod tests;
