use proptastic_files::choices::{Choice, Choices};

use super::*;
use crate::Source;
use crate::domains::Whole;

/// An input of `choices`, `value/bound` each, with no encodings.
fn input(text: &str) -> Input {
    let choices = Choices::parse(text).unwrap();
    let mut source = Source::replay(&choices);
    for choice in choices.choices() {
        source.choice(choice.bound);
    }
    Input::drawn(&source)
}

fn text(input: &Input) -> String {
    input.choices().text().to_string()
}

/// What `change` makes of `from` with `other`, from 400 seeds, as text.
fn made(
    change: fn(&mut Splittable, &Input, &Input) -> Input,
    from: &str,
    other: &str,
) -> Vec<String> {
    let (from, other) = (input(from), input(other));
    (0..400)
        .map(|seed| text(&change(&mut Splittable::new(seed), &from, &other)))
        .collect()
}

const FROM: &str = "1/9 2/9 3/9 4/9 5/9 6/9 7/9 8/9 9/9 0/9 1/9 2/9";
const OTHER: &str = "11/99 12/99 13/99 14/99 15/99 16/99 17/99 18/99 19/99 20/99";

/// The values of a text, as numbers.
fn values(text: &str) -> Vec<u64> {
    Choices::parse(text)
        .unwrap()
        .choices()
        .iter()
        .map(|choice| choice.value)
        .collect()
}

#[test]
fn a_mutated_sequence_keeps_each_choice_within_its_bound() {
    let mut random = Splittable::new(5);
    let from = input("1/1 7/9 0/1 200/255");
    let other = input("1/1 3/9 1/1 2/255 0/1");
    let mut lengths = std::collections::BTreeSet::new();
    for _ in 0..1_000 {
        let mutated = mutated(&mut random, &from, std::slice::from_ref(&other));
        lengths.insert(mutated.len());
        for choice in mutated.choices().choices() {
            assert!(choice.value <= choice.bound, "{choice:?}");
        }
    }
    assert!(lengths.len() > 4, "{lengths:?}");
    let empty = mutated(&mut random, &Input::default(), std::slice::from_ref(&other));
    assert!(!empty.is_empty());
    // With no others, a splice or a copy takes from the input itself.
    let alone = mutated(&mut random, &from, &[]);
    assert!(alone.len() <= 2 * 4 * 4 + 4);
}

#[test]
fn a_deleted_span_is_up_to_8_choices_in_a_row() {
    for (made, seed) in made(|random, from, _| deleted(random, from), FROM, OTHER)
        .iter()
        .zip(0..)
    {
        let (all, left) = (values(FROM), values(made));
        let gone = all.len() - left.len();
        assert!((1..=8).contains(&gone), "{seed}: {made}");
        let at = (0..all.len())
            .find(|&at| all.get(at) != left.get(at))
            .unwrap_or(left.len());
        assert_eq!(all[..at], left[..at]);
        assert_eq!(all[at + gone..], left[at..], "{seed}: {made}");
    }
    let one = made(|random, from, _| deleted(random, from), "4/9", OTHER);
    assert!(one.iter().all(String::is_empty));
}

#[test]
fn a_duplicated_span_follows_itself() {
    let mut spans = std::collections::BTreeSet::new();
    for made in made(|random, from, _| duplicated(random, from), FROM, OTHER) {
        let (all, longer) = (values(FROM), values(&made));
        let span = longer.len() - all.len();
        spans.insert(span);
        let at = (0..all.len())
            .find(|&at| all[at] != longer[at])
            .unwrap_or(all.len());
        // The span ends where the copy starts, so the copy repeats what's just before it.
        let start = (0..=at.min(all.len() - span))
            .rev()
            .find(|&start| longer[start..start + span] == longer[start + span..start + 2 * span])
            .unwrap();
        assert_eq!(all[..start + span], longer[..start + span], "{made}");
        assert_eq!(all[start + span..], longer[start + 2 * span..], "{made}");
    }
    assert_eq!(
        spans.into_iter().collect::<Vec<_>>(),
        (1..=8).collect::<Vec<_>>()
    );
}

#[test]
fn a_splice_is_this_input_to_a_cut_then_the_other_from_there() {
    let mut cuts = std::collections::BTreeSet::new();
    for made in made(spliced, FROM, OTHER) {
        let (from, other, spliced) = (values(FROM), values(OTHER), values(&made));
        let cut = spliced.iter().take_while(|value| **value < 10).count();
        cuts.insert(cut);
        assert_eq!(spliced[..cut], from[..cut]);
        assert_eq!(spliced[cut..], other[cut.min(other.len())..], "{made}");
    }
    assert_eq!(cuts.first(), Some(&0));
    assert_eq!(cuts.last(), Some(&12));
}

#[test]
fn a_copied_span_is_the_other_s_at_the_same_place() {
    let mut spans = std::collections::BTreeSet::new();
    for made in made(copied, FROM, OTHER) {
        let (from, copied) = (values(FROM), values(&made));
        assert_eq!(copied.len(), from.len(), "{made}");
        let theirs: Vec<usize> = (0..copied.len()).filter(|&at| copied[at] >= 10).collect();
        if let (Some(first), Some(last)) = (theirs.first(), theirs.last()) {
            assert_eq!(theirs.len(), last - first + 1, "{made}");
            spans.insert(theirs.len());
            for &at in &theirs {
                assert_eq!(copied[at], 11 + at as u64, "{made}");
            }
        }
        for at in (0..copied.len()).filter(|at| !theirs.contains(at)) {
            assert_eq!(copied[at], from[at], "{made}");
        }
    }
    assert_eq!(
        spans.into_iter().collect::<Vec<_>>(),
        (1..=8).collect::<Vec<_>>()
    );
    // Nothing to copy, or nothing at the place copied from, leaves it as it was.
    assert!(made(copied, "1/9", "").iter().all(|made| made == "1/9"));
    let short = made(copied, "1/9", "11/99 12/99 13/99");
    assert!(short.iter().any(|made| made == "1/9"));
    assert!(short.iter().any(|made| made == "11/99"));
}

#[test]
fn a_changed_choice_is_one_choice_changed_within_its_bound() {
    for made in made(|random, from, _| changed_one(random, from), FROM, OTHER) {
        let (from, changed) = (values(FROM), values(&made));
        let differ = (0..from.len())
            .filter(|&at| from[at] != changed[at])
            .count();
        assert!(differ <= 1, "{made}");
    }
}

#[test]
fn an_empty_input_becomes_the_other() {
    let empty = Input::default();
    let other = input(OTHER);
    assert_eq!(text(&once(&mut Splittable::new(1), &empty, &other)), OTHER);
}

#[test]
fn each_choice_keeps_its_encoding_through_a_change() {
    let whole = Whole::new(0, 255, 0);
    let mut source = Source::replay(&Choices::parse("1/1 0/1").unwrap());
    source.flag(0.5);
    let at = source.mark();
    whole.draw(&mut source);
    source.flag(0.5);
    let from = Input::drawn(&source);
    assert_eq!((from.encoding(0), from.encoding(1)), (None, Some(&whole)));
    let doubled = Input::joined(&[from.slice(0, 2), from.slice(1, 3)]);
    assert_eq!(doubled.encoding(2), Some(&whole));
    assert_eq!(
        doubled.choice(2),
        Choice {
            value: 0,
            bound: 255
        }
    );
    assert_eq!(at, 1);
}
