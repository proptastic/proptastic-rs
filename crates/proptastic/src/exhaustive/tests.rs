use super::*;
use crate::{IntoDomain, assume, booleans, elements, integers, lists, optionals, sets};

/// What each sequence `domain` draws from draws, in order, if there are at most `most`.
fn values<T>(domain: impl crate::IntoDomain<T>, most: usize) -> Option<Vec<T>> {
    let domain = domain.into_domain();
    let every = every(&domain, most)?;
    Some(
        every
            .iter()
            .map(|choices| Source::replay(choices).draw(&domain))
            .collect(),
    )
}

#[test]
fn every_value_of_a_small_domain_once_simplest_first() {
    let pairs = values((booleans(), elements(["a", "b", "c"])), MOST).unwrap();
    assert_eq!(
        pairs,
        [
            (false, "a"),
            (false, "b"),
            (false, "c"),
            (true, "a"),
            (true, "b"),
            (true, "c")
        ]
    );
}

#[test]
fn a_bounded_number_is_each_number_in_its_range_from_0_outwards() {
    let numbers = values(-2..=2_i32, MOST).unwrap();
    assert_eq!(numbers, [0, 1, -1, 2, -2]);
    let mut fifty = values(1..=50_u8, MOST).unwrap();
    assert_eq!(fifty[0], 1);
    fifty.sort_unstable();
    assert_eq!(fifty, (1..=50).collect::<Vec<_>>());
}

#[test]
fn an_optional_is_none_then_each_value() {
    let maybe = values(optionals(booleans()), MOST).unwrap();
    assert_eq!(maybe, [None, Some(false), Some(true)]);
}

#[test]
fn each_bound_is_found_as_it_s_drawn() {
    // How many follows the first draw, so the second choice's bound is the first's value.
    let triangle = integers::<u64>()
        .at_most(3)
        .flat_map(|n| integers::<u64>().at_most(n).map(move |m| (n, m)));
    let pairs = values(triangle, MOST).unwrap();
    assert_eq!(pairs.len(), 10);
    assert_eq!(pairs[..3], [(0, 0), (1, 0), (1, 1)]);
}

#[test]
fn the_sequences_are_counted_choice_by_choice() {
    let every = every(&(booleans(), booleans()).into_domain(), MOST).unwrap();
    let texts: Vec<&str> = every.iter().map(Choices::text).collect();
    assert_eq!(texts, ["0/1 0/1", "0/1 1/1", "1/1 0/1", "1/1 1/1"]);
}

#[test]
fn a_domain_with_more_sequences_than_the_most_is_refused() {
    assert!(values(1..=10_u8, 10).is_some());
    assert!(values(1..=10_u8, 9).is_none());
    assert!(every(&integers::<u32>(), MOST).is_none());
    assert!(every(&lists(booleans()), MOST).is_none());
}

/// A random pass counts its domains' values for its hint, so a choice that alone has too many says
/// so on the first draw, and several that do together as soon as one draw has them, never after as
/// many draws as the pass made.
#[test]
fn a_choice_with_too_many_values_is_refused_without_counting_them() {
    let drew = std::rc::Rc::new(std::cell::Cell::new(0));
    let counted = |most: u8| {
        let drew = drew.clone();
        crate::domain(move |source| {
            drew.set(drew.get() + 1);
            source.draw(0..=most)
        })
    };
    assert!(every(&counted(100), 100).is_none());
    assert_eq!(drew.replace(0), 1);
    assert_eq!(every(&counted(99), 100).map(|every| every.len()), Some(100));
    assert_eq!(drew.take(), 100);
    // A list of nothing but its flags: half of `most` of them say there are more.
    assert!(every(&lists(counted(1)), 20).is_none());
    assert_eq!(drew.take(), 55);
}

#[test]
fn a_domain_that_goes_on_growing_is_refused_without_counting_it() {
    // Each sequence two choices longer than the last: past the longest, it isn't small.
    assert!(every(&sets(integers::<u8>()), usize::MAX).is_none());
    let long = lists(booleans()).of_size(LONGEST);
    assert!(every(&long, 2).is_none());
    let longest = lists(integers::<u8>().at_most(0)).of_size(LONGEST);
    assert_eq!(every(&longest, 1).map(|every| every.len()), Some(1));
}

#[test]
fn a_rejected_or_failing_draw_is_still_a_sequence() {
    // Each value a filter rejects is a sequence before the next it draws: a strict one makes a
    // domain too large.
    let odd = integers::<u8>().at_most(3).filter(|n| n % 2 == 1);
    assert!(every(&odd, MOST).is_none());
    let assumed = crate::domain(|source| {
        let n = source.draw(0..=3_u8);
        assume(n != 2);
        assert!(n != 3, "three");
        n
    });
    assert_eq!(super::every(&assumed, MOST).unwrap().len(), 4);
}

#[test]
fn a_pass_of_every_value_counts_the_ways_and_what_it_discarded() {
    assert_eq!(passed("sides", 1, 0), "sides passed the 1 way it draws");
    assert_eq!(passed("sides", 2, 0), "sides passed all 2 ways it draws");
    assert_eq!(
        passed("sides", 24_000, 2_000),
        "sides passed all 24,000 ways it draws · 2,000 discarded"
    );
}

#[test]
fn a_random_pass_over_few_values_says_how_to_check_them_all() {
    assert_eq!(
        hint("fees", 100, 40),
        "fees passed 100 tries · this draws 40 ways: .exhaustively() checks them all"
    );
    assert_eq!(
        hint("fees", 1, 1),
        "fees passed 1 try · this draws 1 way: .exhaustively() checks them all"
    );
}
