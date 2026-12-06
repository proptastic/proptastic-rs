//! `strings().matching(regex)`: strings a regular expression matches in full, in the `regex`
//! crate's syntax, each draw checked with that crate (decision 42, E16).

mod class;
mod pattern;

use regex::Regex;

use super::super::sizes::{MAX, MORE};
use crate::{Domain, Source};
use pattern::Node;

/// Strings a regular expression matches in full: made by
/// [`strings().matching(…)`](super::Strings::matching). Each alternative, repeat and character is
/// one choice, so a counterexample shrinks as any other draw does: to the first alternative, the
/// fewest repeats, and each character to the simplest its class holds, in strings' order.
#[derive(Debug, Clone)]
pub struct Matching {
    /// The expression, as written.
    pattern: String,
    /// What it draws from.
    root: Node,
    /// The expression anchored at both ends, which every draw must match.
    whole: Regex,
}

impl Matching {
    /// Strings `pattern` matches, refused where it can't be drawn from.
    #[track_caller]
    pub(super) fn new(pattern: &str) -> Self {
        match Self::read(pattern) {
            Ok(matching) => matching,
            Err(message) => panic!("{message}"),
        }
    }

    fn read(pattern: &str) -> Result<Self, String> {
        let root = pattern::parse(pattern)?;
        let whole = Regex::new(&format!("^(?:{pattern})$")).map_err(|e| pattern::needs(&e))?;
        Ok(Self {
            pattern: pattern.to_string(),
            root,
            whole,
        })
    }

    /// `drawn`, which the expression must match: one it doesn't is a bug in proptastic, and stops
    /// the run rather than check a value the property never asked for.
    fn checked(&self, drawn: String) -> String {
        if !self.whole.is_match(&drawn) {
            panic!(
                "proptastic: matching() drew {}, which {} doesn't match: a bug in proptastic.",
                crate::source_form::quoted(&drawn),
                self.pattern
            );
        }
        drawn
    }
}

impl Domain<String> for Matching {
    fn draw(&self, source: &mut Source) -> String {
        let mut drawn = String::new();
        self.root.draw_into(source, &mut drawn);
        self.checked(drawn)
    }
}

impl Node {
    /// What this part draws, written to the end of `out`.
    fn draw_into(&self, source: &mut Source, out: &mut String) {
        match self {
            Node::Chars(class) => out.push(class.draw(source)),
            Node::Sequence(parts) => {
                for part in parts {
                    part.draw_into(source, out);
                }
            }
            Node::Either(alternatives) => {
                let pick = source.even(alternatives.len() as u64 - 1) as usize;
                alternatives[pick].draw_into(source, out);
            }
            Node::Repeat { node, least, most } => repeat(node, *least, *most, source, out),
        }
    }
}

/// `node` at least `least` times, then each time more with a flag, as a string's characters are,
/// so it's `least` and about 7 more, and with no most at most 100 more.
fn repeat(node: &Node, least: u32, most: Option<u32>, source: &mut Source, out: &mut String) {
    let most = most.unwrap_or_else(|| least.saturating_add(MAX as u32));
    let mut times = 0;
    while times < least || (times < most && source.flag(MORE)) {
        node.draw_into(source, out);
        times += 1;
    }
}

#[cfg(test)]
mod tests;
