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
//!
//! Rust's chains, which start with `for_all(…)`, are [`rust`]'s: the same edit, as rustfmt would
//! lay it out, a chain on one line broken to take it, and two more refusals, a chain inside a
//! macro and one built outside the test function; and its pins are found by their tokens, wherever
//! `cargo fmt` moved them.
//!
//! Swift's chains, which start with `forAll(…)` as Java's do, are [`swift`]'s: the same edit, a
//! chain `swift format` kept on one line broken to take it.
//!
//! C#'s chains, which start with `ForAll(…)`, are [`csharp`]'s: the same edit in C#'s casing,
//! `.Example(…).Via("proptastic: c4f1a2b9e")`, a chain kept on one line broken to take it.
//!
//! F#'s, pipelines that start with `forAll (…)`, are [`fsharp`]'s: the same edit in F#'s words,
//! `|> example (…) |> via "proptastic: c4f1a2b9e"`, after the pipeline's last `|> example`.
#![expect(
    clippy::missing_errors_doc,
    reason = "published nowhere, so no reader looks for `# Errors` on docs.rs: \
              the CLI is its one caller, and says each refusal to the person"
)]

pub mod csharp;
pub mod fsharp;
pub mod rust;
pub mod swift;

/// What `.via` says of an example proptastic pinned: `proptastic: c4f1a2b9e`.
pub fn via(id: &str) -> String {
    format!("proptastic: {id}")
}

/// The pin line's code, without its indent: the failure's pin line, then `.via(…)` with the id, or
/// C#'s `.Via(…)` after a C# pin line, `.Example(…)`, or F#'s `|> via` after an F# one, `|>
/// example …`, so a line to paste is in its language.
pub fn pinned(pin: &str, id: &str) -> String {
    if pin.starts_with(".Example") {
        return csharp::pinned(pin, id);
    }
    if pin.starts_with("|>") {
        return fsharp::pinned(pin, id);
    }
    format!("{pin}.via(\"{}\")", via(id))
}

/// A pin inserted: the source with it, the line it starts on (from 1) and its lines as inserted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pinned {
    /// The source, the pin inserted.
    pub text: String,
    /// The line the pin starts on, counted from 1.
    pub line: usize,
    /// The pin's lines, as inserted, with their indent.
    pub inserted: String,
    /// The `using static` a C# typed pin needed, where it went in with it: its line, from 1, and
    /// its text.
    pub using: Option<Found>,
}

/// The call a Java chain starts with.
pub const JAVA: &str = "forAll";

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
    /// The chain is inside a macro: a `macro_rules!` or a macro's call, whose code isn't Rust's
    /// until it's expanded.
    InMacro,
    /// The chain is built outside the test function, the function named: in the function it's
    /// in, or in none.
    Elsewhere {
        /// The test function the pin was asked for.
        function: String,
        /// The function the chain is in, or `None` when it's in none.
        found: Option<String>,
    },
}

impl Refused {
    /// Why, in a person's words, of a chain that starts with `call`: `forAll` or `for_all`.
    pub fn said(&self, call: &str) -> String {
        match self {
            Refused::NoForAll(None) => "the file is shorter than that now".to_string(),
            Refused::NoForAll(Some(_)) => format!(
                "that line has no {call}( now: the code moved, or the chain is built elsewhere"
            ),
            Refused::SpansLines => format!("its {call}(…) call spans more than one line"),
            Refused::OneLine => {
                format!("its chain doesn't go on to a line of its own after {call}(…)")
            }
            Refused::ExampleSpans(line) => {
                format!("the .example(…) on line {line} spans more than one line")
            }
            Refused::InMacro => {
                format!("its {call}(…) is inside a macro, whose code proptastic doesn't edit")
            }
            Refused::Elsewhere { function, found } => match found {
                Some(found) => {
                    format!("its chain is built in {found}, not in the test function {function}")
                }
                None => format!("its chain is built outside the test function {function}"),
            },
        }
    }
}

/// `source` with `pin` inserted for the counterexample `id`, in the chain whose `forAll(` is on
/// line `at` (from 1).
pub fn insert(source: &str, at: usize, pin: &str, id: &str) -> Result<Pinned, Refused> {
    let chain = Chain {
        call: JAVA,
        after: &[],
        examples: EXAMPLES,
    };
    inserted(source, at, &chain, |indent| {
        vec![format!("{indent}{}", pinned(pin, id))]
    })
}

/// A language's chains: the call one starts with, the calls of it that a pin goes after, as well
/// as after its examples, and its examples' calls.
struct Chain<'a> {
    call: &'a str,
    after: &'a [&'a str],
    examples: &'a [&'a str],
}

/// The calls that give a chain its examples, in Java, Rust and Swift.
const EXAMPLES: &[&str] = &[".example(", ".examples(", ".example_abc("];

/// `source` with the lines `pin` gives, from the indent of the chain's line after its call, put in
/// the chain of `chain`'s language whose call is on line `at` (from 1).
fn inserted(
    source: &str,
    at: usize,
    chain: &Chain,
    pin: impl FnOnce(&str) -> Vec<String>,
) -> Result<Pinned, Refused> {
    let ending = if source.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let mut lines: Vec<&str> = source.lines().collect();
    let place = chain_end(&lines, at, chain)?;
    let pin = pin(indent_of(lines[at]));
    lines.splice(place..place, pin.iter().map(String::as_str));
    let inserted = pin.join("\n");
    let mut text = lines.join(ending);
    if source.ends_with('\n') {
        text.push_str(ending);
    }
    Ok(Pinned {
        text,
        line: place + 1,
        inserted,
        using: None,
    })
}

/// The index of the line a pin goes before, in the chain whose call is on line `at`: after the
/// chain's last `.example(…)` or `.examples(…)`, or line starting with one of `chain.after`'s
/// calls, else after the call's line.
fn chain_end(lines: &[&str], at: usize, chain: &Chain) -> Result<usize, Refused> {
    let call = chain.call;
    let Some(first) = at.checked_sub(1).and_then(|index| lines.get(index)) else {
        return Err(Refused::NoForAll(None));
    };
    let Some(start) = first.find(&format!("{call}(")) else {
        return Err(Refused::NoForAll(Some((*first).to_string())));
    };
    if !closes(&first[start + call.len()..]) {
        return Err(Refused::SpansLines);
    }
    let chained = |line: &&str| line.trim_start().starts_with('.');
    if !lines.get(at).is_some_and(chained) {
        return Err(Refused::OneLine);
    }
    let mut place = at;
    for (index, line) in lines.iter().enumerate().skip(at) {
        if !chained(line) {
            break;
        }
        let trimmed = line.trim_start();
        if chain.examples.iter().any(|call| trimmed.starts_with(call)) {
            if !closes(&trimmed[trimmed.find('(').unwrap_or(0)..]) {
                return Err(Refused::ExampleSpans(index + 1));
            }
            place = index + 1;
        }
        if chain.after.iter().any(|after| trimmed.starts_with(after)) {
            place = place.max(index + 1);
        }
    }
    Ok(place)
}

/// Whether the parenthesis `text` opens with closes within it, strings and characters skipped.
fn closes(text: &str) -> bool {
    closing(text).is_some()
}

/// Where the parenthesis `text` opens with closes within it, strings and characters skipped. A
/// `'` that doesn't start a character, `'a'` or `'\n'`, is a Rust lifetime's, `&'a str`.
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
            '"' => quote = Some(c),
            '\'' if character(&text[at..]) => quote = Some(c),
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

/// Whether `text`, which starts with a `'`, starts a character: an escape, or one character and
/// its closing `'`.
fn character(text: &str) -> bool {
    let mut after = text.chars().skip(1);
    matches!(
        (after.next(), after.next()),
        (Some('\\'), _) | (Some(_), Some('\''))
    )
}

/// The spaces and tabs `line` starts with.
fn indent_of(line: &str) -> &str {
    &line[..line.len() - line.trim_start().len()]
}

/// A pinned line found: where it is (from 1) and its text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// The line it's on, counted from 1.
    pub line: usize,
    /// The line's text.
    pub text: String,
}

/// The line proptastic pinned for `id` in `source`, as it inserted it: an `.example(…)` alone on
/// its line, closed there, then `.via("proptastic: <id>")` and nothing after it.
pub fn find(source: &str, id: &str) -> Option<Found> {
    found(source, id, ".example", ".via")
}

/// The line proptastic pinned for `id` in `source`, its calls named `example` and `via`: an
/// example alone on its line, closed there, then `via` with `proptastic: <id>` and nothing after.
fn found(source: &str, id: &str, example: &str, via_call: &str) -> Option<Found> {
    let ending = format!("{via_call}(\"{}\")", via(id));
    source.lines().enumerate().find_map(|(index, line)| {
        let trimmed = line.trim();
        let pin = trimmed.strip_suffix(&ending)?;
        let call = pin.strip_prefix(example)?;
        let unchanged = call.starts_with('(') && closing(call) == Some(call.len() - 1);
        unchanged.then(|| Found {
            line: index + 1,
            text: line.to_string(),
        })
    })
}

/// The line, from 1, that what was on line `at` of `source` is on now, when only pins proptastic
/// put in above it since have moved it: `at` when `is_it` holds of that line, else the first line
/// below it that `is_it` holds of, no further down than the pins above it can have moved it. A
/// line moved any other way isn't looked for: `at` again.
pub fn now_at(source: &str, at: usize, is_it: impl Fn(&str) -> bool) -> usize {
    let lines: Vec<&str> = source.lines().collect();
    let there = |line: usize| {
        line.checked_sub(1)
            .and_then(|index| lines.get(index))
            .is_some_and(|text| is_it(text))
    };
    if there(at) {
        return at;
    }
    (at + 1..=lines.len())
        .find(|line| there(*line) && line - at <= pinned_above(&lines[..line - 1]))
        .unwrap_or(at)
}

/// The most lines the pins in `lines` can have added: each its own, from its `.example` to its
/// `.via`, and one more for a chain kept on one line, which a pin breaks. C#'s `.Example` and
/// `.Via` are read as theirs, and each `using static` a C# pin added counts two, with the blank
/// line that may follow it.
fn pinned_above(lines: &[&str]) -> usize {
    let usings = lines.iter().filter(|line| csharp::is_marked(line)).count();
    usings * 2 + pins_above(lines)
}

/// The most lines the pins in `lines` can have added, from each `.example` to its `.via`, or F#'s
/// `|> example` to its `|> via`, and one more each for a chain a pin broke.
fn pins_above(lines: &[&str]) -> usize {
    let vias = lines.iter().enumerate().filter(|(_, line)| {
        let line = line.to_ascii_lowercase();
        line.contains(".via(\"proptastic: ") || line.contains("|> via \"proptastic: ")
    });
    vias.map(|(via, _)| {
        let example = lines[..=via]
            .iter()
            .rposition(|line| {
                let line = line.to_ascii_lowercase();
                line.contains(".example") || line.contains("|> example")
            })
            .unwrap_or(via);
        via - example + 2
    })
    .sum()
}

/// Whether `source` mentions the id `id` in a `proptastic:` `.via` at all, changed or not.
pub fn mentions(source: &str, id: &str) -> bool {
    source.contains(&format!("\"{}\"", via(id)))
}

/// `source` without the line proptastic pinned for `id`, and the line taken out; `None` when it
/// isn't there as inserted.
pub fn remove(source: &str, id: &str) -> Option<(String, Found)> {
    without(source, find(source, id)?)
}

/// `source` without the line `found`, and it.
fn without(source: &str, found: Found) -> Option<(String, Found)> {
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

/// `source` with the chain on line `at`, which goes on past its `call(…)` on that line, broken
/// before its next call, and `pin`, the line's code, put in the break: the call's line kept to
/// `call(…)` and any of `after`'s calls straight after it, then the pin and the rest each on a
/// line of its own, `continued` in from the statement. Refused when nothing of the chain follows
/// those on its line.
fn broken(
    source: &str,
    at: usize,
    (call, after): (&str, &[&str]),
    continued: &str,
    pin: &str,
) -> Result<Pinned, Refused> {
    let ending = if source.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let mut lines: Vec<&str> = source.lines().collect();
    let first = lines[at - 1];
    let start = first.find(&format!("{call}(")).unwrap_or(0);
    let mut close = start + closing(&first[start..]).unwrap_or(0) + 1;
    while let Some(next) = after
        .iter()
        .find(|next| first[close..].trim_start().starts_with(*next))
    {
        let from = close + first[close..].find(next).unwrap_or(0);
        close = from + closing(&first[from..]).unwrap_or(0) + 1;
    }
    let rest = first[close..].trim_start();
    if !rest.starts_with('.') {
        return Err(Refused::OneLine);
    }
    let indent = format!("{}{continued}", indent_of(first));
    let inserted = format!("{indent}{pin}");
    let rest = format!("{indent}{rest}");
    let head = first[..close].trim_end();
    lines.splice(at - 1..at, [head, inserted.as_str(), rest.as_str()]);
    let mut text = lines.join(ending);
    if source.ends_with('\n') {
        text.push_str(ending);
    }
    Ok(Pinned {
        text,
        line: at + 1,
        inserted,
        using: None,
    })
}

#[cfg(test)]
mod tests;
