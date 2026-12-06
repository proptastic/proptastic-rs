//! A chain rustfmt kept on one line, `for_all(…).check(|x| {`, broken as rustfmt breaks a chain
//! (decision 126): `for_all(…)` where it was, then each call after it on a line of its own, four
//! spaces in from the statement. The lines the last call goes on to, a closure's body and its
//! `});`, move four spaces in with it, but for a line that starts inside a string or a comment,
//! whose text isn't the code's layout.

use super::{CALL, comment, pieces};
use crate::{closing, indent_of};

/// `source` with the chain whose `for_all(` is on line `at` (from 1) broken, when that line holds
/// the whole of `for_all(…)` and calls after it, and the next line doesn't go on with the chain.
/// `None` when there's nothing to break, or the calls don't end the line's expression: a call
/// before the last that doesn't close on the line, or a bracket closed that the line didn't open.
pub(crate) fn broken(source: &str, at: usize) -> Option<String> {
    let start = line_start(source, at)?;
    let line = source[start..].lines().next()?;
    let call = line.find(&format!("{CALL}("))?;
    let opened = call + CALL.len();
    let closed = opened + closing(&line[opened..])?;
    let next = source[start + line.len()..].lines().nth(1);
    if next.is_some_and(|next| next.trim_start().starts_with('.')) {
        return None;
    }
    let rest = &line[closed + 1..];
    let (calls, depth) = calls(rest)?;
    let indent = format!("{}    ", indent_of(line));
    let mut text = source[..start].to_string();
    text.push_str(line[..=closed].trim_end());
    for call in calls {
        text.push('\n');
        text.push_str(&indent);
        text.push_str(call.trim());
    }
    let after = start + line.len();
    let on = lines_on(source, after, depth);
    if source[on.closed..on.end].trim_start().starts_with('.') {
        return None;
    }
    text.push_str(&moved_in(source, after, &on));
    Some(text)
}

/// Where line `at` (from 1) of `source` starts.
fn line_start(source: &str, at: usize) -> Option<usize> {
    let before = at.checked_sub(1)?;
    let mut start = 0;
    for _ in 0..before {
        start += source[start..].find('\n')? + 1;
    }
    Some(start)
}

/// The calls `rest` chains, `.tries(5)` and `.check(|x| {`, and how many brackets the last leaves
/// open; `None` when it doesn't start with one, or a call before the last doesn't close in it, or
/// it closes a bracket it didn't open.
fn calls(rest: &str) -> Option<(Vec<&str>, usize)> {
    let mut starts = Vec::new();
    let mut depth = 0usize;
    let mut last = "";
    for (at, piece) in pieces(rest, 0) {
        match piece {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" => depth = depth.checked_sub(1)?,
            "." if depth == 0 && last != "." && !rest[at + 1..].starts_with('.') => {
                starts.push(at);
            }
            _ => {}
        }
        if !piece.trim().is_empty() && !comment(piece) {
            last = piece;
        }
    }
    if starts.first() != Some(&(rest.len() - rest.trim_start().len())) {
        return None;
    }
    let ends = starts.iter().skip(1).copied().chain([rest.len()]);
    let calls = starts.iter().zip(ends).map(|(s, e)| &rest[*s..e]).collect();
    Some((calls, depth))
}

/// The lines the last call's arguments go on to, after the line broken.
struct LinesOn {
    /// Where they end: at the line break after the last bracket closes.
    end: usize,
    /// Just after the brackets open at `after` close, or `after` when none were.
    closed: usize,
    /// Where each line starts that starts inside a string or a comment.
    inside: Vec<usize>,
}

/// `source` from `after`, the end of the line broken, with each line in `on` moved four spaces
/// in. A line that starts in a string or a comment, or is blank, stays as it is.
fn moved_in(source: &str, after: usize, on: &LinesOn) -> String {
    let mut moved = String::new();
    let mut from = after;
    for (at, _) in source[after..on.end].match_indices('\n') {
        let start = after + at + 1;
        moved.push_str(&source[from..start]);
        let blank = source[start..]
            .lines()
            .next()
            .is_none_or(|line| line.trim().is_empty());
        if !blank && !on.inside.contains(&start) {
            moved.push_str("    ");
        }
        from = start;
    }
    moved.push_str(&source[from..]);
    moved
}

/// The lines from `after` on until `depth` brackets have closed.
fn lines_on(source: &str, after: usize, depth: usize) -> LinesOn {
    let mut on = LinesOn {
        end: source.len(),
        closed: after,
        inside: Vec::new(),
    };
    let mut depth = depth;
    for (at, piece) in pieces(source, after) {
        match piece {
            "\n" if depth == 0 => {
                on.end = at;
                break;
            }
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" if depth > 0 => {
                depth -= 1;
                if depth == 0 && on.closed == after {
                    on.closed = at + 1;
                }
            }
            _ if piece.len() > 1 => {
                let breaks = piece.match_indices('\n');
                on.inside.extend(breaks.map(|(within, _)| at + within + 1));
            }
            _ => {}
        }
    }
    on.closed = on.closed.min(on.end);
    on
}

#[cfg(test)]
mod tests;
