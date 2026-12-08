//! Finding a Rust pin again, wherever `cargo fmt` has moved it (decision 126): by its
//! `.via("proptastic: <id>")`, then back over the `.example(…)` or `.laws_example(…)` before it,
//! read as tokens, so a pin on one line or several, or joined to the chain's other calls, is the
//! same pin. A pin whose `.via(…)` follows neither, or with a comment in it but those that name a
//! draw, `/* a */`, as a pin of several draws has, has changed, and isn't taken out.

use super::{comment, pieces};
use crate::{Found, via};

/// The pin proptastic inserted for `id` in `source`: where it starts and ends, as tokens read it.
fn span(source: &str, id: &str) -> Option<(usize, usize)> {
    let quoted = format!("\"{}\"", via(id));
    let tokens: Vec<(usize, &str)> = pieces(source, 0)
        .filter(|(_, piece)| !piece.trim().is_empty())
        .collect();
    let texts: Vec<&str> = tokens.iter().map(|(_, text)| *text).collect();
    let via = (4..texts.len())
        .find(|at| texts[at - 4..=*at] == [")", ".", "via", "(", quoted.as_str()])?;
    let close = match texts.get(via + 1..via + 3) {
        Some([",", ")"]) => via + 2,
        _ if texts.get(via + 1) == Some(&")") => via + 1,
        _ => return None,
    };
    let opened = opening(&texts, via - 4)?;
    let example = opened.checked_sub(2)?;
    if !matches!(texts[example..opened], [".", "example" | "laws_example"]) {
        return None;
    }
    let (start, end) = (tokens[example].0, tokens[close].0 + 1);
    let mut before = "";
    for (_, piece) in pieces(&source[..end], start) {
        if comment(piece) && !(names_a_draw(piece) && matches!(before, "(" | ",")) {
            return None;
        }
        if !piece.trim().is_empty() {
            before = piece;
        }
    }
    Some((start, end))
}

/// Whether `piece` is a comment that names a draw, `/* a */`, as a pin of several draws puts
/// before each value.
fn names_a_draw(piece: &str) -> bool {
    let name = piece
        .strip_prefix("/* ")
        .and_then(|rest| rest.strip_suffix(" */"));
    name.is_some_and(|name| {
        !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_')
    })
}

/// The index of the bracket that the closing bracket at `close` in `tokens` closes.
fn opening(tokens: &[&str], close: usize) -> Option<usize> {
    let mut depth = 0usize;
    for index in (0..=close).rev() {
        match tokens[index] {
            ")" | "]" | "}" => depth += 1,
            "(" | "[" | "{" if depth == 1 => return Some(index),
            "(" | "[" | "{" => depth -= 1,
            _ => {}
        }
    }
    None
}

/// The pin proptastic inserted for `id` in `source`, on one line or several, wherever it is:
/// the line it starts on (from 1) and the lines it's on.
pub fn find(source: &str, id: &str) -> Option<Found> {
    let (start, end) = span(source, id)?;
    Some(Lines::around(source, start, end).found(source))
}

/// `source` without the pin proptastic inserted for `id`, and the pin found; `None` when it isn't
/// there, or has changed. The lines it was alone on go with it, and one line break; on a line with
/// other code, only its text does.
pub fn remove(source: &str, id: &str) -> Option<(String, Found)> {
    let (start, end) = span(source, id)?;
    let lines = Lines::around(source, start, end);
    let left = format!(
        "{}{}",
        &source[lines.first..start],
        &source[end..lines.last]
    );
    let text = if !left.trim().is_empty() {
        format!("{}{}", &source[..start], &source[end..])
    } else if lines.last < source.len() {
        format!("{}{}", &source[..lines.first], &source[lines.last + 1..])
    } else {
        let kept = &source[..lines.first.saturating_sub(1)];
        kept.strip_suffix('\r').unwrap_or(kept).to_string()
    };
    Some((text, lines.found(source)))
}

/// The lines a pin is on: where the first starts, and where the last ends, before its line break.
struct Lines {
    first: usize,
    last: usize,
}

impl Lines {
    /// The lines the text from `start` to `end` in `source` is on.
    fn around(source: &str, start: usize, end: usize) -> Self {
        Self {
            first: source[..start].rfind('\n').map_or(0, |at| at + 1),
            last: source[end..].find('\n').map_or(source.len(), |at| end + at),
        }
    }

    /// These lines of `source` as found: the first's number (from 1), and their text.
    fn found(&self, source: &str) -> Found {
        Found {
            line: source[..self.first].matches('\n').count() + 1,
            text: source[self.first..self.last]
                .trim_end_matches('\r')
                .to_string(),
        }
    }
}

#[cfg(test)]
mod tests;
