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
use std::str::CharIndices;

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
    lines.get(number.checked_sub(1)?)?;
    let (number, column) = chained_from(lines, number, column);
    let said =
        grouped(lines, number, column).unwrap_or_else(|| closed(&joined(lines, number, column)));
    if said.is_empty() {
        return None;
    }
    Some(if depth(&said) > 0 {
        format!("{said} …")
    } else {
        said
    })
}

/// The code from `column` of line `number`, with the lines it goes on to, on one line.
fn joined(lines: &[&str], number: usize, column: usize) -> String {
    let mut lines = lines.iter().skip(number - 1).take(MOST);
    let first = lines.next().copied().unwrap_or_default();
    let from: String = first.chars().skip(column.saturating_sub(1)).collect();
    let mut text = code(&from).trim().to_string();
    for line in lines {
        if !continues(&text, line) {
            break;
        }
        join(&mut text, code(line).trim());
    }
    text
}

/// The statement from the bracket just before `column`, where the code goes on past that
/// bracket's close: rustc places a panic in `(items + per_page - 1) / per_page` at `items`, after
/// the bracket. None where the bracket is a call's, or closes at the statement's end.
fn grouped(lines: &[&str], number: usize, column: usize) -> Option<String> {
    let line = lines.get(number - 1).copied().unwrap_or_default();
    let before: Vec<char> = line.chars().take(column.saturating_sub(1)).collect();
    let (&last, ahead) = before.split_last()?;
    let calls = |c: &char| c.is_alphanumeric() || "_!>)]".contains(*c);
    if last != '(' || ahead.last().is_some_and(calls) {
        return None;
    }
    if let Some(wider) = grouped(lines, number, column - 1) {
        return Some(wider);
    }
    let said = closed(&joined(lines, number, column - 1));
    (closed(&said[1..]).len() + 2 < said.len()).then_some(said)
}

/// Where the call at `column` of line `number` starts once the calls it's chained on are put
/// before it: a panic in a method names the method, so `.expect("overflow")` on the last of a
/// chain's lines starts at its receiver, `total.checked_add(fee)`, on the line it begins.
/// Read back over names, paths, `?` and bracketed arguments, across lines that start with a `.`,
/// as far as [`MOST`] lines; where nothing chains it on, the place is as given.
fn chained_from(lines: &[&str], number: usize, column: usize) -> (usize, usize) {
    let top = number.saturating_sub(MOST).max(1);
    // The lines from `top` to the panic's, as characters, each with its line and column.
    let mut text: Vec<(char, usize, usize)> = Vec::new();
    for (place, line) in lines.iter().enumerate().take(number).skip(top - 1) {
        let line_number = place + 1;
        let mut chars: Vec<char> = code(line).chars().collect();
        if line_number == number {
            chars.truncate(column.saturating_sub(1));
        }
        text.extend(
            chars
                .into_iter()
                .enumerate()
                .map(|(at, c)| (c, line_number, at + 1)),
        );
        text.push(('\n', line_number, 0));
    }
    text.pop();
    let mut start = text.len();
    loop {
        let before = skip_space(&text, start);
        if before == 0 || text[before - 1].0 != '.' {
            break;
        }
        let receiver = receiver_start(&text, skip_space(&text, before - 1));
        if receiver == skip_space(&text, before - 1) {
            break;
        }
        start = receiver;
    }
    match text.get(start) {
        Some(&(_, line, column)) => (line, column),
        None => (number, column),
    }
}

/// The place before the white space that ends at `end`.
fn skip_space(text: &[(char, usize, usize)], end: usize) -> usize {
    let mut at = end;
    while at > 0 && text[at - 1].0.is_whitespace() {
        at -= 1;
    }
    at
}

/// Where the receiver that ends at `end` starts: its names, paths, `?`, `!` and bracketed
/// groups, read back to what can't be part of it.
fn receiver_start(text: &[(char, usize, usize)], end: usize) -> usize {
    let mut at = end;
    while at > 0 {
        let c = text[at - 1].0;
        if c.is_alphanumeric() || "_:?!".contains(c) {
            at -= 1;
        } else if let Some(open) = opening(c) {
            let Some(opened) = matching(text, at - 1, open, c) else {
                return at;
            };
            at = opened;
        } else {
            return at;
        }
    }
    // read back to the start of the lines read
    0
}

/// The bracket a closing one closes, a turbofish's `>` among them.
fn opening(close: char) -> Option<char> {
    match close {
        ')' => Some('('),
        ']' => Some('['),
        '}' => Some('{'),
        // a turbofish's, `parse::<u8>()`
        '>' => Some('<'),
        _ => None,
    }
}

/// Where the bracket that `close`, at `at`, closes is; none if it isn't there.
fn matching(text: &[(char, usize, usize)], at: usize, open: char, close: char) -> Option<usize> {
    let mut depth = 0_usize;
    for (place, &(c, _, _)) in text[..=at].iter().enumerate().rev() {
        if c == close {
            depth += 1;
        } else if c == open {
            depth -= 1;
            if depth == 0 {
                return Some(place);
            }
        }
    }
    None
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

/// `text` up to the first bracket it closes that it didn't open, a closure's or a call's from
/// before the statement, and without its closing `;`.
fn closed(text: &str) -> String {
    let end = Scan::new(text)
        .find(|&at| text[at..].starts_with([')', ']', '}']) && depth(&text[..at]) == 0)
        .unwrap_or(text.len());
    text[..end].trim().trim_end_matches([';', ' ']).to_string()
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
    chars: CharIndices<'a>,
}

impl<'a> Scan<'a> {
    fn new(text: &'a str) -> Self {
        Self {
            text,
            chars: text.char_indices(),
        }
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

    /// Steps past the rest of the string or character literal that `quote` opened.
    fn skip_quoted(&mut self, quote: char) {
        while let Some((_, c)) = self.chars.next() {
            if c == '\\' {
                self.chars.next();
            } else if c == quote {
                return;
            }
        }
    }
}

impl Iterator for Scan<'_> {
    type Item = usize;

    fn next(&mut self) -> Option<usize> {
        loop {
            let (at, c) = self.chars.next()?;
            if !self.quote(at) {
                return Some(at);
            }
            self.skip_quoted(c);
        }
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
