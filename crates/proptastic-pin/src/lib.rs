//! Pinning a counterexample in a property's source, as text, never as a parse: the line
//! `example` inserts, where it goes, and taking it out again (the contract's decision 54 and
//! Java's `pin` binding, E20).
//!
//! The pin goes on a line of its own in the chain, `.example(…).via("proptastic: c4f1a2b9e")`,
//! after the chain's last `.example(…)` or `.examples(…)` line, else straight after the
//! `forAll(…)` line, indented as the chain's line after `forAll(…)`. A chain this doesn't edit is
//! refused, never guessed at: a `forAll(…)` whose call spans lines, a line with no `forAll(` (a
//! chain built in a helper, or code that moved), a chain that doesn't go on to a line of its own,
//! or an `.example(…)` that spans lines. The caller prints the line to paste instead.
//!
//! The `proptastic:` prefix in `.via` is reserved, as mutastic's is, so a reviewer finds what was
//! pinned by its text, and [`remove`] takes out exactly the line it inserted, if unchanged.

/// What `.via` says of an example proptastic pinned: `proptastic: c4f1a2b9e`.
pub fn via(id: &str) -> String {
    format!("proptastic: {id}")
}

/// The pin line's code, without its indent: the failure's pin line, then `.via(…)` with the id.
pub fn pinned(pin: &str, id: &str) -> String {
    format!("{pin}.via(\"{}\")", via(id))
}

/// A pin inserted: the source with it, the line it's on (from 1) and the line as inserted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pinned {
    pub text: String,
    pub line: usize,
    pub inserted: String,
}

/// Why a chain isn't one this edits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// The line has no `forAll(`: the code moved, or the chain is built elsewhere. The line's
    /// text, or `None` past the file's end.
    NoForAll(Option<String>),
    /// The `forAll(…)` call doesn't close on its line.
    SpansLines,
    /// Nothing of the chain follows on a line of its own to put the pin before.
    OneLine,
    /// An `.example(…)` of the chain doesn't close on its line.
    ExampleSpans(usize),
}

impl Refused {
    /// Why, in a person's words.
    pub fn said(&self) -> String {
        match self {
            Refused::NoForAll(None) => "the file is shorter than that now".to_string(),
            Refused::NoForAll(Some(_)) => {
                "that line has no forAll( now: the code moved, or the chain is built elsewhere"
                    .to_string()
            }
            Refused::SpansLines => "its forAll(…) call spans more than one line".to_string(),
            Refused::OneLine => {
                "its chain doesn't go on to a line of its own after forAll(…)".to_string()
            }
            Refused::ExampleSpans(line) => {
                format!("the .example(…) on line {line} spans more than one line")
            }
        }
    }
}

/// `source` with `pin` inserted for the counterexample `id`, in the chain whose `forAll(` is on
/// line `at` (from 1).
pub fn insert(source: &str, at: usize, pin: &str, id: &str) -> Result<Pinned, Refused> {
    let ending = if source.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let mut lines: Vec<&str> = source.lines().collect();
    let place = chain_end(&lines, at)?;
    let indent = indent_of(lines[at]);
    let inserted = format!("{indent}{}", pinned(pin, id));
    lines.insert(place, &inserted);
    let mut text = lines.join(ending);
    if source.ends_with('\n') {
        text.push_str(ending);
    }
    Ok(Pinned {
        text,
        line: place + 1,
        inserted,
    })
}

/// The index of the line a pin goes before, in the chain whose `forAll(` is on line `at`: after
/// the chain's last `.example(…)` or `.examples(…)`, else after the `forAll(…)` line.
fn chain_end(lines: &[&str], at: usize) -> Result<usize, Refused> {
    let Some(first) = at.checked_sub(1).and_then(|index| lines.get(index)) else {
        return Err(Refused::NoForAll(None));
    };
    let Some(call) = first.find("forAll(") else {
        return Err(Refused::NoForAll(Some((*first).to_string())));
    };
    if !closes(&first[call + "forAll".len()..]) {
        return Err(Refused::SpansLines);
    }
    let chained = |line: &&str| line.trim_start().starts_with('.');
    if !lines.get(at).is_some_and(chained) {
        return Err(Refused::OneLine);
    }
    let mut after = at;
    for (index, line) in lines.iter().enumerate().skip(at) {
        if !chained(line) {
            break;
        }
        let trimmed = line.trim_start();
        if trimmed.starts_with(".example(") || trimmed.starts_with(".examples(") {
            if !closes(&trimmed[trimmed.find('(').unwrap_or(0)..]) {
                return Err(Refused::ExampleSpans(index + 1));
            }
            after = index + 1;
        }
    }
    Ok(after)
}

/// Whether the parenthesis `text` opens with closes within it, strings and characters skipped.
fn closes(text: &str) -> bool {
    closing(text).is_some()
}

/// Where the parenthesis `text` opens with closes within it, strings and characters skipped.
fn closing(text: &str) -> Option<usize> {
    let mut depth = 0usize;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for (at, c) in text.char_indices() {
        if let Some(open) = quote {
            match c {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                _ if c == open => quote = None,
                _ => {}
            }
            continue;
        }
        match c {
            '"' | '\'' => quote = Some(c),
            '(' => depth += 1,
            ')' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(at);
                }
            }
            _ => {}
        }
    }
    None
}

/// The spaces and tabs `line` starts with.
fn indent_of(line: &str) -> &str {
    &line[..line.len() - line.trim_start().len()]
}

/// A pinned line found: where it is (from 1) and its text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub line: usize,
    pub text: String,
}

/// The line proptastic pinned for `id` in `source`, as it inserted it: an `.example(…)` alone on
/// its line, closed there, then `.via("proptastic: <id>")` and nothing after it.
pub fn find(source: &str, id: &str) -> Option<Found> {
    let ending = format!(".via(\"{}\")", via(id));
    source.lines().enumerate().find_map(|(index, line)| {
        let trimmed = line.trim();
        let pin = trimmed.strip_suffix(&ending)?;
        let call = pin.strip_prefix(".example")?;
        let unchanged = call.starts_with('(') && closing(call) == Some(call.len() - 1);
        unchanged.then(|| Found {
            line: index + 1,
            text: line.to_string(),
        })
    })
}

/// Whether `source` mentions the id `id` in a `proptastic:` `.via` at all, changed or not.
pub fn mentions(source: &str, id: &str) -> bool {
    source.contains(&format!("\"{}\"", via(id)))
}

/// `source` without the line proptastic pinned for `id`, and the line taken out; `None` when it
/// isn't there as inserted.
pub fn remove(source: &str, id: &str) -> Option<(String, Found)> {
    let found = find(source, id)?;
    let ending = if source.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let mut lines: Vec<&str> = source.lines().collect();
    lines.remove(found.line - 1);
    let mut text = lines.join(ending);
    if source.ends_with('\n') {
        text.push_str(ending);
    }
    Some((text, found))
}

#[cfg(test)]
mod tests;
