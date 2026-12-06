//! [`Typed`], the choices a try drew as the shrinker sees them: each with its bound, where each
//! draw's span starts and ends, and, where a draw found an edge, the other ways to draw the same
//! values, so a counterexample is ordered by its values, not by how they were found.

use std::cmp::Ordering;

use proptastic_files::choices::{Choice, Choices};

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
}

impl Typed {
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
/// their own choices (Java's decisions 43 and 80).
// Decision 43 first counts characters past printable ASCII; the Rust edition draws no strings yet,
// so no choice is one.
pub(crate) fn simpler(a: &Typed, b: &Typed) -> bool {
    match shortlex(a.plain(), b.plain()) {
        Ordering::Equal if a.edged() != b.edged() => !a.edged(),
        Ordering::Equal => shortlex(&a.choices, &b.choices) == Ordering::Less,
        by_value => by_value == Ordering::Less,
    }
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
