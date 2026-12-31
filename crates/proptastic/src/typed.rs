//! [`Typed`], the choices a try drew as the shrinker sees them: each with its bound, where each
//! draw's span starts and ends, and, where a draw found an edge, the other ways to draw the same
//! values, so a counterexample is ordered by its values, not by how they were found.

use std::any::TypeId;
use std::cmp::Ordering;

use proptastic_files::choices::{Choice, Choices};

use crate::domains::{CHARACTER_BOUND, EVERYDAY};
use crate::spans::Spans;

/// A try's choices, each with the bound it was drawn under, and what the shrinker knows of them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Typed {
    pub choices: Vec<Choice>,
    pub spans: Spans,
    /// The same values drawn with no edge, each by its domain's plain path; none where none was.
    pub plain: Option<Vec<Choice>>,
    /// The same values, each a plain path drew that is an edge drawn as that edge; none if none.
    pub as_edges: Option<Vec<Choice>>,
    /// Where each whole number that can trade an amount is, and with which others, in order.
    pub amounts: Vec<(usize, Amount)>,
    /// Where each day drawn from its place is, a time on it drawn next, in order.
    pub days: Vec<usize>,
}

/// Which others a whole number drawn from 0 or more trades an amount with: those of its type whose
/// domain has the same most, though their bounds differ (decision 216).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Amount {
    pub of: TypeId,
    /// The key of its domain's most.
    pub most: u128,
}

impl Typed {
    /// Whether an amount can move from the choice at `first` to the one at `next`: they're drawn
    /// under one bound, so mean alike, or are whole numbers that trade.
    pub(crate) fn share_amounts(&self, first: usize, next: usize) -> bool {
        let amount = |at: usize| {
            let found = self.amounts.binary_search_by_key(&at, |&(place, _)| place);
            found.ok().map(|index| self.amounts[index].1)
        };
        self.choices[first].bound == self.choices[next].bound
            || amount(first).is_some_and(|one| amount(next) == Some(one))
    }

    /// Choices whose draws aren't known: no spans and no other forms.
    #[cfg(test)]
    pub(crate) fn bare(choices: Vec<Choice>) -> Self {
        Self {
            choices,
            ..Self::default()
        }
    }

    /// The choices that draw the same values with no edge: these, where no draw found one.
    pub(crate) fn plain(&self) -> &[Choice] {
        self.plain.as_deref().unwrap_or(&self.choices)
    }

    /// Whether a draw found an edge its domain's plain path also draws.
    pub(crate) fn edged(&self) -> bool {
        self.plain.is_some()
    }

    /// The choices as the files keep them.
    pub(crate) fn kept(&self) -> Choices {
        Choices::from(self.choices.clone())
    }
}

/// Whether `a` is simpler than `b`: ordered by their plain choices, so the smallest value wins
/// however it was found; between the same values drawn two ways, the one with no edge, then by
/// their own choices (Java's decisions 43 and 80). Each is ordered by its characters past
/// printable ASCII first, the fewer the simpler, then shortlex: so `"aaaaaa"` is simpler than
/// `"aa😀"`, though it takes more choices (decision 43).
pub(crate) fn simpler(a: &Typed, b: &Typed) -> bool {
    match order(a.plain(), b.plain()) {
        Ordering::Equal if a.edged() != b.edged() => !a.edged(),
        Ordering::Equal => order(&a.choices, &b.choices) == Ordering::Less,
        by_value => by_value == Ordering::Less,
    }
}

/// Fewer characters past printable ASCII, then shortlex.
fn order(a: &[Choice], b: &[Choice]) -> Ordering {
    unusual(a).cmp(&unusual(b)).then_with(|| shortlex(a, b))
}

/// Whether `choice` is a character past printable ASCII, as strings draw them: a character's
/// choice is known by its bound, and its value is its place in strings' order.
pub(crate) fn is_unusual(choice: &Choice) -> bool {
    choice.bound == CHARACTER_BOUND && choice.value >= EVERYDAY
}

/// How many of `choices` are characters past printable ASCII.
fn unusual(choices: &[Choice]) -> usize {
    choices.iter().filter(|choice| is_unusual(choice)).count()
}

/// Fewer choices first, then the lower value at the first place they differ.
pub(crate) fn shortlex(a: &[Choice], b: &[Choice]) -> Ordering {
    let values = |choices: &[Choice]| {
        choices
            .iter()
            .map(|choice| choice.value)
            .collect::<Vec<_>>()
    };
    a.len()
        .cmp(&b.len())
        .then_with(|| values(a).cmp(&values(b)))
}

/// The choices from `from` up to `to` drew what `other` draws another way.
#[derive(Debug, Clone)]
pub(crate) struct Form {
    from: usize,
    to: usize,
    other: Vec<Choice>,
}

/// The forms a try's draws said, in order and apart: each said replaces any inside it, as an edge
/// drawn inside another is the outer one's to say.
#[derive(Debug, Clone, Default)]
pub(crate) struct Forms(Vec<Form>);

impl Forms {
    /// Says that the choices from `from` up to `to` drew what `other` draws another way.
    pub(crate) fn said(&mut self, from: usize, to: usize, other: Vec<Choice>) {
        self.0.retain(|inner| inner.from < from);
        self.0.push(Form { from, to, other });
    }

    /// `drawn`, each form's choices in place of the ones it replaces; none if there are no forms.
    pub(crate) fn replaced(&self, drawn: &[Choice]) -> Option<Vec<Choice>> {
        if self.0.is_empty() {
            return None;
        }
        let mut out = Vec::new();
        let mut at = 0;
        for form in &self.0 {
            out.extend_from_slice(&drawn[at..form.from]);
            out.extend_from_slice(&form.other);
            at = form.to;
        }
        out.extend_from_slice(&drawn[at..]);
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Choices from `values`, each under `bound`.
    fn under(bound: u64, values: &[u64]) -> Vec<Choice> {
        values
            .iter()
            .map(|&value| Choice { value, bound })
            .collect()
    }

    #[test]
    fn fewer_choices_are_simpler_then_lower_ones() {
        let short = Typed::bare(under(9, &[9]));
        let long = Typed::bare(under(9, &[0, 0]));
        assert!(simpler(&short, &long));
        assert!(!simpler(&long, &short));
        let low = Typed::bare(under(9, &[1, 9]));
        let high = Typed::bare(under(9, &[2, 0]));
        assert!(simpler(&low, &high));
        assert!(!simpler(&high, &low));
        assert!(!simpler(&low, &low.clone()));
    }

    #[test]
    fn fewer_characters_past_printable_ascii_are_simpler_however_many_choices() {
        let character = CHARACTER_BOUND;
        // "aaaaaa" against "aa😀": more choices, but every character an everyday one.
        let everyday = Typed::bare(under(character, &[0; 6]));
        let emoji = Typed::bare(under(character, &[0, 0, 126_464]));
        assert!(simpler(&everyday, &emoji));
        assert!(!simpler(&emoji, &everyday));
        // The last everyday character, `~`, is everyday; the first control isn't.
        let tilde = Typed::bare(under(character, &[EVERYDAY - 1, 0]));
        let control = Typed::bare(under(character, &[EVERYDAY]));
        assert!(simpler(&tilde, &control));
        assert!(is_unusual(&Choice {
            value: EVERYDAY,
            bound: character
        }));
        assert!(!is_unusual(&Choice {
            value: EVERYDAY - 1,
            bound: character
        }));
        // A choice of another bound is no character, however high.
        assert!(!is_unusual(&Choice {
            value: EVERYDAY,
            bound: character - 1
        }));
        let numbers = Typed::bare(under(character - 1, &[500]));
        assert!(simpler(&numbers, &everyday));
    }

    #[test]
    fn between_the_same_values_drawn_two_ways_characters_count_first() {
        let character = CHARACTER_BOUND;
        let edge = Typed {
            plain: Some(under(9, &[1])),
            ..Typed::bare(under(character, &[0, 0, 0]))
        };
        let other = Typed {
            plain: Some(under(9, &[1])),
            ..Typed::bare(under(character, &[200]))
        };
        assert!(simpler(&edge, &other));
        assert!(!simpler(&other, &edge));
    }

    #[test]
    fn an_edge_is_ordered_by_its_plain_choices() {
        // An edge drawn as `7 0`, whose value the plain path draws as `0 9`.
        let edge = Typed {
            plain: Some(under(9, &[0, 9])),
            ..Typed::bare(under(9, &[7, 0]))
        };
        let plain_eight = Typed::bare(under(9, &[0, 8]));
        assert!(simpler(&plain_eight, &edge));
        let plain_nine = Typed::bare(under(9, &[0, 9]));
        assert!(simpler(&plain_nine, &edge), "no edge is simpler");
        assert!(!simpler(&edge, &plain_nine));
        let higher = Typed::bare(under(9, &[1, 0]));
        assert!(simpler(&edge, &higher));
        assert_eq!((edge.plain(), edge.edged()), (&under(9, &[0, 9])[..], true));
        assert_eq!(higher.plain(), &under(9, &[1, 0])[..]);
        assert!(!higher.edged());
    }

    #[test]
    fn no_edge_is_simpler_even_when_the_edge_s_own_choices_are_lower() {
        let edge = Typed {
            plain: Some(under(9, &[5])),
            ..Typed::bare(under(9, &[1]))
        };
        let plain = Typed::bare(under(9, &[5]));
        assert!(simpler(&plain, &edge));
        assert!(!simpler(&edge, &plain));
    }

    #[test]
    fn between_two_edges_of_one_value_shortlex_decides() {
        let first = Typed {
            plain: Some(under(9, &[5])),
            ..Typed::bare(under(9, &[7, 0]))
        };
        let second = Typed {
            plain: Some(under(9, &[5])),
            ..Typed::bare(under(9, &[7, 1]))
        };
        assert!(simpler(&first, &second));
        assert!(!simpler(&second, &first));
    }

    #[test]
    fn forms_replace_the_choices_they_drew_the_outer_one_winning() {
        let drawn = under(9, &[1, 2, 3, 4, 5]);
        let mut forms = Forms::default();
        assert_eq!(forms.replaced(&drawn), None);
        forms.said(2, 3, under(1, &[0, 0]));
        assert_eq!(
            forms.replaced(&drawn),
            Some(
                under(9, &[1, 2])
                    .into_iter()
                    .chain(under(1, &[0, 0]))
                    .chain(under(9, &[4, 5]))
                    .collect()
            )
        );
        forms.said(1, 4, under(1, &[1]));
        let outer: Vec<Choice> = under(9, &[1])
            .into_iter()
            .chain(under(1, &[1]))
            .chain(under(9, &[5]))
            .collect();
        assert_eq!(forms.replaced(&drawn), Some(outer));
    }

    #[test]
    fn forms_apart_are_each_kept_and_one_from_the_same_place_replaces_the_other() {
        let drawn = under(9, &[1, 2, 3, 4]);
        let mut forms = Forms::default();
        forms.said(0, 1, under(1, &[0]));
        forms.said(2, 3, under(1, &[1]));
        let apart = [
            under(1, &[0]),
            under(9, &[2]),
            under(1, &[1]),
            under(9, &[4]),
        ]
        .concat();
        assert_eq!(forms.replaced(&drawn), Some(apart));
        forms.said(2, 4, under(1, &[0, 0]));
        let replaced = [under(1, &[0]), under(9, &[2]), under(1, &[0, 0])].concat();
        assert_eq!(forms.replaced(&drawn), Some(replaced));
    }

    #[test]
    fn choices_are_kept_as_the_files_write_them() {
        assert_eq!(Typed::bare(under(9, &[3, 0])).kept().text(), "3/9 0/9");
    }
}
