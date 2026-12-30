use std::cell::Cell;
use std::collections::HashSet;
use std::fmt::Debug;

use proptastic_files::choices::Choices;

use super::*;
use crate::attempt::{CheckResult, Failure};
use crate::checker::{Synchronous, now};
use crate::{IntoDomain, at_least, booleans, domain, integers, lists, strings};

/// What shrinking a failure left, with the input drawn again from its choices.
struct Seen<T> {
    value: Option<T>,
    choices: Choices,
    failure: Failure,
    /// How the input failed as it was found.
    original: Failure,
    steps: u64,
    shrunk: bool,
    flaky: bool,
}

/// The input `choices` drew, failing with `failure`, as a random try found it, then replayed and
/// shrunk when `shrinking`.
fn shrinks<T, R: CheckResult>(
    failure: Failure,
    choices: &Choices,
    shrinking: bool,
    domain: &impl Domain<T>,
    check: &mut impl FnMut(T) -> R,
) -> Seen<T> {
    let found = Found {
        choices: choices.clone(),
        seed: 1,
        tries: 1,
        discarded: 0,
        from_corpus: false,
        corpus: true,
        saved: false,
        failure: failure.clone(),
        shrink_steps: 0,
        shrunk: false,
        flaky: false,
        searched: false,
        replayed: false,
        saved_under: None,
    };
    let found = now(shrunk(
        found,
        (shrinking, Some(&|what: &str| health::warn(what))),
        domain,
        &mut Synchronous(check),
    ));
    Seen {
        value: crate::attempt::caught(|| Source::replay(&found.choices).draw(domain)).ok(),
        choices: found.choices,
        failure: found.failure,
        original: failure,
        steps: found.shrink_steps,
        shrunk: found.shrunk,
        flaky: found.flaky,
    }
}

/// How `check` fails on what `choices`, written as the files write them, draw from `domain`.
fn failing<T, R: CheckResult>(
    domain: &impl Domain<T>,
    choices: &Choices,
    check: &mut impl FnMut(T) -> R,
) -> Failure {
    match now(tried(
        &mut Source::replay(choices),
        domain,
        &mut Synchronous(check),
    )) {
        Outcome::Failed(failure) => failure,
        other => panic!("{choices} must fail, not {other:?}"),
    }
}

/// What `choices` shrink to under `domain`, for a check that fails where `fails` says, as one
/// assertion, so every failure is the same bug.
fn shrunk_from<T: Debug, D: IntoDomain<T>>(
    domain: D,
    choices: &str,
    fails: impl Fn(&T) -> bool,
) -> Seen<T> {
    let domain = domain.into_domain();
    let mut check = |value: T| assert!(!fails(&value), "fails on {value:?}");
    let choices = Choices::parse(choices).unwrap();
    let failure = failing(&domain, &choices, &mut check);
    shrinks(failure, &choices, true, &domain, &mut check)
}

/// What the first failing try of a few seeds shrinks to under `domain`.
fn shrunk_at_random<T: Debug, D: IntoDomain<T>>(domain: D, fails: impl Fn(&T) -> bool) -> T {
    shrunk_at_random_from(0, domain, fails)
}

/// What the first failing try of the seeds from `first` on shrinks to under `domain`.
fn shrunk_at_random_from<T: Debug, D: IntoDomain<T>>(
    first: u64,
    domain: D,
    fails: impl Fn(&T) -> bool,
) -> T {
    let domain = domain.into_domain();
    let mut check = |value: T| assert!(!fails(&value), "fails on {value:?}");
    for seed in first..first + 10_000 {
        let mut source = Source::random(seed);
        let outcome = now(tried(&mut source, &domain, &mut Synchronous(&mut check)));
        if let Outcome::Failed(failure) = outcome {
            let found = shrinks(failure, &source.choices(), true, &domain, &mut check);
            return found.value.unwrap();
        }
    }
    panic!("no try failed");
}

/// Holds what twenty failing tries, found from seeds far apart, shrink to against `expected`.
fn from_twenty_seeds<T: Debug + PartialEq, D>(domain: &D, fails: impl Fn(&T) -> bool, expected: &T)
where
    for<'d> &'d D: IntoDomain<T>,
{
    for at in 0..20 {
        let found = shrunk_at_random_from(at * 10_000, domain, &fails);
        assert_eq!(&found, expected, "from seed {}", at * 10_000);
    }
}

#[test]
fn a_list_shrinks_to_the_smallest_that_fails() {
    let numbers = lists(integers::<i32>());
    assert_eq!(
        shrunk_at_random(&numbers, |list| list.len() >= 3),
        [0, 0, 0]
    );
    let big = |list: &Vec<i32>| list.iter().any(|&n| n >= 10);
    assert_eq!(shrunk_at_random(&numbers, big), [10]);
    let sorted = |list: &Vec<i32>| list.windows(2).all(|pair| pair[0] <= pair[1]);
    assert_eq!(shrunk_at_random(&numbers, |list| !sorted(list)), [1, 0]);
}

#[test]
fn integers_shrink_to_the_boundary() {
    assert_eq!(shrunk_at_random(integers::<i64>(), |&n| n > 1000), 1001);
    assert_eq!(shrunk_at_random(integers::<i64>(), |&n| n < -50), -51);
    assert_eq!(shrunk_at_random(integers::<u8>(), |&n| n >= 200), 200);
    let found = shrunk_from(integers::<u32>(), "4000000000", |&n| n > 7);
    assert_eq!(found.value, Some(8));
    assert_eq!(found.choices.text(), "8/4294967295");
}

#[test]
fn both_parts_of_a_tuple_shrink() {
    let pairs = (integers::<u32>(), integers::<u32>());
    let found = shrunk_at_random(pairs, |&(a, b)| a > 10 && b > 20);
    assert_eq!(found, (11, 21));
}

#[test]
fn two_equal_choices_shrink_together() {
    let pairs = (integers::<u32>(), integers::<u32>());
    let found = shrunk_from(pairs, "900 900", |&(a, b)| a == b && a >= 7);
    assert_eq!(found.value, Some((7, 7)));
}

#[test]
fn a_later_lower_choice_swaps_ahead() {
    let pairs = (integers::<u8>(), integers::<u8>());
    let found = shrunk_from(pairs, "1 0", |&(a, b)| a + b == 1);
    assert_eq!(found.value, Some((0, 1)));
}

#[test]
fn a_filtered_value_shrinks_past_the_values_it_rejects() {
    let even = integers::<u32>().filter(|n| n % 2 == 0);
    let found = shrunk_from(&even, "300", |&n| n >= 100);
    assert_eq!(found.value, Some(100));
    assert_eq!(shrunk_at_random(&even, |&n| n >= 100), 100);
}

#[test]
fn a_flat_map_shrinks_what_it_picks_and_what_that_draws() {
    let rows = integers::<usize>()
        .at_most(9)
        .flat_map(|n| lists(integers::<u32>()).of_size(n));
    let fails = |row: &Vec<u32>| row.len() >= 2 && row.iter().any(|&n| n >= 5);
    assert_eq!(shrunk_at_random(rows, fails), [0, 5]);
}

#[test]
fn a_picked_size_shrinks_with_its_items() {
    let rows = integers::<usize>()
        .at_most(9)
        .flat_map(|n| lists(integers::<u32>()).of_size(n));
    let fails = |row: &Vec<u32>| row.len() >= 2 && row.iter().any(|&n| n >= 5);
    from_twenty_seeds(&rows, fails, &vec![0, 5]);
}

#[test]
fn a_picked_size_may_pick_no_list() {
    // A size under 4 draws no list, so the list the pass was in is gone.
    let rows = integers::<usize>().at_most(9).flat_map(|n| {
        let of_four_on = lists(integers::<u32>()).of_size(n.max(4));
        let sevens = integers::<u32>().at_least(7).at_most(7);
        domain(move |source: &mut Source| match n {
            0..4 => vec![source.draw(&sevens); 2],
            _ => source.draw(&of_four_on),
        })
    });
    from_twenty_seeds(
        &rows,
        |row: &Vec<u32>| row.iter().any(|&n| n >= 5),
        &vec![7, 7],
    );
}

#[test]
fn a_sum_of_many_items_gathers_into_the_fewest_full_ones() {
    let items = lists(integers::<u32>().at_most(1000));
    let fails = |items: &Vec<u32>| items.iter().sum::<u32>() >= 15_000;
    from_twenty_seeds(&items, fails, &vec![1000; 15]);
}

#[test]
fn the_rest_of_a_sum_goes_in_the_last_item() {
    let cents = || integers::<u32>().at_most(1000);
    let fails = |items: &Vec<u32>| items.iter().sum::<u32>() >= 1500;
    from_twenty_seeds(&lists(cents()), fails, &vec![500, 1000]);
    let pairs = (cents(), cents()).into_domain();
    from_twenty_seeds(&pairs, |&(a, b): &(u32, u32)| a + b > 900, &(0, 901));
}

#[test]
fn a_list_whose_order_doesn_t_matter_shrinks_sorted() {
    let numbers = lists(integers::<u32>().at_most(1000));
    let different = |items: &Vec<u32>| items.iter().collect::<HashSet<_>>().len() >= 20;
    from_twenty_seeds(&numbers, different, &(0..20).collect());
}

#[test]
fn items_of_several_choices_shrink_sorted_whole() {
    let lines = || lists((integers::<u32>().at_most(9), booleans()).into_domain());
    let expected = vec![(3, true), (5, false), (8, true)];
    let wanted = expected.clone();
    let fails = move |order: &Vec<(u32, bool)>| wanted.iter().all(|line| order.contains(line));
    from_twenty_seeds(&lines(), &fails, &expected);
    // The first two items of a list of at least two have no flag.
    from_twenty_seeds(&lines().of_size(at_least(2)), &fails, &expected);
}

#[test]
fn fields_shrink_sorted_whole() {
    let routes = (strings(), strings()).into_domain();
    let differ = |(from, to): &(String, String)| from != to;
    from_twenty_seeds(&routes, differ, &(String::new(), "a".to_string()));
}

#[test]
fn a_list_whose_order_matters_keeps_what_fails() {
    let numbers = lists(integers::<u32>().at_most(1000));
    let falls = |items: &Vec<u32>| items.windows(2).any(|pair| pair[0] >= pair[1] + 10);
    from_twenty_seeds(&numbers, falls, &vec![10, 0]);
}

#[test]
fn a_long_text_shrinks_to_everyday_characters() {
    from_twenty_seeds(&strings(), |text: &String| text.len() > 30, &"a".repeat(31));
}

#[test]
fn a_sum_gathers_into_the_fewest_full_items() {
    let items = lists(integers::<u32>().at_most(1000));
    let found = shrunk_at_random(items, |items| items.iter().sum::<u32>() >= 3000);
    assert_eq!(found, [1000, 1000, 1000]);
}

#[test]
fn a_wide_value_shrinks_as_one_number() {
    let past = (1_u128 << 64) + 5;
    assert_eq!(
        shrunk_at_random(integers::<u128>(), |&n| n > past),
        past + 1
    );
    let below = -(1_i128 << 70);
    assert_eq!(
        shrunk_at_random(integers::<i128>(), |&n| n < below),
        below - 1
    );
}

#[test]
fn an_edge_shrinks_among_the_edges_then_to_any_value() {
    let years = || {
        integers::<i32>()
            .at_least(0)
            .at_most(3000)
            .edges([1900, 2000, 2100])
    };
    // 2000, found as an edge, shrinks to the least plain value that fails.
    let found = shrunk_from(years(), "7 1", |&year| year >= 1950);
    assert_eq!(found.value, Some(1950));
    // 2100, found plainly, fails only where an edge is: it shrinks among the edges, to 1900, and
    // is kept plainly drawn, as no edge is simpler.
    let found = shrunk_from(years(), "0 2100", |&year| year == 1900 || year == 2100);
    assert_eq!(found.value, Some(1900));
    assert_eq!(found.choices.text(), "0/7 1900/3000");
}

#[test]
fn shrinking_counts_its_steps() {
    let found = shrunk_from(integers::<u32>(), "8", |&n| n >= 3);
    // 8 to 4, then to 3.
    assert_eq!((found.value, found.steps), (Some(3), 2));
    assert!(found.shrunk);
    let least = shrunk_from(integers::<u32>(), "3", |&n| n >= 3);
    assert_eq!((least.steps, least.shrunk), (0, true));
}

#[test]
fn a_smaller_input_that_fails_otherwise_isn_t_taken() {
    let numbers = integers::<u32>().into_domain();
    let mut check = |n: u32| {
        assert!(n <= 1000, "too big: {n}");
        assert!(n <= 10, "a different bug");
    };
    let choices = Choices::parse("5000").unwrap();
    let failure = failing(&numbers, &choices, &mut check);
    let found = shrinks(failure, &choices, true, &numbers, &mut check);
    assert_eq!(found.value, Some(1001));
    assert_eq!(found.failure.message, "too big: 1001");
    assert_eq!(found.original.message, "too big: 5000");
}

#[test]
fn with_shrinking_off_the_input_is_as_found() {
    let numbers = integers::<u32>().into_domain();
    let mut check = |n: u32| assert!(n < 3, "{n}");
    let choices = Choices::parse("8/4294967295").unwrap();
    let failure = failing(&numbers, &choices, &mut check);
    let found = shrinks(failure.clone(), &choices, false, &numbers, &mut check);
    assert_eq!((found.value, found.choices), (Some(8), choices));
    assert_eq!((found.failure, found.original), (failure.clone(), failure));
    assert_eq!((found.steps, found.shrunk, found.flaky), (0, false, false));
}

#[test]
fn an_input_that_passes_when_it_runs_again_is_flaky_and_not_shrunk() {
    let numbers = integers::<u32>().into_domain();
    let calls = Cell::new(0);
    let mut check = |_: u32| calls.set(calls.get() + 1);
    let choices = Choices::parse("8").unwrap();
    let failure = Failure::said("once");
    let found = shrinks(failure.clone(), &choices, true, &numbers, &mut check);
    assert_eq!(calls.get(), 1);
    assert_eq!((found.value, found.failure), (Some(8), failure));
    assert_eq!((found.steps, found.shrunk, found.flaky), (0, false, true));
}

/// How many times the shrink of 9, failing from 5 up, checks 5, the last time as the shrunk input
/// runs again.
fn fives_checked() -> usize {
    let numbers = integers::<u32>().into_domain();
    let fives = Cell::new(0);
    let mut check = |n: u32| {
        fives.set(fives.get() + usize::from(n == 5));
        assert!(n < 5, "{n}");
    };
    let choices = Choices::parse("9").unwrap();
    let failure = failing(&numbers, &choices, &mut check);
    assert_eq!(
        shrinks(failure, &choices, true, &numbers, &mut check).value,
        Some(5)
    );
    fives.get()
}

#[test]
fn a_shrunk_input_that_doesn_t_fail_again_is_dropped_for_the_one_found() {
    let numbers = integers::<u32>().into_domain();
    let last = fives_checked();
    let fives = Cell::new(0);
    // As before, but 5 passes the last time it's checked.
    let mut check = |n: u32| {
        fives.set(fives.get() + usize::from(n == 5));
        assert!(n < 5 || fives.get() == last, "{n}");
    };
    let choices = Choices::parse("9").unwrap();
    let failure = failing(&numbers, &choices, &mut check);
    let found = shrinks(failure, &choices, true, &numbers, &mut check);
    assert_eq!(fives.get(), last);
    assert_eq!((found.value, found.choices.text()), (Some(9), "9"));
    assert_eq!((found.steps, found.shrunk, found.flaky), (0, false, false));
}

#[test]
fn a_replay_that_fails_otherwise_shrinks_from_the_input_found() {
    let numbers = integers::<u32>().into_domain();
    let calls = Cell::new(0);
    // The replay fails another way; every run after it fails as the try did, from 3 up.
    let mut check = |n: u32| {
        calls.set(calls.get() + 1);
        assert!(calls.get() != 2, "another way");
        assert!(n < 3, "{n}");
    };
    let choices = Choices::parse("9").unwrap();
    let failure = failing(&numbers, &choices, &mut check);
    let found = shrinks(failure, &choices, true, &numbers, &mut check);
    assert_eq!((found.value, found.shrunk), (Some(3), true));
}

#[test]
fn a_shrunk_input_that_fails_otherwise_when_it_runs_again_is_dropped_for_the_one_found() {
    let numbers = integers::<u32>().into_domain();
    let last = fives_checked();
    let fives = Cell::new(0);
    // As before, but 5 fails another way the last time it's checked.
    let mut check = |n: u32| {
        fives.set(fives.get() + usize::from(n == 5));
        assert!(fives.get() != last, "another way");
        assert!(n < 5, "{n}");
    };
    let choices = Choices::parse("9").unwrap();
    let failure = failing(&numbers, &choices, &mut check);
    let found = shrinks(failure, &choices, true, &numbers, &mut check);
    assert_eq!(
        (found.value, found.failure.message.as_str()),
        (Some(9), "9")
    );
    assert!(!found.shrunk);
}

/// Decision 160: while shrinking, the 10th candidate is run again, and one that does something
/// else the second time is warned of, once, naming what it did each time.
#[test]
fn a_candidate_that_does_something_else_again_is_warned_of_once() {
    let _ = health::warned();
    let calls = Cell::new(0);
    // Fails on the first two calls, the try and its replay, then on every other call.
    let mut check = |n: u64| {
        calls.set(calls.get() + 1);
        assert!(
            n < 10 || (calls.get() > 2 && calls.get() % 2 == 1),
            "{n} is too big"
        );
    };
    let domain = integers::<u64>().into_domain();
    let choices = Choices::parse("2000").unwrap();
    let failure = failing(&domain, &choices, &mut check);
    calls.set(0);
    shrinks(failure, &choices, true, &domain, &mut check);
    let warned = health::warned();
    assert_eq!(warned.len(), 1, "{warned:?}");
    assert_eq!(
        warned,
        ["a candidate while shrinking passed, then failed when run again from the same choices"]
    );
}

/// A candidate that fails another way when run again says so.
#[test]
fn a_candidate_that_fails_another_way_again_says_so() {
    let _ = health::warned();
    let calls = Cell::new(0);
    let mut check = |n: u64| {
        calls.set(calls.get() + 1);
        if n >= 10 {
            assert!(calls.get() <= 2 || calls.get() % 2 == 1, "{n} is too big");
            panic!("another bug");
        }
    };
    let domain = integers::<u64>().into_domain();
    let choices = Choices::parse("2000").unwrap();
    let failure = failing(&domain, &choices, &mut check);
    calls.set(0);
    shrinks(failure, &choices, true, &domain, &mut check);
    let warned = health::warned();
    assert_eq!(warned.len(), 1, "{warned:?}");
    assert!(
        warned[0]
            .contains("a candidate while shrinking failed, then failed otherwise when run again"),
        "{warned:?}"
    );
}

/// A shrink whose candidates do the same each time warns of nothing, and runs again each 10th of
/// its first 100 candidates and no more: 10 checks more than with no runs again.
#[test]
fn only_every_10th_of_the_first_100_candidates_is_run_again() {
    let _ = health::warned();
    let domain = lists(integers::<u64>()).into_domain();
    let calls = Cell::new(0);
    let mut check = |values: Vec<u64>| {
        calls.set(calls.get() + 1);
        assert!(values.iter().sum::<u64>() < 20_000, "too much");
    };
    let text: Vec<String> = (0..40).map(|at| format!("1 {}", 900 + at * 7)).collect();
    let choices = Choices::parse(&format!("{} 0", text.join(" "))).unwrap();
    let failure = failing(&domain, &choices, &mut check);
    let calls_shrinking = |again: Option<&dyn Fn(&str)>, check: &mut dyn FnMut(Vec<u64>)| {
        calls.set(0);
        let found = Found {
            choices: choices.clone(),
            seed: 1,
            tries: 1,
            discarded: 0,
            from_corpus: false,
            corpus: true,
            saved: false,
            failure: failure.clone(),
            shrink_steps: 0,
            shrunk: false,
            flaky: false,
            searched: false,
            replayed: false,
            saved_under: None,
        };
        now(shrunk(
            found,
            (true, again),
            &domain,
            &mut Synchronous(check),
        ));
        calls.get()
    };
    let alone = calls_shrinking(None, &mut check);
    assert!(alone > 110, "{alone}");
    let warn = |what: &str| health::warn(what);
    assert_eq!(calls_shrinking(Some(&warn), &mut check), alone + 10);
    assert!(health::warned().is_empty());
}

#[test]
fn shrinking_again_after_draws_are_brought_together_counts_every_run_and_step() {
    // b = a + 1 holds a and b where lowering either alone passes; once they're brought together,
    // c >= a lets c, drawn otherwise so never brought together with them, shrink further.
    let domain = (integers::<i32>(), integers::<i32>(), integers::<u8>()).into_domain();
    let fails = |&(a, b, c): &(i32, i32, u8)| b == a.wrapping_add(1) && i32::from(c) >= a;
    let draw = |source: &mut Source| source.draw_in(crate::spans::Label::Draw, &domain);
    let start = [37, 38, 50].map(|value| {
        (0..=200_u64)
            .find(|&choice| {
                let text = format!("{choice}/{}", u32::MAX);
                Source::replay(&Choices::parse(&text).unwrap()).draw(integers::<i32>()) == value
            })
            .unwrap()
    });
    let text = start
        .map(|choice| format!("{choice}/{}", u32::MAX))
        .join(" ");
    let mut source = Source::spanned(Choices::parse(&text).unwrap().choices());
    draw(&mut source);
    let start = source.drawn();
    let runs = Cell::new(0);
    let mut test = async |candidate: &[Choice]| {
        runs.set(runs.get() + 1);
        let mut source = Source::spanned(candidate);
        let failed = crate::attempt::caught(|| draw(&mut source)).is_ok_and(|value| fails(&value));
        failed.then(|| source.drawn())
    };
    let shrunk = now(shrunk_related(start, &mut test));
    let value = Source::replay(&shrunk.choices.kept()).draw(&domain);
    assert_eq!(value, (0, 1, 0));
    assert_eq!(shrunk.runs, runs.get());
    // Ranked, brought together, then shrunk again: the steps of all three.
    assert_eq!(shrunk.steps, 3);
}

#[test]
fn the_runs_left_are_the_budget_less_those_made() {
    assert_eq!(left(BUDGET, 0), BUDGET);
    assert_eq!(left(BUDGET, BUDGET - 10), 10);
    assert_eq!(left(BUDGET, BUDGET + 1), 0);
}
