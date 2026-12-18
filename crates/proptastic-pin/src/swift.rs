//! Swift's chains, as the Swift edition's `pin` binding (E20) has them: the pin goes in as in a
//! Java chain, `.example(…).via("proptastic: c4f1a2b9e")` on a line of its own, after the chain's
//! last `.example(…)` or `.examples(…)`, else after the `forAll(…)` line, indented as the line
//! after it. The pin's own text is the failure's: one argument for each draw, `.example(1, 2)`, a
//! named draw's after its name in a comment, `.example(/* lo */ 0, /* hi */ 0)`.
//!
//! A chain `swift format` kept on one line, `await forAll(…).check { x in`, is broken before the
//! call the pin goes in front of, as `swift format` breaks a chain: the rest on a line of its own,
//! two spaces in from the statement, its indentation's unit, with the pin before it. `--remove`
//! finds the pin by its `.via(…)`, as Java's is ([`crate::remove`]).

use crate::{Chain, Pinned, Refused, closing, indent_of, inserted, pinned};

/// The call a Swift chain starts with.
pub const CALL: &str = "forAll";

/// How far in from its statement `swift format` puts a chain's line after the first: its
/// indentation's unit, two spaces.
const CONTINUED: &str = "  ";

/// `source` with `pin` inserted for the counterexample `id`, in the chain whose `forAll(` is on
/// line `at` (from 1).
pub fn insert(source: &str, at: usize, pin: &str, id: &str) -> Result<Pinned, Refused> {
    let chain = Chain {
        call: CALL,
        after: &[],
    };
    let line = |indent: &str| vec![format!("{indent}{}", pinned(pin, id))];
    match inserted(source, at, &chain, line) {
        Err(Refused::OneLine) => broken(source, at, pin, id),
        inserted => inserted,
    }
}

/// `source` with the chain on line `at`, which goes on past its `forAll(…)` on that line, broken
/// before its next call, and `pin` put in the break: the call's line kept to `forAll(…)`, then the
/// pin and the rest each on a line of its own, two spaces in from the statement. Refused when
/// nothing of the chain follows `forAll(…)` on its line.
fn broken(source: &str, at: usize, pin: &str, id: &str) -> Result<Pinned, Refused> {
    let ending = if source.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let mut lines: Vec<&str> = source.lines().collect();
    let first = lines[at - 1];
    let call = first.find(&format!("{CALL}(")).unwrap_or(0);
    let close = call + closing(&first[call..]).unwrap_or(0) + 1;
    let rest = first[close..].trim_start();
    if !rest.starts_with('.') {
        return Err(Refused::OneLine);
    }
    let indent = format!("{}{CONTINUED}", indent_of(first));
    let inserted = format!("{indent}{}", pinned(pin, id));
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
    })
}

#[cfg(test)]
mod tests;
