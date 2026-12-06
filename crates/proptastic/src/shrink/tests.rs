use std::cell::Cell;

use proptastic_files::choices::Choices;

use super::*;
use crate::spans::{Label, Recorder};
use crate::{Domain, IntoDomain, Source, domain, integers, lists};

/// Choices from `values`, each under `bound`.
fn under(bound: u64, values: &[u64]) -> Vec<Choice> {
    values
        .iter()
        .map(|&value| Choice { value, bound })
        .collect()
}

fn values(choices: &[Choice]) -> Vec<u64> {
    choices.iter().map(|choice| choice.value).collect()
}

/// `start` shrunk within `budget` runs, a candidate failing where `fails` says of its values,
/// as it was written: no draw reads it, so it keeps no spans.
fn shrunk_bare(start: Typed, budget: u32, fails: impl Fn(&[u64]) -> bool) -> Shrunk {
    let mut test =
        |candidate: &[Choice]| fails(&values(candidate)).then(|| Typed::bare(candidate.to_vec()));
    shrink(start, &mut test, budget)
}

/// What `start` shrinks to as `domain` draws it, replayed without spans, a candidate failing
/// where `fails` says of its value.
fn drawn_without_spans<T, D: IntoDomain<T>>(
    domain: D,
    start: &str,
    fails: impl Fn(&T) -> bool,
) -> T {
    let domain = domain.into_domain();
    let mut test = |candidate: &[Choice]| {
        let mut source = Source::replay(&Choices::from(candidate.to_vec()));
        let value = source.draw(&domain);
        fails(&value).then(|| Typed::bare(source.choices().choices().to_vec()))
    };
    let mut source = Source::replay(&Choices::parse(start).unwrap());
    source.draw(&domain);
    let start = Typed::bare(source.choices().choices().to_vec());
    let shrunk = shrink(start, &mut test, BUDGET);
    Source::replay(&shrunk.choices.kept()).draw(&domain)
}

#[test]
fn shrinking_stops_when_its_budget_is_spent() {
    let runs = Cell::new(0);
    // No candidate fails, so every pass tries every place.
    let mut test = |_: &[Choice]| {
        runs.set(runs.get() + 1);
        None
    };
    let start = Typed::bare(under(1000, &[900, 900, 900]));
    let shrunk = shrink(start.clone(), &mut test, 0);
    assert_eq!((runs.get(), shrunk.steps), (0, 0));
    assert_eq!(shrunk.choices, start);
    shrink(start, &mut test, 5);
    assert_eq!(runs.get(), 5);
}

#[test]
fn every_kept_candidate_is_a_step() {
    let shrunk = shrunk_bare(Typed::bare(under(9, &[9, 9])), BUDGET, |_| true);
    // Both deleted at once.
    assert_eq!(values(&shrunk.choices.choices), Vec::<u64>::new());
    assert_eq!(shrunk.steps, 1);
}

#[test]
fn a_draw_too_long_to_go_as_a_run_goes_as_its_span() {
    // Ten flags, which go all or none, then a number that fails from 5 up.
    let mut recorder = Recorder::default();
    let span = recorder.open(Label::Element, 0);
    recorder.close(span, 10);
    let mut choices = under(1, &[1; 10]);
    choices.extend(under(9, &[9]));
    let start = Typed {
        spans: recorder.spans(11),
        ..Typed::bare(choices)
    };
    let fails = |values: &[u64]| matches!(values.len(), 1 | 11) && values[values.len() - 1] >= 5;
    let shrunk = shrunk_bare(start, BUDGET, fails);
    assert_eq!(values(&shrunk.choices.choices), [5]);
}

/// Ten equal choices in a span that ends at `end`, failing only while they stay equal and ten.
fn ten_equal(end: usize) -> Vec<u64> {
    let mut recorder = Recorder::default();
    let span = recorder.open(Label::Record, 0);
    recorder.close(span, end);
    let start = Typed {
        spans: recorder.spans(end),
        ..Typed::bare(under(9, &[3; 10]))
    };
    let fails = |values: &[u64]| values.len() == 10 && values.iter().all(|&v| v == values[0]);
    values(&shrunk_bare(start, BUDGET, fails).choices.choices)
}

#[test]
fn a_draw_too_long_to_zero_as_a_run_is_zeroed_as_its_span() {
    assert_eq!(ten_equal(10), [0; 10]);
    // A span past the choices is zeroed as far as they go.
    assert_eq!(ten_equal(12), [0; 10]);
}

#[test]
fn an_item_without_spans_is_its_flag_and_its_choice() {
    let items = lists(integers::<u32>().at_most(1000));
    let start = "1 400 1 400 1 400 1 400 1 400 1 400 1 400 1 400 0";
    let sum = |items: &Vec<u32>| items.iter().sum::<u32>() >= 3000;
    assert_eq!(drawn_without_spans(&items, start, sum), [1000, 1000, 1000]);
}

#[test]
fn an_item_s_flag_is_found_past_choices_that_could_be_nothing_else() {
    // Each item a flag, a choice of bound 0, then its value.
    let items = domain(|source: &mut Source| {
        let mut out = Vec::new();
        while source.flag(0.5) {
            source.choice(0);
            out.push(source.choice(1000));
        }
        out
    });
    let start = "1 0 500 1 0 500 1 0 500 1 0 500 1 0 500 1 0 500 0";
    let sum = |items: &Vec<u64>| items.iter().sum::<u64>() >= 3000;
    assert_eq!(drawn_without_spans(&items, start, sum), [1000, 1000, 1000]);
}

#[test]
fn values_of_a_bound_past_the_largest_signed_one_aren_t_gathered() {
    let items = lists(integers::<u64>());
    let quarter = 1_u64 << 62;
    let wraps = |items: &Vec<u64>| items.iter().fold(0_u64, |sum, &n| sum.wrapping_add(n));
    // Three that sum past the threshold, or two that are the first two with the third added in.
    let fails = |items: &Vec<u64>| {
        (items.len() == 3 && wraps(items) >= (1 << 63) + 10)
            || (items.len() == 2 && items[0] > quarter && items[1] == quarter)
    };
    let start = format!("1 {quarter} 1 {quarter} 1 20 0");
    let shrunk = drawn_without_spans(&items, &start, fails);
    assert_eq!(shrunk.len(), 3, "{shrunk:?}");
}

#[test]
fn a_run_of_full_choices_lowers_as_one_number() {
    let triples = (integers::<u64>(), integers::<u64>(), integers::<u64>());
    let found = drawn_without_spans(triples, "1 0 0", |&(a, b, _)| a > 0 || b > 5);
    assert_eq!(found, (0, 6, 0));
}

#[test]
fn a_wide_value_steps_down_past_what_its_binary_search_skips() {
    // Fails at [1, 0], and below it only at [0, 2^64 - 3], which a binary search misses.
    let near = u64::MAX - 2;
    let fails = |values: &[u64]| values == [1, 0] || values == [0, near];
    let shrunk = shrunk_bare(Typed::bare(under(u64::MAX, &[1, 0])), BUDGET, fails);
    assert_eq!(values(&shrunk.choices.choices), [0, near]);
}

#[test]
fn a_choice_steps_down_past_values_a_filter_rejects() {
    // Fails on the even numbers from 100, and every odd one is rejected: a pass.
    let fails = |values: &[u64]| values.len() == 1 && values[0] >= 100 && values[0] % 2 == 0;
    let shrunk = shrunk_bare(Typed::bare(under(1000, &[300])), BUDGET, fails);
    assert_eq!(values(&shrunk.choices.choices), [100]);
}

#[test]
fn halving_again_finds_a_failure_a_binary_search_passed_by() {
    // Fails at 62 and at 1000, not between: the search stops at 1000, and halving finds 62.
    let fails = |values: &[u64]| values.len() == 1 && matches!(values[0], 62 | 1000);
    let shrunk = shrunk_bare(Typed::bare(under(1000, &[1000])), BUDGET, fails);
    assert_eq!(values(&shrunk.choices.choices), [62]);
}

#[test]
fn choices_of_different_bounds_aren_t_swapped_or_lowered_together() {
    let start = Typed::bare(vec![
        Choice { value: 1, bound: 9 },
        Choice { value: 0, bound: 8 },
    ]);
    let fails = |values: &[u64]| values.len() == 2 && values[0] + values[1] == 1;
    let shrunk = shrunk_bare(start, BUDGET, fails);
    assert_eq!(values(&shrunk.choices.choices), [1, 0]);
    let start = Typed::bare(vec![
        Choice { value: 4, bound: 9 },
        Choice { value: 4, bound: 8 },
    ]);
    let fails = |values: &[u64]| values.len() == 2 && values[0] == values[1] && values[0] > 0;
    let shrunk = shrunk_bare(start, BUDGET, fails);
    assert_eq!(values(&shrunk.choices.choices), [4, 4]);
}

#[test]
fn choices_more_than_eight_apart_aren_t_swapped() {
    let mut start = under(9, &[1]);
    start.extend(under(9, &[0; 9]));
    let fails = |values: &[u64]| values.len() == 10 && values.iter().sum::<u64>() == 1;
    let shrunk = shrunk_bare(Typed::bare(start), BUDGET, fails);
    // Swapped as far as eight on, but no further.
    assert_eq!(
        values(&shrunk.choices.choices),
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 1]
    );
}

#[test]
fn an_edge_is_drawn_plainly_once_the_other_passes_are_stuck() {
    // `7 0` is an edge whose value the plain path draws as `0 9`.
    let edge = Typed {
        plain: Some(under(9, &[0, 9])),
        ..Typed::bare(under(9, &[7, 0]))
    };
    let fails = |values: &[u64]| values == [7, 0] || values == [0, 9];
    let shrunk = shrunk_bare(edge.clone(), BUDGET, fails);
    assert_eq!(values(&shrunk.choices.choices), [0, 9]);
    assert_eq!(shrunk.steps, 1);
    let spent = shrunk_bare(edge, 0, fails);
    assert_eq!(values(&spent.choices.choices), [7, 0]);
}

/// The draw of a domain whose edges are 5, 7 and 9, drawn as `7 0` to `7 2`, and whose plain
/// path draws any digit `n` as `0 n`: each edge knows its plain choices, and each plain value
/// that is an edge knows the edge's.
fn edges_as_values(candidate: &[Choice]) -> Typed {
    let drawn = values(candidate);
    let value = match drawn[..] {
        [7, edge] => [5, 7, 9][edge.min(2) as usize],
        [_, value] => value,
        _ => 0,
    };
    let edge = drawn.first() == Some(&7);
    let as_edge = [5, 7, 9].iter().position(|&each| each == value);
    Typed {
        plain: edge.then(|| under(9, &[0, value])),
        as_edges: as_edge
            .filter(|_| !edge)
            .map(|at| under(9, &[7, at as u64])),
        ..Typed::bare(candidate.to_vec())
    }
}

#[test]
fn a_plain_value_that_is_an_edge_shrinks_among_the_edges() {
    let runs = Cell::new(0);
    // 9 fails however it's drawn, 5 only as an edge.
    let mut test = |candidate: &[Choice]| {
        runs.set(runs.get() + 1);
        let drawn = edges_as_values(candidate);
        let value = drawn.plain().get(1).map(|choice| choice.value);
        let fails = value == Some(9) || (value == Some(5) && drawn.edged());
        (candidate.len() == 2 && fails).then_some(drawn)
    };
    let start = edges_as_values(&under(9, &[0, 9]));
    let shrunk = shrink(start.clone(), &mut test, BUDGET);
    assert_eq!(values(&shrunk.choices.choices), [7, 0]);
    // One step the shrink among the edges kept, and one for taking what it found.
    assert_eq!(shrunk.steps, 2);
    assert!(runs.get() < BUDGET as usize);
    runs.set(0);
    let spent = shrink(start, &mut test, 1);
    assert_eq!(runs.get(), 1);
    assert_eq!(values(&spent.choices.choices), [0, 9]);
}

#[test]
fn edges_that_find_nothing_simpler_are_left() {
    // The value is an edge, but its edge doesn't fail.
    let mut test =
        |candidate: &[Choice]| (values(candidate) == [0, 9]).then(|| edges_as_values(candidate));
    let shrunk = shrink(edges_as_values(&under(9, &[0, 9])), &mut test, BUDGET);
    assert_eq!(values(&shrunk.choices.choices), [0, 9]);
    assert_eq!(shrunk.steps, 0);
    // Its edge fails, but drawn plainly it's no simpler than the value found, so isn't taken.
    let mut test = |candidate: &[Choice]| {
        matches!(values(candidate)[..], [0, 9] | [7, 2]).then(|| edges_as_values(candidate))
    };
    let shrunk = shrink(edges_as_values(&under(9, &[0, 9])), &mut test, BUDGET);
    assert_eq!(values(&shrunk.choices.choices), [0, 9]);
    assert_eq!(shrunk.steps, 0);
}

#[test]
fn a_shrink_from_the_edges_doesn_t_shrink_from_them_again() {
    let edges = Cell::new(0);
    let mut test = |candidate: &[Choice]| {
        let drawn = values(candidate);
        edges.set(edges.get() + usize::from(drawn == [7, 2]));
        matches!(drawn[..], [0, 9] | [7, 2]).then(|| edges_as_values(candidate))
    };
    shrink(edges_as_values(&under(9, &[0, 9])), &mut test, BUDGET);
    assert_eq!(edges.get(), 1);
}

/// A domain over one digit.
struct Digit;

impl Domain<u64> for Digit {
    fn draw(&self, source: &mut Source) -> u64 {
        source.choice(9)
    }
}

#[test]
fn a_candidate_drawing_fewer_choices_ends_a_pass_at_its_end() {
    // Two digits, then a third only when the first is 9: lowering the first drops the third.
    let three = domain(|source: &mut Source| {
        let first = source.draw(Digit);
        let second = source.draw(Digit);
        let third = (first == 9).then(|| source.draw(Digit));
        (first, second, third)
    });
    let found = drawn_without_spans(&three, "9 9 9", |&(_, second, third)| {
        second >= 4 || third.is_some_and(|third| third >= 4)
    });
    assert_eq!(found, (0, 4, None));
}
