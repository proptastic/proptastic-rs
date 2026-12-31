use std::cell::Cell;

use proptastic_files::choices::Choices;

use super::*;
use crate::domains::{CHARACTER_BOUND, EVERYDAY, char_at};
use crate::spans::{Label, Recorder};
use crate::{
    Domain, IntoDomain, Source, at_least, at_most, booleans, domain, integers, lists, maps, one_of,
    optionals, strings,
};

/// The smallest failing choices found from `start` within `budget` runs of `test`, as
/// [`super::shrink`] finds them for a test that never waits.
fn shrink(start: Typed, test: &mut impl FnMut(&[Choice]) -> Option<Typed>, budget: u32) -> Shrunk {
    let mut test = async |candidate: &[Choice]| test(candidate);
    crate::checker::now(super::shrink(start, &mut test, budget))
}

/// The same, for a test that says what each candidate drew, passing or failing, as the run's does.
fn shrink_seeing(start: Typed, test: &mut impl FnMut(&[Choice]) -> Ran, budget: u32) -> Shrunk {
    let mut test = Seeing(async |candidate: &[Choice]| test(candidate));
    crate::checker::now(super::shrink(start, &mut test, budget))
}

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
fn a_try_past_the_end_of_the_best_is_no_try() {
    // A pass that took a place from a longer best can name one the best no longer has: that try
    // isn't run, and isn't progress.
    let mut test = async |candidate: &[Choice]| Some(Typed::bare(candidate.to_vec()));
    let mut shrinker = Shrinker {
        test: &mut test,
        budget: 10,
        current: Typed::bare(under(10, &[3])),
        tried: HashSet::new(),
        nested: false,
        runs: 0,
        steps: 0,
    };
    assert!(!crate::checker::now(shrinker.try_at(1, 0)));
    assert_eq!((shrinker.runs, shrinker.steps), (0, 0));
    assert!(crate::checker::now(shrinker.try_at(0, 0)));
}

#[test]
fn an_item_starts_at_its_flag_past_any_choices_of_one_value() {
    // Two items, each a flag, a choice of one value and a number: the second's 4 fits in the
    // first's room, so the second goes whole. Written by hand, so no span says where it starts.
    let of = |value, bound| Choice { value, bound };
    let start = [of(1, 1), of(0, 0), of(5, 9), of(1, 1), of(0, 0), of(4, 9)];
    let mut test = async |candidate: &[Choice]| {
        let sum: u64 = candidate
            .iter()
            .filter(|c| c.bound == 9)
            .map(|c| c.value)
            .sum();
        (sum >= 9).then(|| Typed::bare(candidate.to_vec()))
    };
    let mut shrinker = Shrinker {
        test: &mut test,
        budget: 10,
        current: Typed::bare(start.to_vec()),
        tried: HashSet::new(),
        nested: false,
        runs: 0,
        steps: 0,
    };
    assert!(crate::checker::now(shrinker.gather_each()));
    assert_eq!(values(&shrinker.current.choices), [1, 0, 9]);
}

#[test]
fn a_character_that_drew_no_flag_is_swapped_for_as_without_flags() {
    // A string of a least length draws a character alone: `€`, three bytes, is three `a`s.
    let euro = (EVERYDAY..).find(|&value| char_at(value) == '€').unwrap();
    let mut test = async |candidate: &[Choice]| {
        (candidate.len() == 3).then(|| Typed::bare(candidate.to_vec()))
    };
    let mut shrinker = Shrinker {
        test: &mut test,
        budget: 10,
        current: Typed::bare(under(CHARACTER_BOUND, &[euro])),
        tried: HashSet::new(),
        nested: false,
        runs: 0,
        steps: 0,
    };
    assert!(crate::checker::now(shrinker.everyday_each()));
    assert_eq!(shrinker.current.choices, under(CHARACTER_BOUND, &[0, 0, 0]));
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

/// What two full 64-bit choices, `[1, 0]` being 2^64, shrink to where only `start` and `alone`
/// fail, and every candidate run.
fn wide_from(start: [u64; 2], alone: [u64; 2]) -> (Vec<u64>, Vec<Vec<u64>>) {
    let mut ran = Vec::new();
    let mut test = |candidate: &[Choice]| {
        ran.push(values(candidate));
        let fails = values(candidate) == start || values(candidate) == alone;
        fails.then(|| Typed::bare(candidate.to_vec()))
    };
    let shrunk = shrink(Typed::bare(under(u64::MAX, &start)), &mut test, BUDGET);
    (values(&shrunk.choices.choices), ran)
}

#[test]
fn the_least_odd_number_is_tried_alone() {
    let (found, ran) = wide_from([1, 3], [0, 1]);
    assert_eq!(found, [0, 1]);
    // Once 1 fails there's nothing odd below it, so no larger odd number is tried.
    assert!(!ran.contains(&vec![0, (3 << 62) + 1]));
}

#[test]
fn halving_a_wide_value_again_keeps_the_sign() {
    // Halfway from 0 to 2^64 + 2 is 2^63 + 1, an odd number; the even one beside it is 2^63, which
    // fails, so the search goes down from there and not up.
    let (found, ran) = wide_from([1, 2], [0, 1 << 63]);
    assert_eq!(found, [0, 1 << 63]);
    assert!(ran.contains(&vec![0, 1 << 62]) && !ran.contains(&vec![0, 3 << 62]));
}

#[test]
fn a_wide_value_steps_down_as_far_as_eight() {
    // From 2^64 + 2, halving never tries 7 or 8 less.
    let eight = u64::MAX - 5;
    assert_eq!(wide_from([1, 2], [0, eight]).0, [0, eight]);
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
fn a_multiple_of_a_sparse_failure_s_step_divides_down_to_the_least() {
    // Fails on every 400th: a binary search from 2800 stops there, and halving reaches 1400 and
    // 700, never 400.
    let fails = |values: &[u64]| values.len() == 1 && values[0] > 0 && values[0] % 400 == 0;
    let shrunk = shrunk_bare(Typed::bare(under(3000, &[2800])), BUDGET, fails);
    assert_eq!(values(&shrunk.choices.choices), [400]);
}

#[test]
fn a_sparse_failure_among_the_lowest_values_is_found_by_trying_each() {
    // Fails at 55 and 2622 alone: no binary search, halving, step down or division from 2622
    // lands on 55.
    let fails = |values: &[u64]| values.len() == 1 && matches!(values[0], 55 | 2622);
    let shrunk = shrunk_bare(Typed::bare(under(3000, &[2622])), BUDGET, fails);
    assert_eq!(values(&shrunk.choices.choices), [55]);
}

#[test]
fn a_choice_divides_by_as_little_as_3() {
    // Fails on every 300th: 900 by 8 to 4 is 112, 128, 150, 180 and 225, and by 3 is 300.
    let fails = |values: &[u64]| values.len() == 1 && values[0] > 0 && values[0] % 300 == 0;
    let shrunk = shrunk_bare(Typed::bare(under(1000, &[900])), BUDGET, fails);
    assert_eq!(values(&shrunk.choices.choices), [300]);
}

#[test]
fn a_sparse_failure_at_63_is_found_by_trying_each() {
    let fails = |values: &[u64]| values.len() == 1 && matches!(values[0], 63 | 2622);
    let shrunk = shrunk_bare(Typed::bare(under(3000, &[2622])), BUDGET, fails);
    assert_eq!(values(&shrunk.choices.choices), [63]);
}

#[test]
fn a_round_after_dividing_only_an_earlier_choice_goes_on() {
    // At 2800 the second choice must be 20 or more; at 400, 0 will do, as 20 does, and nothing
    // between. Dividing the first is the round's only progress, and the next round's lowers the
    // second.
    let fails = |values: &[u64]| match values {
        [2800, second] => *second >= 20,
        [400, second] => *second == 0 || *second >= 20,
        _ => false,
    };
    let shrunk = shrunk_bare(Typed::bare(under(3000, &[2800, 25])), BUDGET, fails);
    assert_eq!(values(&shrunk.choices.choices), [400, 0]);
}

#[test]
fn a_sparse_failure_past_the_lowest_values_and_no_division_away_stays() {
    // What the probes can't promise: 64 is past the values tried from 1, and 2622 isn't 64 times
    // 3 to 8.
    let fails = |values: &[u64]| values.len() == 1 && matches!(values[0], 64 | 2622);
    let shrunk = shrunk_bare(Typed::bare(under(3000, &[2622])), BUDGET, fails);
    assert_eq!(values(&shrunk.choices.choices), [2622]);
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
    assert_eq!(runs.get(), 35);
    runs.set(0);
    let spent = shrink(start, &mut test, 1);
    assert_eq!(runs.get(), 1);
    assert_eq!(values(&spent.choices.choices), [0, 9]);
}

#[test]
fn edges_that_find_nothing_simpler_are_left() {
    // The value is an edge, but its edge doesn't fail, and is tried once.
    let runs = Cell::new(0);
    let mut test = |candidate: &[Choice]| {
        runs.set(runs.get() + 1);
        (values(candidate) == [0, 9]).then(|| edges_as_values(candidate))
    };
    let shrunk = shrink(edges_as_values(&under(9, &[0, 9])), &mut test, BUDGET);
    assert!(runs.get() < 100, "{}", runs.get());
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

/// Every candidate a shrink ran, in order, and what it found.
struct Trace {
    candidates: Vec<Vec<u64>>,
    /// Each candidate's text, its bounds too.
    typed: Vec<String>,
    shrunk: Shrunk,
}

impl Trace {
    /// What the trace comes to: how many it ran, the steps, the choices found, and a hash of
    /// every candidate in order.
    fn summary(&self) -> (usize, u32, String, u64) {
        let text: Vec<String> = self
            .candidates
            .iter()
            .map(|candidate| format!("{candidate:?}"))
            .collect();
        (
            self.candidates.len(),
            self.shrunk.steps,
            self.shrunk.choices.kept().text().to_string(),
            crate::run::fnv1a(&text.join(";")),
        )
    }

    /// The same, the hash of every candidate with its bounds.
    fn typed_summary(&self) -> (usize, u32, String, u64) {
        let (runs, steps, found, _) = self.summary();
        (runs, steps, found, crate::run::fnv1a(&self.typed.join(";")))
    }
}

/// The shrink of what `domain` draws from `start`, as the run shrinks it: each candidate
/// replayed keeping its spans, failing where `fails` says, within `budget` runs.
fn traced<T>(
    domain: &impl Domain<T>,
    start: &str,
    fails: &dyn Fn(&T) -> bool,
    budget: u32,
) -> Trace {
    let draws = |source: &mut Source| source.draw_in(Label::Draw, domain);
    traced_by(&draws, start, fails, budget)
}

/// The same, of all `draws` draws: a property's one draw or more, each in its span.
fn traced_by<T>(
    draws: &dyn Fn(&mut Source) -> T,
    start: &str,
    fails: &dyn Fn(&T) -> bool,
    budget: u32,
) -> Trace {
    let mut source = Source::spanned(Choices::parse(start).unwrap().choices());
    draws(&mut source);
    followed(draws, source.drawn(), fails, (budget, true))
}

/// The shrink of `start`, all `draws` draws, failing where `fails` says, within a budget: by a
/// test that says what a passing candidate drew, as the run's does, where `seeing`, else by one
/// that says only which failed. A draw a filter rejected passes, having drawn what it did.
fn followed<T>(
    draws: &dyn Fn(&mut Source) -> T,
    start: Typed,
    fails: &dyn Fn(&T) -> bool,
    (budget, seeing): (u32, bool),
) -> Trace {
    let mut candidates = Vec::new();
    let mut typed = Vec::new();
    let mut test = |candidate: &[Choice]| {
        candidates.push(values(candidate));
        typed.push(Choices::from(candidate.to_vec()).text().to_string());
        let mut source = Source::spanned(candidate);
        let failed = crate::attempt::caught(|| draws(&mut source)).is_ok_and(|value| fails(&value));
        Ran {
            drawn: Some(source.drawn()),
            failed,
        }
    };
    let shrunk = if seeing {
        shrink_seeing(start, &mut test, budget)
    } else {
        let mut failing = |candidate: &[Choice]| {
            let ran = test(candidate);
            ran.drawn.filter(|_| ran.failed)
        };
        shrink(start, &mut failing, budget)
    };
    Trace {
        candidates,
        typed,
        shrunk,
    }
}

/// A shrink a trace follows: the trace it makes within a budget.
type Scenario = Box<dyn Fn(u32) -> Trace>;

/// The shrink of what `domain` draws from `start`, failing where `fails` says.
fn scenario<T, D: Domain<T> + 'static>(
    domain: D,
    start: impl Into<String>,
    fails: impl Fn(&T) -> bool + 'static,
) -> Scenario {
    let start = start.into();
    Box::new(move |budget| traced(&domain, &start, &fails, budget))
}

/// The shrinks the traces follow, between them every pass.
fn scenarios() -> Vec<Scenario> {
    let digits = || integers::<u32>().at_most(1000);
    let three = || (digits(), digits(), digits()).into_domain();
    let years = || {
        integers::<i32>()
            .at_least(0)
            .at_most(3000)
            .edges([1900, 2000, 2100])
    };
    let wide = (integers::<u64>(), integers::<u64>(), integers::<u64>()).into_domain();
    let byte = integers::<u8>;
    let rows = lists((
        byte(),
        byte(),
        byte(),
        byte(),
        byte(),
        lists(booleans()).of_size(4),
    ));
    let shortened = domain(|source: &mut Source| {
        let first = source.draw(Digit);
        let second = source.draw(Digit);
        let third = (first == 9).then(|| source.draw(Digit));
        (first, second, third)
    });
    vec![
        scenario(
            lists(digits()),
            "1 700 1 300 1 900 1 800 1 100 1 600 0",
            |items| items.iter().sum::<u32>() >= 3000,
        ),
        scenario(three(), "900 900 3", |&(a, b, c)| a == b && a >= 7 && c < 5),
        scenario(three(), "1 0 0", |&(a, b, c)| a + b + c == 1),
        scenario(years(), "7 1", |&year| year >= 1950),
        scenario(years(), "0 2100", |&year| year == 1900 || year == 2100),
        scenario(digits().filter(|n| n % 2 == 0), "301 300", |&n| n >= 100),
        scenario(wide, "1 7 0", |&(a, b, _)| a > 0 || b > 5),
        scenario(rows, "1 9 9 9 9 9 1 1 1 1 1 9 9 9 9 9 1 1 1 1 0", |rows| {
            rows.len() >= 2
        }),
        scenario(shortened, "9 9 9", |&(_, second, third)| {
            second >= 4 || third.is_some_and(|third| third >= 4)
        }),
    ]
}

#[test]
fn shrinks_follow_their_traces() {
    let summaries: Vec<_> = scenarios()
        .iter()
        .map(|scenario| scenario(BUDGET).summary())
        .collect();
    let sums = "1/1 1000/1000 1/1 1000/1000 1/1 1000/1000 0/1";
    let empty_row = "0/255 0/255 0/255 0/255 0/255 0/1 0/1 0/1 0/1";
    let rows = format!("1/1 {empty_row} 1/1 {empty_row} 0/1");
    let full = u64::MAX;
    let wide = format!("0/{full} 6/{full} 0/{full}");
    assert_eq!(
        summaries,
        [
            (389, 3, sums.into(), 11039900268957389092),
            (79, 8, "7/1000 7/1000 0/1000".into(), 16461161944674827540),
            (8, 1, "0/1000 0/1000 1/1000".into(), 8891674779299946148),
            (110, 4, "0/7 1950/3000".into(), 5595030708849227373),
            (200, 2, "0/7 1900/3000".into(), 11552249947328190652),
            (86, 5, "100/1000".into(), 10569148858687899658),
            (207, 63, wide, 14873826171186353290),
            (223, 4, rows, 17617937892202021800),
            (14, 3, "0/9 4/9".into(), 5342160483644643332),
        ]
    );
}

#[test]
fn each_budget_runs_a_prefix_of_the_whole_shrink_and_no_more() {
    for scenario in scenarios() {
        let whole = scenario(BUDGET).candidates;
        for budget in 0..=whole.len() + 1 {
            let ran = budget.min(whole.len());
            let part = scenario(budget as u32).candidates;
            assert_eq!(part, whole[..ran], "budget {budget}");
        }
    }
}

/// The shrink of the first input `domain` draws from the seeds 0 on that fails where `fails`
/// says, as a random try would find it.
fn found_at_random<T, D: Domain<T> + 'static>(
    domain: D,
    fails: impl Fn(&T) -> bool + 'static,
) -> Scenario {
    let start = (0..1_000)
        .find_map(|seed| {
            let mut source = Source::random(seed);
            let value = source.draw(&domain);
            fails(&value).then(|| source.choices().text().to_string())
        })
        .unwrap();
    scenario(domain, start, fails)
}

/// More shrinks, from inputs found at random, between them reaching each pass in more ways.
fn found_scenarios() -> Vec<Scenario> {
    let byte = integers::<u8>;
    let small = || integers::<u32>().at_most(1000);
    let pairs = || lists((byte(), byte()).into_domain());
    let words = || lists(lists(byte().at_most(25)).of_size(at_most(12)));
    vec![
        found_at_random(pairs(), |pairs| {
            pairs.iter().filter(|(a, b)| a > b).count() >= 2
        }),
        found_at_random(pairs(), |pairs| {
            pairs.iter().map(|&(a, _)| u32::from(a)).sum::<u32>() > 300
        }),
        found_at_random(words(), |words| {
            words.iter().map(Vec::len).sum::<usize>() >= 20
        }),
        found_at_random(words(), |words| {
            words.iter().any(|word| word.len() >= 10 && word[0] > 3)
        }),
        found_at_random(lists(small()), |items| {
            items.len() >= 3 && items[0] == items[2] && items[0] > 3
        }),
        found_at_random(lists(small()), |items| {
            items.windows(2).any(|pair| pair[0] > pair[1] + 100)
        }),
        found_at_random(lists(small()), |items| {
            items.iter().sum::<u32>() >= 2500 && items.len() >= 2
        }),
        found_at_random(maps(byte(), small()), |map| {
            map.values().sum::<u32>() >= 1500
        }),
        found_at_random(lists(optionals(small())), |items| {
            items.iter().flatten().count() >= 3
        }),
        found_at_random(
            lists(one_of((small(), small().map(|n| n + 2000)))),
            |items| items.iter().filter(|&&n| n >= 2000).count() >= 2,
        ),
        found_at_random(lists(small().filter(|n| n % 3 == 0)), |items| {
            items.iter().sum::<u32>() >= 1000
        }),
        found_at_random(
            (integers::<u64>(), integers::<u64>(), integers::<u64>()).into_domain(),
            |&(a, b, c)| a.wrapping_add(b).wrapping_add(c) % 7 == 3 && a > b,
        ),
    ]
}

/// Yet more shrinks from inputs found at random: negative, edged, wide and eight-choice elements.
fn more_found_scenarios() -> Vec<Scenario> {
    let byte = integers::<u8>;
    vec![
        found_at_random(lists(integers::<i64>()), |items| {
            items.iter().any(|&n| n < -1000) && items.len() >= 2
        }),
        found_at_random(
            lists(
                integers::<i32>()
                    .at_least(0)
                    .at_most(3000)
                    .edges([1900, 2000, 2100]),
            ),
            |years| years.iter().filter(|&&year| year % 100 == 0).count() >= 2,
        ),
        found_at_random(lists(integers::<u128>()), |items| {
            items.iter().any(|&n| n > 1 << 70)
        }),
        // Each element a flag and seven choices: eight, as long as a run goes.
        found_at_random(
            lists((byte(), byte(), byte(), byte(), byte(), (byte(), byte())).into_domain()),
            |rows| rows.len() >= 2 && rows[1].0 > 9,
        ),
    ]
}

#[test]
fn shrinks_from_inputs_found_at_random_follow_their_traces() {
    let summaries: Vec<_> = found_scenarios()
        .iter()
        .chain(more_found_scenarios().iter())
        .map(|scenario| scenario(BUDGET).summary())
        .collect();
    held(&summaries, FOUND);
}

#[test]
fn a_round_after_stepping_down_goes_on_from_where_it_stepped() {
    // 300 and 296 fail while the second is 5 or more, 292 whatever it is: stepping down finds 296,
    // then 292, and only then can the next round delete the second.
    let fails = |values: &[u64]| match values {
        [300 | 296, second] => *second >= 5,
        [292, _] | [292] => true,
        _ => false,
    };
    let shrunk = shrunk_bare(Typed::bare(under(1000, &[300, 9])), BUDGET, fails);
    assert_eq!(values(&shrunk.choices.choices), [292]);
}

/// The trace of `start` shrunk as it was written, failing where `fails` says of its values.
fn traced_bare(start: Typed, fails: &dyn Fn(&[u64]) -> bool) -> (usize, u32, String, u64) {
    let mut candidates = Vec::new();
    let mut test = |candidate: &[Choice]| {
        candidates.push(values(candidate));
        fails(&values(candidate)).then(|| Typed::bare(candidate.to_vec()))
    };
    let shrunk = shrink(start, &mut test, BUDGET);
    Trace {
        candidates,
        typed: Vec::new(),
        shrunk,
    }
    .summary()
}

/// A flag, then two values of 400 under `bound`.
fn flag_and_two(bound: u64) -> Vec<Choice> {
    [under(1, &[1]), under(bound, &[400, 400])].concat()
}

/// Whether a flag and two values sum to 800, or one value is 800 alone: so the first item is gathered
/// into the second and deleted, and nothing else gets there.
fn gathered(values: &[u64]) -> bool {
    match values {
        [1, first, second] => first + second >= 800,
        [alone] => *alone >= 800,
        _ => false,
    }
}

/// `count` items of `value`, each its flag and its value up to 1,000, then the flag that ends them.
fn even_items(value: u64, count: usize) -> Vec<Choice> {
    let item = [under(1, &[1]), under(1000, &[value])].concat();
    let mut items: Vec<Choice> = item.iter().cycle().take(2 * count).cloned().collect();
    items.extend(under(1, &[0]));
    items
}

/// A span of `length` choices from 0, labelled `label`, over `choices`.
fn spanned_over(label: Label, length: usize, choices: Vec<Choice>) -> Typed {
    let mut recorder = Recorder::default();
    let span = recorder.open(label, 0);
    recorder.close(span, length);
    Typed {
        spans: recorder.spans(choices.len()),
        ..Typed::bare(choices)
    }
}

/// Shrinks of choices written by hand, between them reaching each pass, and what they come to.
fn hand_written_summaries() -> Vec<(usize, u32, String, u64)> {
    let ten_flags = [under(1, &[1; 10]), under(9, &[9])].concat();
    let ten_equal = |values: &[u64]| values.len() == 10 && values.iter().all(|&v| v == values[0]);
    let sums = |values: &[u64]| {
        values.chunks(2).all(|item| item[0] == 1 || item.len() == 1)
            && values.iter().skip(1).step_by(2).sum::<u64>() >= 3000
    };
    let items = [
        under(1, &[1]),
        under(1000, &[700]),
        under(1, &[1]),
        under(1000, &[900]),
    ]
    .concat()
    .into_iter()
    .cycle()
    .take(16)
    .chain(under(1, &[0]))
    .collect::<Vec<_>>();
    vec![
        traced_bare(spanned_over(Label::Element, 10, ten_flags), &|values| {
            matches!(values.len(), 1 | 11) && values[values.len() - 1] >= 5
        }),
        traced_bare(
            spanned_over(Label::Record, 10, under(9, &[3; 10])),
            &ten_equal,
        ),
        traced_bare(Typed::bare(under(9, &[3; 10])), &ten_equal),
        traced_bare(Typed::bare(items), &sums),
        traced_bare(
            Typed::bare(under(1000, &[300, 9])),
            &|values| match values {
                [300 | 296, second] => *second >= 5,
                [292, _] | [292] => true,
                _ => false,
            },
        ),
        traced_bare(Typed::bare(under(1000, &[1000])), &|values| {
            values.len() == 1 && matches!(values[0], 62 | 1000)
        }),
        traced_bare(Typed::bare(under(u64::MAX, &[1, 0])), &|values| {
            values == [1, 0] || values == [0, u64::MAX - 2]
        }),
        traced_bare(Typed::bare(under(u64::MAX, &[0, 0, 9])), &|values| {
            values.len() == 3 && values[2] >= 4
        }),
        traced_bare(
            spanned_over(
                Label::Element,
                10,
                [under(1, &[1; 10]), under(9, &[5])].concat(),
            ),
            &|values| matches!(values.len(), 1 | 11) && values[values.len() - 1] >= 5,
        ),
    ]
}

/// More shrinks of choices written by hand: where one pass alone makes progress in a round.
fn more_hand_written_summaries() -> Vec<(usize, u32, String, u64)> {
    let sums = |values: &[u64]| {
        values.chunks(2).all(|item| item[0] == 1 || item.len() == 1)
            && values.iter().skip(1).step_by(2).sum::<u64>() >= 3000
    };
    vec![
        traced_bare(Typed::bare(under(9, &[3, 3])), &|values| {
            values.len() == 2 && values[0] == values[1]
        }),
        traced_bare(Typed::bare(even_items(600, 5)), &sums),
        traced_bare(Typed::bare(under(u64::MAX, &[1; 9])), &|values| {
            values.len() == 9 && values.iter().all(|&v| v == values[0])
        }),
        traced_bare(Typed::bare(under(u64::MAX, &[0, 0])), &|values| {
            values.len() == 2
        }),
        traced_bare(Typed::bare(flag_and_two(1000)), &gathered),
        traced_bare(Typed::bare(flag_and_two(i64::MAX as u64)), &gathered),
        traced_bare(
            Typed::bare([under(0, &[0]), under(1000, &[400, 400])].concat()),
            &|values| values.len() == 3 && values[1] + values[2] >= 800,
        ),
        traced_bare(Typed::bare(under(9, &[4, 4])), &|values| {
            values.len() == 2 && values[0] == values[1] && values[0] >= 1
        }),
        traced_bare(Typed::bare(under(9, &[5, 3, 5, 3])), &|values| {
            values.len() == 4
                && values[0] == values[2]
                && values[0] >= 2
                && values[1] + values[3] >= 1
        }),
    ]
}

#[test]
fn shrinks_of_choices_written_by_hand_follow_their_traces() {
    let mut summaries = hand_written_summaries();
    summaries.extend(more_hand_written_summaries());
    held(&summaries, HAND_WRITTEN);
}

/// A test whose input, once its second choice is lowered, draws only its first, as a domain that
/// draws differently on replay might: so the shrinker must look again before it reads a place.
fn truncating(fails_at: &'static [u64]) -> impl FnMut(&[Choice]) -> Option<Typed> {
    move |candidate: &[Choice]| match values(candidate)[..] {
        [5, 9] => Some(Typed::bare(candidate.to_vec())),
        [5, second] if fails_at.contains(&second) => Some(Typed::bare(candidate[..1].to_vec())),
        _ => None,
    }
}

#[test]
fn a_place_a_shorter_input_no_longer_has_is_never_read() {
    // Found by halving (4), halving again (1) and stepping down (5).
    for fails_at in [&[4][..], &[1], &[5]] {
        let mut test = truncating(fails_at);
        let shrunk = shrink(Typed::bare(under(9, &[5, 9])), &mut test, BUDGET);
        assert_eq!(values(&shrunk.choices.choices), [5], "{fails_at:?}");
    }
}

#[test]
fn a_pair_a_shorter_input_no_longer_has_is_never_lowered() {
    let runs = Cell::new(0);
    let mut test = |candidate: &[Choice]| {
        runs.set(runs.get() + 1);
        match values(candidate)[..] {
            [5, 1, 5] => Some(Typed::bare(candidate.to_vec())),
            [2, 1, 2] => Some(Typed::bare(candidate[..2].to_vec())),
            _ => None,
        }
    };
    let shrunk = shrink(Typed::bare(under(9, &[5, 1, 5])), &mut test, BUDGET);
    assert_eq!(values(&shrunk.choices.choices), [2, 1]);
    assert_eq!(runs.get(), 32);
}

/// `summaries` held against `expected`, each a trace's runs, steps, the choices it found and its
/// hash.
fn held(summaries: &[(usize, u32, String, u64)], expected: &[(usize, u32, &str, u64)]) {
    let expected: Vec<(usize, u32, String, u64)> = expected
        .iter()
        .map(|&(runs, steps, choices, hash)| (runs, steps, choices.to_string(), hash))
        .collect();
    assert_eq!(summaries, expected);
}

/// What the shrinks from inputs found at random come to.
const FOUND: &[(usize, u32, &str, u64)] = &[
    (
        137,
        18,
        "1/1 1/255 0/255 1/1 1/255 0/255 0/1",
        7327547483185521101,
    ),
    (
        284,
        9,
        "1/1 98/255 0/255 1/1 203/255 0/255 0/1",
        13010409390364499529,
    ),
    (
        1060,
        56,
        "1/1 1/1 0/25 1/1 0/25 1/1 0/25 1/1 0/25 1/1 0/25 1/1 0/25 1/1 0/25 1/1 0/25 0/1 1/1 1/1 0/25 1/1 0/25 1/1 0/25 1/1 0/25 1/1 0/25 1/1 0/25 1/1 0/25 1/1 0/25 1/1 0/25 1/1 0/25 1/1 0/25 1/1 0/25 0/1",
        7729897153254362873,
    ),
    (
        596,
        34,
        "1/1 1/1 4/25 1/1 0/25 1/1 0/25 1/1 0/25 1/1 0/25 1/1 0/25 1/1 0/25 1/1 0/25 1/1 0/25 1/1 0/25 0/1 0/1",
        2006494671410390957,
    ),
    (
        171,
        14,
        "1/1 4/1000 1/1 0/1000 1/1 4/1000 0/1",
        8981090111820778851,
    ),
    (124, 9, "1/1 101/1000 1/1 0/1000 0/1", 413918713413606487),
    (
        433,
        10,
        "1/1 500/1000 1/1 1000/1000 1/1 1000/1000 0/1",
        12518538661098254843,
    ),
    (
        424,
        21,
        "1/1 0/255 500/1000 1/1 1/255 1000/1000 0/1",
        17030624947094742222,
    ),
    (
        118,
        7,
        "1/1 1/1 0/1000 1/1 1/1 0/1000 1/1 1/1 0/1000 0/1",
        174388432608821956,
    ),
    (
        61,
        4,
        "1/1 1/1 0/1000 1/1 1/1 0/1000 0/1",
        16084930611548453082,
    ),
    (
        394,
        14,
        "1/1 174/1000 1/1 828/1000 0/1",
        10415088883534079523,
    ),
    (
        375,
        21,
        "3/18446744073709551615 0/18446744073709551615 0/18446744073709551615",
        17333409692087025917,
    ),
    (
        934,
        379,
        "1/1 0/18446744073709551615 1/1 2002/18446744073709551615 0/1",
        9256558757660767898,
    ),
    (
        95,
        6,
        "1/1 0/7 0/3000 1/1 0/7 0/3000 0/1",
        6926194078965343923,
    ),
    (
        412,
        95,
        "1/1 64/18446744073709551615 1/18446744073709551615 0/1",
        7019196013479731182,
    ),
    (
        206,
        16,
        "1/1 0/255 0/255 0/255 0/255 0/255 0/255 0/255 1/1 10/255 0/255 0/255 0/255 0/255 0/255 0/255 0/1",
        15451240222939181000,
    ),
];
/// What the shrinks of choices written by hand come to.
const HAND_WRITTEN: &[(usize, u32, &str, u64)] = &[
    (25, 3, "5/9", 17761144470973664543),
    (
        70,
        1,
        "0/9 0/9 0/9 0/9 0/9 0/9 0/9 0/9 0/9 0/9",
        13083158993146931770,
    ),
    (
        215,
        0,
        "3/9 3/9 3/9 3/9 3/9 3/9 3/9 3/9 3/9 3/9",
        3127203698678251269,
    ),
    (
        483,
        9,
        "1/1 1000/1000 1/1 1000/1000 1/1 1000/1000",
        17534913620855577790,
    ),
    (208, 9, "292/1000", 1641737162420931688),
    (76, 1, "62/1000", 5845430148933395383),
    (
        260,
        1,
        "0/18446744073709551615 18446744073709551613/18446744073709551615",
        2188643945365022248,
    ),
    (
        12,
        1,
        "0/18446744073709551615 0/18446744073709551615 4/18446744073709551615",
        4339162623980739722,
    ),
    (23, 1, "5/9", 12251362258152580070),
    (4, 1, "0/9 0/9", 5717854223069443145),
    (
        363,
        3,
        "1/1 1000/1000 1/1 1000/1000 1/1 1000/1000",
        13596745722760830601,
    ),
    (
        89,
        1,
        "0/18446744073709551615 0/18446744073709551615 0/18446744073709551615 0/18446744073709551615 0/18446744073709551615 0/18446744073709551615 0/18446744073709551615 0/18446744073709551615 0/18446744073709551615",
        13424671376040632085,
    ),
    (
        2,
        0,
        "0/18446744073709551615 0/18446744073709551615",
        6943236618172956460,
    ),
    (89, 1, "800/1000", 12005145224794000798),
    (89, 1, "800/9223372036854775807", 12005145224794000798),
    (127, 1, "0/0 0/1000 800/1000", 8245317782650214878),
    (18, 2, "1/9 1/9", 79136906129337263),
    (67, 3, "2/9 0/9 2/9 1/9", 15449778469655096978),
];

/// What `domain` draws from the choices a shrink from `start` ends at, failing where `fails` says.
fn shrunk_value<T>(domain: &impl Domain<T>, start: &str, fails: &dyn Fn(&T) -> bool) -> T {
    let trace = traced(domain, start, fails, BUDGET);
    Source::replay(&trace.shrunk.choices.kept()).draw(domain)
}

#[test]
fn a_length_in_bytes_shrinks_to_everyday_characters() {
    // "aa😀": six bytes in three characters, which no deletion or lowering keeps above five.
    let start = "1 0 1 0 1 126464 0";
    let long = |text: &String| text.len() > 5;
    assert_eq!(shrunk_value(&strings(), start, &long), "aaaaaa");
    // A string's least characters draw no flag, so each `a` after the first is a character alone.
    let two = strings().of_length(at_least(2));
    assert_eq!(shrunk_value(&two, "126464 126464 0", &long), "aaaaaa");
    // Two characters can't be six bytes without two past ASCII: the plainest two that are.
    let exact = strings().of_length(2);
    assert_eq!(
        shrunk_value(&exact, "126464 126464", &long),
        "\u{80}\u{10000}"
    );
}

#[test]
fn a_character_a_failure_needs_stays_as_plain_as_it_can() {
    let unicode = |text: &String| !text.is_ascii();
    assert_eq!(
        shrunk_value(&strings(), "1 126464 1 5 0", &unicode),
        "\u{80}"
    );
    let control = |text: &String| text.chars().any(char::is_control);
    assert_eq!(shrunk_value(&strings(), "1 300 1 96 0", &control), "\u{0}");
}

#[test]
fn a_character_is_swapped_for_exactly_as_many_as_as_its_bytes() {
    let six = |text: &String| text.len() == 6;
    assert_eq!(
        shrunk_value(&strings(), "1 0 1 0 1 126464 0", &six),
        "aaaaaa"
    );
    let two_bytes = "1 0 1 0 1 0 1 0 1 233 0";
    assert_eq!(shrunk_value(&strings(), two_bytes, &six), "aaaaaa");
}

#[test]
fn swapping_characters_stops_when_the_budget_is_spent() {
    let long = |text: &String| text.len() > 5;
    let start = "1 126464 1 126464 1 126464 1 126464 0";
    let whole = traced(&strings(), start, &long, BUDGET).candidates;
    for budget in 0..=whole.len() + 1 {
        let ran = budget.min(whole.len());
        let part = traced(&strings(), start, &long, budget as u32).candidates;
        // A pass that tries a choice two ways in a row can spend one run past the budget.
        assert!(part.len() <= ran + 1, "budget {budget}: {}", part.len());
        assert_eq!(part[..ran], whole[..ran], "budget {budget}");
    }
}

/// A start for a shrink, and which of its candidates fail.
type Shape = (&'static [u64], fn(&[u64]) -> bool);

/// Once the budget is spent, a try isn't run, and isn't taken.
#[test]
fn a_try_once_the_budget_is_spent_is_no_try() {
    let mut test = async |candidate: &[Choice]| Some(Typed::bare(candidate.to_vec()));
    let mut shrinker = Shrinker {
        test: &mut test,
        budget: 1,
        current: Typed::bare(under(10, &[3])),
        tried: HashSet::new(),
        nested: false,
        runs: 1,
        steps: 0,
    };
    assert!(!crate::checker::now(shrinker.try_at(0, 0)));
    assert_eq!((shrinker.runs, shrinker.steps), (1, 0));
    assert_eq!(values(&shrinker.current.choices), [3]);
}

/// A shrink runs its test at most its budget's times, whatever the passes it's in when the budget
/// runs out: at every budget from 0 up, on inputs whose candidates fail and pass in turn.
#[test]
fn a_shrink_never_runs_past_its_budget() {
    let shapes: [Shape; 4] = [
        (&[900, 900, 900], |values| values.iter().sum::<u64>() >= 500),
        (&[7, 300, 9, 41, 0, 600], |values| values.len() >= 3),
        (&[999, 1, 999], |values| {
            values.first().is_some_and(|&first| first % 7 == 3)
        }),
        (&[1000, 1000, 1000, 1000], |values| {
            values.iter().filter(|&&v| v > 10).count() >= 2
        }),
    ];
    for (start, fails) in shapes {
        for budget in 0..200 {
            let runs = Cell::new(0);
            let mut test = |candidate: &[Choice]| {
                runs.set(runs.get() + 1);
                fails(&values(candidate)).then(|| Typed::bare(candidate.to_vec()))
            };
            shrink(Typed::bare(under(1000, start)), &mut test, budget);
            assert!(
                runs.get() <= budget,
                "{start:?} at {budget}: {} runs",
                runs.get()
            );
        }
    }
    // Characters past ASCII, which the everyday pass tries two ways each, and none fails.
    let text: Vec<Choice> = [1, 233, 1, 126_464, 1, 1_000, 0]
        .iter()
        .enumerate()
        .map(|(at, &value)| Choice {
            value,
            bound: if at % 2 == 1 {
                crate::domains::CHARACTER_BOUND
            } else {
                1
            },
        })
        .collect();
    for budget in 0..200 {
        let runs = Cell::new(0);
        let mut test = |_: &[Choice]| {
            runs.set(runs.get() + 1);
            None
        };
        shrink(Typed::bare(text.clone()), &mut test, budget);
        assert!(
            runs.get() <= budget,
            "text at {budget}: {} runs",
            runs.get()
        );
    }
}

/// Numbers as a path draws its names: the first with no flag, each after it after a flag that says
/// there's one more, and a flag of 0 to end. Each number is twelve digits, so no other pass deletes
/// a number with the flag after it.
fn names(source: &mut Source) -> Vec<u64> {
    let number = |source: &mut Source| (0..12).fold(0, |number, _| number * 10 + source.choice(9));
    let first = source.open(Label::Element);
    let mut drawn = vec![number(source)];
    source.close(first);
    for _ in 1..5 {
        let flag = source.mark();
        if !source.flag(0.5) {
            break;
        }
        let element = source.open_at(Label::Element, flag);
        drawn.push(number(source));
        source.close(element);
    }
    drawn
}

/// 555555555555 then 777777777777, shrunk keeping the second: the first has no flag.
fn merged(budget: u32) -> Trace {
    let start = "5/9 5/9 5/9 5/9 5/9 5/9 5/9 5/9 5/9 5/9 5/9 5/9 1/1 \
                 7/9 7/9 7/9 7/9 7/9 7/9 7/9 7/9 7/9 7/9 7/9 7/9 0/1";
    traced_by(
        &names,
        start,
        &|names: &Vec<u64>| names.contains(&777_777_777_777),
        budget,
    )
}

/// A list whose failing element is the second, after a first with no flag of its own, shrinks to
/// that element alone: only deleting the first's value with the second's flag gets there, as
/// Java's does, in as many runs.
#[test]
fn the_element_after_a_first_with_no_flag_takes_its_place() {
    let trace = merged(BUDGET);
    let found = names(&mut Source::replay(&trace.shrunk.choices.kept()));
    assert_eq!(found, vec![777_777_777_777]);
    assert_eq!(trace.candidates.len(), 971);
}

/// A budget that runs out between the merge pass's two tries at an element stops it there.
#[test]
fn the_merge_pass_keeps_to_its_budget() {
    assert_eq!(merged(549).candidates.len(), 549);
}

/// Two strings that differ, from the first seed whose list draws them, shrunk: the trace.
fn two_strings_that_differ() -> Trace {
    let texts = lists(strings()).of_size(at_most(10));
    let differ =
        |texts: &Vec<String>| texts.iter().collect::<std::collections::HashSet<_>>().len() > 1;
    let start = (0..)
        .map(|seed| {
            let mut source = Source::random(seed);
            let drawn = source.draw(&texts);
            (drawn, source.choices().text().to_string())
        })
        .find(|(drawn, _)| differ(drawn))
        .unwrap()
        .1;
    traced(&texts, &start, &differ, BUDGET)
}

/// Two strings that differ shrink to the simplest two, and the merge pass tries only whole
/// elements: a character's span ends where its string's end flag is, inside the string, but that
/// flag starts no element.
#[test]
fn two_different_strings_merge_only_as_elements() {
    let trace = two_strings_that_differ();
    let texts = lists(strings()).of_size(at_most(10));
    let found = Source::replay(&trace.shrunk.choices.kept()).draw(&texts);
    assert_eq!(found, vec![String::new(), "a".to_string()]);
}

/// Lists of strings in a list, from seed 1, shrunk where there are two lists and a string of five
/// characters or more.
fn long_string_in_a_list() -> (Trace, Vec<Vec<String>>) {
    let nested = lists(lists(strings()).of_size(at_most(3))).of_size(at_most(3));
    let fails = |lists: &Vec<Vec<String>>| {
        lists.len() >= 2 && lists.iter().flatten().any(|s| s.chars().count() >= 5)
    };
    let mut source = Source::random(1);
    source.draw(&nested);
    let start = source.choices().text().to_string();
    let trace = traced(&nested, &start, &fails, BUDGET);
    let found = Source::replay(&trace.shrunk.choices.kept()).draw(&nested);
    (trace, found)
}

/// A string longer than any run the other passes delete ends where its list's end flag is: that
/// flag starts no element, so the merge pass doesn't delete the string with it, and the shrink
/// costs no run more.
#[test]
fn an_element_ending_inside_another_isn_t_merged() {
    let (trace, found) = long_string_in_a_list();
    assert_eq!(found, vec![vec![], vec!["aaaaa".to_string()]]);
    assert_eq!(trace.candidates.len(), 297);
}

mod amounts;
mod challenge;
mod evaluating;
mod filtered;
mod instants;
mod shared;
mod sparse;
