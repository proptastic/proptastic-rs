//! The line of the test's source a check panicked on, shown above the panic's own message
//! (decision 191): `assert_eq!` says `left` and `right`, not what they were, so the line says
//! what was asserted.
//!
//! ```text
//! ↳ assert_eq!(sort(&xs).len(), xs.len())   sort.rs:19
//! assertion `left == right` failed
//!   left: 1
//!  right: 2
//! ```
//!
//! The panic's place names the file as cargo passed it to rustc: relative to the workspace for its
//! own crates, whole for another's or the standard library's. So a relative one is looked for in
//! the directory the test runs in and each above it, and a whole one is someone else's code, never
//! shown. The statement starts at the panic's column; its lines are joined until its brackets
//! close, its comments and its closing `;` go, and one longer than [`MOST`] lines ends in `…`.
//! Where the file can't be found or read there's no line, and the failure is as before.

use std::path::Path;

use proptastic_files::escaping;

use crate::attempt::Place;

/// What a source line starts with, as Swift Testing marks what it adds under an issue.
pub(crate) const MARK: &str = "↳ ";

/// Between the statement and its place.
const GAP: &str = "   ";

/// The most lines a statement is read across.
pub(crate) const MOST: usize = 8;

/// The line the panic at `at` was raised on, cut to `width`, when its file can be read.
pub(crate) fn of(at: &Place, width: usize) -> Option<String> {
    let path = Path::new(&at.file);
    if path.is_absolute() {
        return None;
    }
    let source = read(path)?;
    let lines: Vec<&str> = source.lines().collect();
    let line = usize::try_from(at.line).ok()?;
    let column = usize::try_from(at.column).ok()?;
    let said = statement(&lines, line, column)?;
    let name = path.file_name()?.to_string_lossy();
    Some(laid_out(&visible(&said), &format!("{name}:{line}"), width))
}

/// The file at `path`, relative to the directory the test runs in or one above it.
fn read(path: &Path) -> Option<String> {
    let here = std::env::current_dir().ok()?;
    here.ancestors()
        .map(|dir| dir.join(path))
        .find(|file| file.is_file())
        .and_then(|file| std::fs::read_to_string(file).ok())
}

/// The statement starting at `column` of line `number` of `lines`, both counted from 1, on one
/// line; none on a blank.
pub(crate) fn statement(lines: &[&str], number: usize, column: usize) -> Option<String> {
    let first = lines.get(number.checked_sub(1)?)?;
    let from: String = first.chars().skip(column.saturating_sub(1)).collect();
    let mut text = code(&from).trim().to_string();
    let mut next = number;
    while next < lines.len() && next - number + 1 < MOST && continues(&text, lines[next]) {
        join(&mut text, code(lines[next]).trim());
        next += 1;
    }
    let said = closed(&text);
    if said.is_empty() {
        return None;
    }
    Some(if depth(&said) > 0 {
        format!("{said} …")
    } else {
        said
    })
}

/// Whether the statement in `text` goes on at `line`.
fn continues(text: &str, line: &str) -> bool {
    let line = line.trim_start();
    depth(text) > 0 || line.starts_with('.') || line.starts_with("?.")
}

/// `piece` after `text`, with a space between but where a bracket or a call meets.
fn join(text: &mut String, piece: &str) {
    let Some(start) = piece.chars().next() else {
        return;
    };
    let tight = text.is_empty() || text.ends_with(['(', '[']) || ").]".contains(start);
    if !tight {
        text.push(' ');
    }
    text.push_str(piece);
}

/// `text` without the brackets it closes that it didn't open, a closure's or a call's from
/// before the statement, and without its closing `;`.
fn closed(text: &str) -> String {
    let mut said = text.trim();
    while said.ends_with(';') || (depth(said) < 0 && said.ends_with([')', ']', '}'])) {
        said = said[..said.len() - 1].trim_end();
    }
    said.to_string()
}

/// `line` without a `//` comment at its end.
pub(crate) fn code(line: &str) -> &str {
    for at in Scan::new(line) {
        if line[at..].starts_with("//") {
            return &line[..at];
        }
    }
    line
}

/// The brackets `text` opens less those it closes, outside strings and characters.
pub(crate) fn depth(text: &str) -> i64 {
    let mut depth = 0;
    for at in Scan::new(text) {
        match text[at..].chars().next() {
            Some('(' | '[' | '{') => depth += 1,
            Some(')' | ']' | '}') => depth -= 1,
            _ => {}
        }
    }
    depth
}

/// A walk along a line, each character outside a string or a character literal in turn: those
/// are stepped over whole. A lifetime, `'a`, isn't a character literal.
struct Scan<'a> {
    text: &'a str,
    at: usize,
}

impl<'a> Scan<'a> {
    fn new(text: &'a str) -> Self {
        Self { text, at: 0 }
    }

    /// Whether a string or a character literal starts at byte `at`.
    fn quote(&self, at: usize) -> bool {
        let mut rest = self.text[at..].chars();
        match rest.next() {
            Some('"') => true,
            Some('\'') => matches!(
                (rest.next(), rest.next()),
                (Some('\\'), _) | (Some(_), Some('\''))
            ),
            _ => false,
        }
    }

    /// Steps past the string or character literal at byte `at`.
    fn skip_quoted(&mut self, at: usize) {
        let mut chars = self.text[at..].char_indices();
        let quote = chars.next().map_or('"', |(_, c)| c);
        while let Some((offset, c)) = chars.next() {
            if c == '\\' {
                chars.next();
            } else if c == quote {
                self.at = at + offset + c.len_utf8();
                return;
            }
        }
        self.at = self.text.len();
    }
}

impl Iterator for Scan<'_> {
    type Item = usize;

    fn next(&mut self) -> Option<usize> {
        while self.at < self.text.len() && self.quote(self.at) {
            self.skip_quoted(self.at);
        }
        let at = self.at;
        let c = self.text[at..].chars().next()?;
        self.at += c.len_utf8();
        Some(at)
    }
}

/// `text` with the characters a reader can't see escaped, as a value's are (decision 101).
fn visible(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '\t' => "\\t".to_string(),
            _ if escaping::escaped(c) => format!("\\u{{{:x}}}", u32::from(c)),
            _ => c.to_string(),
        })
        .collect()
}

/// `↳ statement   place`, the statement cut with `…` where the whole would pass `width`, so the
/// place always shows.
pub(crate) fn laid_out(statement: &str, place: &str, width: usize) -> String {
    let fixed = MARK.chars().count() + GAP.len() + place.chars().count();
    let room = width.saturating_sub(fixed).max(1);
    let said = if statement.chars().count() <= room {
        statement.to_string()
    } else {
        let kept: String = statement.chars().take(room - 1).collect();
        format!("{kept}…")
    };
    format!("{MARK}{said}{GAP}{place}")
}

/// `failure` after the source line it leads with, which a test of a check that panics in `file`
/// holds is there and names that file.
#[cfg(test)]
pub(crate) fn after_line<'a>(failure: &'a str, file: &str) -> &'a str {
    let (line, rest) = failure.split_once('\n').unwrap_or((failure, ""));
    assert!(
        line.starts_with(MARK) && line.contains(&format!("{GAP}{file}:")),
        "no source line naming {file}: {failure}"
    );
    rest
}

#[cfg(test)]
mod tests;
