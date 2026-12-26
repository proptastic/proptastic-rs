//! [`Labelled`], a domain whose draw a failure names by a label: `.named("amount")`
//! (decision 141).

use proptastic_files::escaping;

use crate::domain::writes_through;
use crate::explain::Apart;
use crate::{Domain, Source, Writes};

/// A domain whose draw a failure names by a label, made by [`Domain::named`]. It draws as its
/// domain does, from the same choices and in the same spans, so a label changes no seed, id,
/// corpus entry or shrink; the label is for output only.
#[derive(Clone)]
pub struct Labelled<D> {
    domain: D,
    label: String,
}

impl<D> Labelled<D> {
    /// `domain` named `label`, refused if `label` couldn't sit in a pin's block comment or on one
    /// line of a report.
    #[track_caller]
    pub(crate) fn new(domain: D, label: &str) -> Self {
        if let Err(refused) = checked(label) {
            panic!("{refused}");
        }
        Self {
            domain,
            label: shown(label),
        }
    }
}

/// `label`, or why it can't name a draw: empty; holding `*/`, which would end the comment a pin
/// names it in, or `/*`, which would open another, as Rust's block comments nest; or breaking a
/// line, which a one-line fact can't hold.
pub(crate) fn checked(label: &str) -> Result<&str, String> {
    if label.is_empty() {
        return Err("proptastic: a draw's name can't be empty: give .named(…) a label".to_string());
    }
    for (pair, does) in [("*/", "end"), ("/*", "open")] {
        if label.contains(pair) {
            return Err(format!(
                "proptastic: a draw's name can't hold {pair}, which would {does} a comment in the \
                 pin line: {}",
                shown(label)
            ));
        }
    }
    if label.chars().any(breaks_a_line) {
        let escaped: String = label.chars().flat_map(char::escape_default).collect();
        return Err(format!("proptastic: a draw's name is one line: {escaped}"));
    }
    Ok(label)
}

/// Whether `c` breaks a line: a line feed, a carriage return, a next line, or a line or paragraph
/// separator.
fn breaks_a_line(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}')
}

/// `label` as output shows it: each character a value's text escapes, as a bidi control, escaped
/// as it is there, `\u{202e}` (decisions 17 and 101).
fn shown(label: &str) -> String {
    label
        .chars()
        .map(|c| {
            if escaping::escaped(c) {
                format!("\\u{{{:x}}}", u32::from(c))
            } else {
                c.to_string()
            }
        })
        .collect()
}

impl<T, D: Domain<T>> Domain<T> for Labelled<D> {
    fn draw(&self, source: &mut Source) -> T {
        self.domain.draw(source)
    }

    fn weight(&self) -> u64 {
        self.domain.weight()
    }

    fn cases(&self) -> usize {
        self.domain.cases()
    }

    fn plain_choices(&self, value: &T) -> Option<Vec<u64>> {
        self.domain.plain_choices(value)
    }

    fn several(&self) -> bool {
        self.domain.several()
    }

    fn draws(&self) -> usize {
        self.domain.draws()
    }

    fn draw_apart(&self, apart: &mut Apart) -> T {
        self.domain.draw_apart(apart)
    }

    /// The label, the last said, for a single draw; a tuple's parts keep their own.
    fn labels(&self) -> Vec<Option<String>> {
        if self.domain.several() {
            self.domain.labels()
        } else {
            vec![Some(self.label.clone())]
        }
    }
}

/// A labelled domain's values are its domain's, written as it writes them.
impl<T, D: Writes<T>> Writes<T> for Labelled<D> {
    writes_through!(self => self.domain);
}

#[cfg(test)]
mod tests;
