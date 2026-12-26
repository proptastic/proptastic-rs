//! F#'s chains, as the C# edition's F# words have them: a pipeline, `forAll (…)`, then `|> example
//! …`, then `|> check …`. The pin is the failure's own pin line, `|> example (1L, 2)`, and
//! `|> via "proptastic: c4f1a2b9e"` after it, on a line of its own in the pipeline: after its last
//! `|> example` or `|> examples`, or its `|> threads`, which steps on threads are pinned after,
//! else straight after the `forAll (…)` line, indented as the pipeline's line after it. A pin over
//! several lines, steps as a list, `|> example [` to `]`, goes in as it is, each line from that
//! indent, the `|> via` after its last; a note the failure ends its pin with, `// …`, stays last.
//!
//! A pipeline kept on one line, `forAll (…) |> check (…)`, is broken before its first `|>`: the
//! pin, then the rest, each on a line of its own in `forAll`'s column. A line the pipeline's
//! `|> check` is on, as an F# library before the manifest said its `forAll` line wrote it, is read
//! up to its `forAll`. `--remove` finds the pin by its `|> via`, all its lines.

use crate::{Found, Pinned, Refused};

/// The call an F# pipeline starts with.
pub const CALL: &str = "forAll";

/// What a line of a pipeline after its first starts with.
const PIPE: &str = "|>";

/// The calls that give a pipeline its examples.
const EXAMPLES: &[&str] = &["|> example", "|> examples"];

/// The calls a pin goes after as well as after the examples: `|> threads`, as an example of
/// steps on threads is `Steps.thread`s, which only the pipeline after it takes.
const AFTER: &[&str] = &["|> threads"];

/// What a note at the end of a pin starts with.
const NOTE: &str = "  // ";

/// The `|> via` that marks a pin proptastic put in for `id`.
fn via(id: &str) -> String {
    format!("{PIPE} via \"{}\"", crate::via(id))
}

/// The pin's code, without its indent: the failure's pin, then `|> via` with the id, before the
/// note its last line ends with, if any.
pub fn pinned(pin: &str, id: &str) -> String {
    let (code, note) = match pin.rsplit_once('\n') {
        Some((above, last)) => match last.split_once(NOTE) {
            Some((code, note)) => (format!("{above}\n{code}"), format!("{NOTE}{note}")),
            None => (pin.to_string(), String::new()),
        },
        None => match pin.split_once(NOTE) {
            Some((code, note)) => (code.to_string(), format!("{NOTE}{note}")),
            None => (pin.to_string(), String::new()),
        },
    };
    format!("{} {}{note}", code.trim_end(), via(id))
}

/// Where `forAll` is called on `line`: the byte just after the word, where it's a word of its
/// own followed by its domains, `forAll (…)`, `forAll(…)` or `forAll xs`.
fn call_at(line: &str) -> Option<usize> {
    line.match_indices(CALL).find_map(|(at, _)| {
        let before = line[..at].chars().next_back();
        let word = before.is_none_or(|c| !(c.is_alphanumeric() || c == '_' || c == '.'));
        let after = at + CALL.len();
        let then = line[after..].chars().next();
        (word && matches!(then, Some(' ' | '('))).then_some(after)
    })
}

/// Whether an F# pipeline starts on `line`: it calls `forAll`, a word of its own.
pub fn starts(line: &str) -> bool {
    call_at(line).is_some()
}

/// Whether `line` goes on with a pipeline begun above it.
fn piped(line: &str) -> bool {
    line.trim_start().starts_with(PIPE)
}

/// Whether `code`, a line trimmed, starts with one of `calls`, a word of its own.
fn calls(code: &str, calls: &[&str]) -> bool {
    calls.iter().any(|call| {
        code.strip_prefix(call)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with([' ', '(', '[']))
    })
}

/// The index of the line `forAll` is on, of the pipeline on line `at` (from 1): that line, or the
/// one above its `|>` lines.
fn chain_start(lines: &[&str], at: usize) -> Result<usize, Refused> {
    let Some(index) = at.checked_sub(1).filter(|index| *index < lines.len()) else {
        return Err(Refused::NoForAll(None));
    };
    let line = lines[index];
    if call_at(line).is_some() {
        return Ok(index);
    }
    if piped(line) {
        for above in (0..index).rev() {
            if call_at(lines[above]).is_some() {
                return Ok(above);
            }
            if !piped(lines[above]) {
                break;
            }
        }
    }
    Err(Refused::NoForAll(Some(line.to_string())))
}

/// Where `forAll`'s domains end on `line`, its word ending at `after`: past the parenthesis they
/// open with, which must close on the line, else at the line's next `|>`, else its end.
fn domains_end(line: &str, after: usize) -> Result<usize, Refused> {
    let rest = &line[after..];
    let start = after + (rest.len() - rest.trim_start().len());
    if line[start..].starts_with('(') {
        return crate::closing(&line[start..])
            .map(|close| start + close + 1)
            .ok_or(Refused::SpansLines);
    }
    Ok(line[start..]
        .find(&format!(" {PIPE}"))
        .map_or(line.len(), |pipe| start + pipe))
}

/// How deep in brackets `text` leaves one `depth` deep: `(`, `[` and `{` in, their closers out,
/// strings skipped.
fn depth_after(text: &str, depth: usize) -> usize {
    let mut depth = depth;
    let mut quoted = false;
    let mut escaped = false;
    for c in text.chars() {
        if quoted {
            match c {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => quoted = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => quoted = true,
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    depth
}

/// The index of the line the example on line `index` of `lines` ends on: its own, where its
/// brackets close there, else the line they close on; `None` where they never do.
fn example_end(lines: &[&str], index: usize) -> Option<usize> {
    let mut depth = 0;
    for (at, line) in lines.iter().enumerate().skip(index) {
        depth = depth_after(line, depth);
        if depth == 0 {
            return Some(at);
        }
    }
    None
}

/// The index of the line a pin goes before, in the pipeline whose `forAll` is on line `start`:
/// after its last example, or `|> threads`, else after the `forAll` line.
fn pipeline_end(lines: &[&str], start: usize) -> Result<usize, Refused> {
    let mut place = start + 1;
    let mut index = start + 1;
    while index < lines.len() && piped(lines[index]) {
        let code = lines[index].trim_start();
        if calls(code, EXAMPLES) {
            let end = example_end(lines, index).ok_or(Refused::ExampleSpans(index + 1))?;
            place = end + 1;
            index = end + 1;
            continue;
        }
        if calls(code, AFTER) {
            place = index + 1;
        }
        index += 1;
    }
    Ok(place)
}

/// The line ending `source` uses.
fn ending_of(source: &str) -> &'static str {
    if source.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    }
}

/// `lines` joined with `source`'s ending, ending as `source` does.
fn joined(lines: &[&str], source: &str) -> String {
    let ending = ending_of(source);
    let mut text = lines.join(ending);
    if source.ends_with('\n') {
        text.push_str(ending);
    }
    text
}

/// `source` with `pin` inserted for the counterexample `id`, in the pipeline whose `forAll` is on
/// line `at` (from 1), or whose `|>` line is.
pub fn insert(source: &str, at: usize, pin: &str, id: &str) -> Result<Pinned, Refused> {
    let mut lines: Vec<&str> = source.lines().collect();
    let start = chain_start(&lines, at)?;
    let first = lines[start];
    let after = call_at(first).unwrap_or(first.len());
    let end = domains_end(first, after)?;
    let code = pinned(pin, id);
    if first[end..].trim_start().starts_with(PIPE) {
        let call = after - CALL.len();
        let indent: String = first[..call]
            .chars()
            .map(|c| if c == '\t' { '\t' } else { ' ' })
            .collect();
        let pin = from(&indent, &code);
        let rest = format!("{indent}{}", first[end..].trim_start());
        let head = first[..end].trim_end();
        let mut added = vec![head];
        added.extend(pin.iter().map(String::as_str));
        added.push(&rest);
        lines.splice(start..=start, added);
        return Ok(Pinned {
            text: joined(&lines, source),
            line: start + 2,
            inserted: pin.join("\n"),
            using: None,
        });
    }
    if !lines.get(start + 1).is_some_and(|line| piped(line)) {
        return Err(Refused::OneLine);
    }
    let place = pipeline_end(&lines, start)?;
    let pin = from(crate::indent_of(lines[start + 1]), &code);
    lines.splice(place..place, pin.iter().map(String::as_str));
    Ok(Pinned {
        text: joined(&lines, source),
        line: place + 1,
        inserted: pin.join("\n"),
        using: None,
    })
}

/// `code`'s lines, each from `indent`.
fn from(indent: &str, code: &str) -> Vec<String> {
    code.lines().map(|line| format!("{indent}{line}")).collect()
}

/// The lines proptastic pinned for `id` in `source`, as it inserted them: an example from its `|>
/// example` to where its brackets close, `|> via "proptastic: <id>"` after it, then nothing but a
/// note. The line it starts on, and its lines.
pub fn find(source: &str, id: &str) -> Option<Found> {
    let lines: Vec<&str> = source.lines().collect();
    let marked = via(id);
    let (last, code, rest) = lines.iter().enumerate().find_map(|(index, line)| {
        let (code, rest) = line.split_once(&marked)?;
        Some((index, code, rest))
    })?;
    let rest = rest.trim();
    if !(rest.is_empty() || rest.starts_with("//")) {
        return None;
    }
    let mut candidates: Vec<&str> = lines.clone();
    candidates[last] = code;
    let first = (0..=last)
        .rev()
        .find(|index| calls(candidates[*index].trim_start(), EXAMPLES))?;
    (example_end(&candidates, first) == Some(last)).then(|| Found {
        line: first + 1,
        text: lines[first..=last].join("\n"),
    })
}

/// `source` without the lines proptastic pinned for `id`, and them; `None` when they aren't there
/// as inserted.
pub fn remove(source: &str, id: &str) -> Option<(String, Found)> {
    let found = find(source, id)?;
    let mut lines: Vec<&str> = source.lines().collect();
    let first = found.line - 1;
    lines.drain(first..first + found.text.lines().count());
    Some((joined(&lines, source), found))
}

#[cfg(test)]
mod tests;
