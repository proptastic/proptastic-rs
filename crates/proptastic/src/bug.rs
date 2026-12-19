//! [`Bug`], which bug a failure is, so shrinking keeps the one it was given: a smaller input that
//! fails some other way is another bug, and its counterexample would explain a failure nobody saw.

use crate::attempt::{Failure, Place};
use crate::steps::Played;

/// A failure as a bug: where it panicked, none for a check that returned an `Err`, and its
/// message with the values in it taken out.
///
/// Two failures are the same bug when both panicked or both returned, and either panicked at the
/// same place or say a message of the same shape, as Java's are the same bug when they're of one
/// type and share a place or a shape. A stateful test's broken invariant is keyed on its name
/// alone, so shrinking can't trade it for another; a step's own failure is that failure's bug
/// (decision 32). On threads, what went wrong keys it: a deadlock, a stuck thread, the invariant's
/// name (decision 39). An answer a model doesn't give is keyed on the model, as Java's fails from
/// one place whatever answers it prints, which a shorter input shortens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Bug {
    place: Option<Place>,
    shape: String,
    key: Option<String>,
}

impl Bug {
    /// The bug `failure` is.
    pub(crate) fn of(failure: &Failure) -> Self {
        let key = (failure.steps.as_deref())
            .and_then(Played::key)
            .or_else(|| failure.key.clone());
        Self {
            place: failure.at.clone(),
            shape: shape(&failure.message),
            key,
        }
    }

    /// Whether `other` is this bug.
    pub(crate) fn same(&self, other: &Bug) -> bool {
        if self.key.is_some() || other.key.is_some() {
            return self.key == other.key;
        }
        let panicked = self.place.is_some();
        panicked == other.place.is_some()
            && ((panicked && self.place == other.place) || self.shape == other.shape)
    }
}

/// `message` without the values in it, as Java takes them out: each string in double quotes
/// becomes `"…"`, each value in angle brackets `<#>`, then each number `#`. So `left: [3, 1]`
/// and `left: [7]` differ, but `left: 3` and `left: 7` are one shape.
pub(crate) fn shape(message: &str) -> String {
    numbers(&angled(&quoted(message)))
}

/// Each string in double quotes, its escapes inside it, as `"…"`.
fn quoted(message: &str) -> String {
    let mut out = String::new();
    let mut rest = message;
    while let Some(start) = rest.find('"') {
        let Some(length) = closing_quote(&rest[start + 1..]) else {
            break;
        };
        out.push_str(&rest[..start]);
        out.push_str("\"…\"");
        rest = &rest[start + 1 + length + 1..];
    }
    out.push_str(rest);
    out
}

/// The place of the quote that ends a string starting at `text`, past any escaped character.
fn closing_quote(text: &str) -> Option<usize> {
    let mut escaped = false;
    for (at, character) in text.char_indices() {
        match character {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '"' => return Some(at),
            _ => {}
        }
    }
    None
}

/// Each value in angle brackets, one level of brackets inside it allowed, as `<#>`.
fn angled(message: &str) -> String {
    let mut out = String::new();
    let mut rest = message;
    while let Some(start) = rest.find('<') {
        out.push_str(&rest[..start]);
        match closing_angle(&rest[start + 1..]) {
            Some(length) => {
                out.push_str("<#>");
                rest = &rest[start + 1 + length + 1..];
            }
            None => {
                out.push('<');
                rest = &rest[start + 1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// The place of the `>` that closes an angled value starting at `text`, if it has one: no `<`
/// inside it but those of one level of brackets of its own.
fn closing_angle(text: &str) -> Option<usize> {
    let mut inner = false;
    for (at, character) in text.char_indices() {
        match (character, inner) {
            ('<', false) => inner = true,
            ('>', true) => inner = false,
            ('<', true) => return None,
            ('>', false) => return Some(at),
            _ => {}
        }
    }
    None
}

/// Each number, a sign and a fraction with it, as `#`.
fn numbers(message: &str) -> String {
    let characters: Vec<char> = message.chars().collect();
    let digits = |from: usize| {
        characters[from..]
            .iter()
            .take_while(|character| character.is_ascii_digit())
            .count()
    };
    let mut out = String::new();
    let mut at = 0;
    while at < characters.len() {
        let signed = usize::from(characters[at] == '-');
        let whole = digits(at + signed);
        if whole == 0 {
            out.push(characters[at]);
            at += 1;
            continue;
        }
        at += signed + whole;
        if characters.get(at) == Some(&'.') && digits(at + 1) > 0 {
            at += 1 + digits(at + 1);
        }
        out.push('#');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::steps::{Ending, Trace};

    fn panicked(message: &str, place: &str) -> Failure {
        let (file, line) = place.split_once(':').unwrap();
        Failure {
            message: message.into(),
            at: Some(Place {
                file: file.into(),
                line: line.parse().unwrap(),
                column: 1,
            }),
            steps: None,
            key: None,
        }
    }

    #[test]
    fn a_shape_takes_out_strings_angled_values_and_numbers() {
        assert_eq!(shape("left: 3\nright: -4.25"), "left: #\nright: #");
        assert_eq!(shape(r#"name "al\"ice" and "bob""#), r#"name "…" and "…""#);
        assert_eq!(
            shape("expected: <Some<7>> but was: <None>"),
            "expected: <#> but was: <#>"
        );
        assert_eq!(shape("a < b and c > d"), "a <#> d");
        assert_eq!(shape("a < b"), "a < b");
        assert_eq!(shape("x <a<b<c>>> y"), "x <a<#>> y");
        assert_eq!(shape("an \"open quote"), "an \"open quote");
        assert_eq!(shape("u64 - 1.x 2. -"), "u# - #.x #. -");
        assert_eq!(shape("é1"), "é#");
    }

    #[test]
    fn one_place_or_one_shape_is_one_bug() {
        let here = Bug::of(&panicked("left: 3", "a.rs:1"));
        assert!(here.same(&Bug::of(&panicked("other words", "a.rs:1"))));
        assert!(here.same(&Bug::of(&panicked("left: 9", "b.rs:2"))));
        assert!(!here.same(&Bug::of(&panicked("other words", "b.rs:2"))));
    }

    /// A failure of a stateful test's run that ended as `ending`, saying `message` at `place`.
    fn stepped(message: &str, place: &str, ending: Ending) -> Failure {
        let steps = Trace {
            taken: Vec::new(),
            state: None,
            ending,
        };
        Failure {
            steps: Some(Box::new(Played::Alone(steps))),
            ..panicked(message, place)
        }
    }

    #[test]
    fn a_broken_invariant_is_keyed_on_its_name_and_a_step_s_failure_on_its_own() {
        let broke =
            |name: &str, place| Bug::of(&stepped("sums", place, Ending::Broke(name.into())));
        assert!(broke("sums", "a.rs:1").same(&broke("sums", "b.rs:2")));
        assert!(!broke("sums", "a.rs:1").same(&broke("debts", "a.rs:1")));
        let failed = Bug::of(&stepped("left: 3", "a.rs:1", Ending::Failed));
        assert!(failed.same(&Bug::of(&panicked("left: 9", "c.rs:3"))));
        assert!(!failed.same(&broke("sums", "a.rs:1")));
        assert!(!broke("sums", "a.rs:1").same(&failed));
    }

    /// A failure of steps on threads, keyed on `key`, saying `message`.
    fn threaded(message: &str, key: Option<&str>) -> Failure {
        let interleaving = crate::threads::Interleaving {
            events: Vec::new(),
            first: Vec::new(),
            threads: Vec::new(),
            locks: 0,
            line: None,
            key: key.map(str::to_string),
            on: crate::threads::On::Threads,
        };
        Failure {
            steps: Some(Box::new(Played::Threads(interleaving))),
            ..Failure::said(message)
        }
    }

    #[test]
    fn on_threads_what_went_wrong_keys_the_bug() {
        let deadlock = Bug::of(&threaded(
            "deadlock: thread 1 holds \"a\"",
            Some("deadlock"),
        ));
        let other = Bug::of(&threaded(
            "deadlock: thread 2 holds \"b\" and \"c\"",
            Some("deadlock"),
        ));
        assert!(deadlock.same(&other));
        let broke = Bug::of(&threaded(
            "deadlock: thread 1 holds \"a\"",
            Some("invariant sums"),
        ));
        assert!(!deadlock.same(&broke));
        let failed = Bug::of(&threaded("deadlock: thread 1 holds \"a\"", None));
        assert!(!deadlock.same(&failed));
        assert!(failed.same(&Bug::of(&Failure::said("deadlock: thread 1 holds \"z\""))));
    }

    #[test]
    fn a_keyed_failure_is_its_key_s_bug_whatever_its_shape() {
        let keyed = |message: &str, key: &str| {
            Bug::of(&Failure {
                key: Some(key.into()),
                ..Failure::said(message)
            })
        };
        let short = keyed("said [1] (outcome a)", "follows model M");
        assert!(short.same(&keyed("said [1, 2] (outcome b)", "follows model M")));
        assert!(!short.same(&keyed("said [1] (outcome a)", "follows model N")));
        assert!(!short.same(&Bug::of(&Failure::said("said [1] (outcome a)"))));
        // A run's steps key it before the failure's own key.
        let broke = Failure {
            key: Some("follows model M".into()),
            ..stepped("sums", "a.rs:1", Ending::Broke("sums".into()))
        };
        assert!(Bug::of(&broke).same(&Bug::of(&stepped(
            "sums",
            "b.rs:2",
            Ending::Broke("sums".into())
        ))));
    }

    #[test]
    fn a_returned_failure_is_another_bug_than_a_panic_and_one_by_its_shape() {
        let returned = Bug::of(&Failure::said("TooBig(3)"));
        assert!(!returned.same(&Bug::of(&panicked("TooBig(3)", "a.rs:1"))));
        assert!(!Bug::of(&panicked("TooBig(3)", "a.rs:1")).same(&returned));
        assert!(returned.same(&Bug::of(&Failure::said("TooBig(40)"))));
        assert!(!returned.same(&Bug::of(&Failure::said("TooSmall"))));
    }

    #[test]
    fn a_stuck_try_is_its_own_bug() {
        let stuck = Bug::of(&Failure::stuck(std::time::Duration::from_secs(10)));
        assert!(
            stuck.same(&Bug::of(&Failure::stuck(std::time::Duration::from_secs(
                20
            ))))
        );
        assert!(!stuck.same(&Bug::of(&Failure::said("TooBig(3)"))));
        assert!(!stuck.same(&Bug::of(&panicked("left: 3", "a.rs:1"))));
    }
}
