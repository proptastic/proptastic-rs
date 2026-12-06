//! Finding a Rust pin again, wherever `cargo fmt` has moved it (decision 126): by its
//! `.via("proptastic: <id>")`, then back over the `.example(…)` before it, read as tokens, so a pin
//! on one line or several, or joined to the chain's other calls, is the same pin. A pin whose
//! `.via(…)` follows no `.example(…)`, or with a comment in it, has changed, and isn't taken out.

use super::{comment, pieces};
use crate::{Found, via};

/// The pin proptastic inserted for `id` in `source`: where it starts and ends, as tokens read it.
fn span(source: &str, id: &str) -> Option<(usize, usize)> {
    let quoted = format!("\"{}\"", via(id));
    let tokens: Vec<(usize, &str)> = pieces(source, 0)
        .filter(|(_, piece)| !piece.trim().is_empty())
        .collect();
    let texts: Vec<&str> = tokens.iter().map(|(_, text)| *text).collect();
    let at = (3..texts.len()).find(|at| {
        texts[at - 3..=*at] == [".", "via", "(", quoted.as_str()]
            && texts[..at - 3].ends_with(&[")"])
    })?;
    let close = match texts.get(at + 1..at + 3) {
        Some([",", ")"]) => at + 2,
        _ if texts.get(at + 1) == Some(&")") => at + 1,
        _ => return None,
    };
    let opened = opening(&texts[..at - 3])?;
    let example = opened.checked_sub(2)?;
    if texts[example..opened] != [".", "example"] {
        return None;
    }
    let end = tokens[close].0 + 1;
    let pin = &tokens[example..=close];
    if pin.iter().any(|(_, piece)| comment(piece)) {
        return None;
    }
    Some((tokens[example].0, end))
}

/// The index of the bracket that the last of `tokens`, a closing bracket, closes.
fn opening(tokens: &[&str]) -> Option<usize> {
    let mut depth = 0usize;
    for (index, token) in tokens.iter().enumerate().rev() {
        match *token {
            ")" | "]" | "}" => depth += 1,
            "(" | "[" | "{" => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(index);
                }
            }
            _ => {}
        }
    }
    None
}

/// The pin proptastic inserted for `id` in `source`, on one line or several, wherever it is:
/// the line it starts on (from 1) and the lines it's on.
pub fn find(source: &str, id: &str) -> Option<Found> {
    let (start, end) = span(source, id)?;
    let first = source[..start].rfind('\n').map_or(0, |at| at + 1);
    let last = source[end..].find('\n').map_or(source.len(), |at| end + at);
    Some(Found {
        line: source[..start].matches('\n').count() + 1,
        text: source[first..last].trim_end_matches('\r').to_string(),
    })
}

/// `source` without the pin proptastic inserted for `id`, and the pin found; `None` when it isn't
/// there, or has changed. The lines it was alone on go with it; on a line with other code, only
/// its text does.
pub fn remove(source: &str, id: &str) -> Option<(String, Found)> {
    let found = find(source, id)?;
    let (start, end) = span(source, id)?;
    let first = source[..start].rfind('\n').map_or(0, |at| at + 1);
    let last = source[end..].find('\n').map_or(source.len(), |at| end + at);
    let left = format!("{}{}", &source[first..start], &source[end..last]);
    let text = if left.trim().is_empty() {
        let after = source[last..].strip_prefix('\n').map_or(last, |_| last + 1);
        let before = if after == last && first > 0 {
            first - 1
        } else {
            first
        };
        format!("{}{}", &source[..before], &source[after..])
    } else {
        format!("{}{}", &source[..start], &source[end..])
    };
    Some((text, found))
}

#[cfg(test)]
mod tests;
