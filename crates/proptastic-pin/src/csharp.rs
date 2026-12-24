//! C#'s chains, as the C# edition's `pin` binding (E20) has them: the pin goes in as in a Java
//! chain, in C#'s casing, `.Example(…).Via("proptastic: c4f1a2b9e")` on a line of its own, after the
//! chain's last `.Example(…)` or `.Examples(…)`, else after the `ForAll(…)` line, indented as the
//! line after it. The pin's own text is the failure's: one argument for each draw,
//! `.Example(0, 0)`, a list as a collection expression, `.Example([0, 1])`.
//!
//! A chain kept on one line, `ForAll(…).Check(x => …);` or a test's expression body
//! `=> ForAll(…).Check(…);`, is broken before the call the pin goes in front of: the rest on a line
//! of its own, four spaces in from the statement, C#'s indentation's unit, with the pin before it.
//! `--remove` finds the pin by its `.Via(…)`.

use crate::{Chain, Found, Pinned, Refused, inserted};

/// The call a C# chain starts with.
pub const CALL: &str = "ForAll";

/// The calls that give a C# chain its examples.
const EXAMPLES: &[&str] = &[".Example(", ".Examples("];

/// How far in from its statement a chain's line after the first goes: C#'s indentation's unit,
/// four spaces.
const CONTINUED: &str = "    ";

/// The pin line's code, without its indent: the failure's pin line, then `.Via(…)` with the id.
pub fn pinned(pin: &str, id: &str) -> String {
    format!("{pin}.Via(\"{}\")", crate::via(id))
}

/// `source` with `pin` inserted for the counterexample `id`, in the chain whose `ForAll(` is on
/// line `at` (from 1).
pub fn insert(source: &str, at: usize, pin: &str, id: &str) -> Result<Pinned, Refused> {
    let chain = Chain {
        call: CALL,
        after: &[],
        examples: EXAMPLES,
    };
    let line = |indent: &str| vec![format!("{indent}{}", pinned(pin, id))];
    match inserted(source, at, &chain, line) {
        Err(Refused::OneLine) => crate::broken(source, at, CALL, CONTINUED, &pinned(pin, id)),
        inserted => inserted,
    }
}

/// The line proptastic pinned for `id` in `source`, as it inserted it: an `.Example(…)` alone on
/// its line, closed there, then `.Via("proptastic: <id>")` and nothing after it.
pub fn find(source: &str, id: &str) -> Option<Found> {
    crate::found(source, id, ".Example", ".Via")
}

/// `source` without the line proptastic pinned for `id`, and the line taken out; `None` when it
/// isn't there as inserted.
pub fn remove(source: &str, id: &str) -> Option<(String, Found)> {
    crate::without(source, find(source, id)?)
}

#[cfg(test)]
mod tests;
