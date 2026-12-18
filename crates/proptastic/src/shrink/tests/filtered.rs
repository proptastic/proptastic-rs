//! A failure under a strict filter, shrunk to the least value the filter keeps (decision 183): the
//! attempts ahead of a lowered choice, what a run of them says, and the shrinks that use them.

use std::collections::BTreeMap;

use super::super::filtered::{Ahead, ahead};
use super::sparse::{Scratch, reached};
use super::*;
use crate::attempt::caught;
use crate::for_all;

/// Choices read by hand, as a domain reads them, each 0 past the end, in the spans opened and
/// closed around them.
struct Hand {
    values: Vec<u64>,
    choices: Vec<Choice>,
    recorder: Recorder,
}

impl Hand {
    fn new(values: &[u64]) -> Self {
        Self {
            values: values.to_vec(),
            choices: Vec::new(),
            recorder: Recorder::default(),
        }
    }

    fn choice(&mut self, bound: u64) -> u64 {
        let value = self.values.get(self.choices.len()).copied().unwrap_or(0);
        self.choices.push(Choice { value, bound });
        value
    }

    fn open(&mut self, label: Label) -> usize {
        self.recorder.open(label, self.choices.len())
    }

    fn close(&mut self, span: usize) {
        self.recorder.close(span, self.choices.len());
    }

    fn drawn(self) -> Typed {
        Typed {
            spans: self.recorder.spans(self.choices.len()),
            ..Typed::bare(self.choices)
        }
    }
}

/// The choices `values` draw, as a filter draws them: a flag, then the filter's attempts, each a
/// 0 or 1 and a number up to 1,000 in its span, kept where `keep` says, then a number after it.
/// An attempt that draws an odd number draws a 0 or 1 more where `odd_draws_more`.
fn drawn(keep: impl Fn(u64) -> bool, odd_draws_more: bool, values: &[u64]) -> Typed {
    let mut hand = Hand::new(values);
    hand.choice(1);
    let filter = hand.open(Label::Filter);
    for _ in 0..100 {
        let attempt = hand.open(Label::Attempt);
        hand.choice(1);
        let number = hand.choice(1_000);
        if odd_draws_more && number % 2 == 1 {
            hand.choice(1);
        }
        hand.close(attempt);
        if keep(number) {
            break;
        }
    }
    hand.close(filter);
    hand.choice(1_000);
    hand.drawn()
}

fn tens(number: u64) -> bool {
    number % 10 == 0
}

/// A best of 500 drawn by a filter that keeps tens, its attempt's first choice 1, 7 after it.
fn best() -> Typed {
    drawn(tens, false, &[1, 1, 500, 7])
}

/// The attempts ahead of the best's 500 lowered to `value`.
fn ahead_of_best(value: u64) -> Ahead {
    ahead(&best(), 2, value)
}

/// What the attempts ahead draw, each attempt kept where `keep` says.
fn ran(ahead: &Ahead, keep: impl Fn(u64) -> bool) -> Typed {
    drawn(keep, false, &values(&ahead.choices))
}

#[test]
fn the_attempt_is_drawn_again_after_it_one_higher_each_time_up_to_99_times() {
    let ahead = ahead_of_best(100);
    let mut expected = vec![1];
    expected.extend((100..=199).flat_map(|number| [1, number]));
    expected.push(7);
    assert_eq!(values(&ahead.choices), expected);
    let bounds: Vec<u64> = ahead.choices.iter().map(|choice| choice.bound).collect();
    assert_eq!(
        [
            bounds[0],
            bounds[199],
            bounds[200],
            bounds[bounds.len() - 1]
        ],
        [1, 1, 1_000, 1_000]
    );
    let places = (ahead.at, ahead.from, ahead.end, ahead.copies, ahead.lowered);
    assert_eq!(places, (2, 1, 3, 99, 100));
}

#[test]
fn the_attempts_ahead_stop_below_the_best_s_value() {
    let ahead = ahead_of_best(495);
    assert_eq!(ahead.copies, 4);
    assert_eq!(
        values(&ahead.choices),
        [1, 1, 495, 1, 496, 1, 497, 1, 498, 1, 499, 7]
    );
}

/// Where no value fits below the best's, the candidate is the lowered choice alone.
#[test]
fn none_ahead_where_no_value_fits_below_the_best_s() {
    let ahead = ahead_of_best(499);
    assert_eq!(ahead.copies, 0);
    assert_eq!(values(&ahead.choices), [1, 1, 499, 7]);
    assert_eq!(ahead.kept(&ran(&ahead, |number| number == 499)), Some(0));
    assert_eq!(ahead.kept(&ran(&ahead, tens)), None);
}

/// A value at or above the best's has none ahead either.
#[test]
fn none_ahead_of_a_value_at_or_above_the_best_s() {
    assert_eq!(ahead_of_best(500).copies, 0);
    assert_eq!(ahead_of_best(600).copies, 0);
}

#[test]
fn the_filter_keeps_the_least_value_ahead_it_keeps() {
    let ahead = ahead_of_best(101);
    let ran = ran(&ahead, tens);
    assert_eq!(ahead.kept(&ran), Some(9));
    // The number after the filter read the 10th ahead.
    assert!(ahead.read_past(&ran, 9));
    assert!(!ahead.read_past(&ran, 10));
}

#[test]
fn the_filter_keeps_the_lowered_value_itself() {
    let ahead = ahead_of_best(100);
    let ran = ran(&ahead, tens);
    assert_eq!(ahead.kept(&ran), Some(0));
    assert!(ahead.read_past(&ran, 0));
}

#[test]
fn a_filter_that_keeps_none_ahead_reads_what_comes_after_them() {
    let ahead = ahead_of_best(495);
    assert_eq!(ahead.kept(&ran(&ahead, |number| number == 0)), None);
}

#[test]
fn the_filter_keeps_one_of_few_ahead() {
    let ahead = ahead_of_best(495);
    assert_eq!(ahead.kept(&ran(&ahead, |number| number == 498)), Some(3));
}

/// An attempt that draws more than the lowered one did puts the attempts after it out of step
/// with those ahead, so a value the filter kept there isn't one of theirs.
#[test]
fn a_value_kept_out_of_step_with_the_attempts_ahead_is_none_of_them() {
    let ahead = ahead_of_best(101);
    let ran = drawn(|number| number == 1, true, &values(&ahead.choices));
    assert_eq!(ahead.kept(&ran), None);
}

/// Attempts ahead of a choice of 5, alone in its attempt, with one more.
fn one_ahead_of_five() -> Ahead {
    Ahead {
        choices: under(1_000, &[5, 6]),
        at: 0,
        lowered: 5,
        from: 0,
        end: 1,
        copies: 1,
    }
}

/// An attempt with nothing drawn after it is the one kept, whatever spans come before it.
#[test]
fn an_attempt_with_none_after_it_is_the_one_kept() {
    let mut alone = Hand::new(&[5]);
    let attempt = alone.open(Label::Attempt);
    alone.choice(1_000);
    alone.close(attempt);
    assert_eq!(one_ahead_of_five().kept(&alone.drawn()), Some(0));
}

/// Only a later attempt of the same filter is one it kept: another span in it isn't.
#[test]
fn a_span_after_the_attempt_that_is_no_attempt_is_not_kept() {
    let mut hand = Hand::new(&[5, 6]);
    let filter = hand.open(Label::Filter);
    let attempt = hand.open(Label::Attempt);
    hand.choice(1_000);
    hand.close(attempt);
    let other = hand.open(Label::Draw);
    hand.choice(1_000);
    hand.close(other);
    hand.close(filter);
    assert_eq!(one_ahead_of_five().kept(&hand.drawn()), Some(0));
}

/// Only an attempt of the same filter is one it kept: one of another filter, drawn after it,
/// isn't.
#[test]
fn an_attempt_of_another_filter_after_it_is_not_kept() {
    let mut hand = Hand::new(&[5, 6]);
    for _ in 0..2 {
        let filter = hand.open(Label::Filter);
        let attempt = hand.open(Label::Attempt);
        hand.choice(1_000);
        hand.close(attempt);
        hand.close(filter);
    }
    assert_eq!(one_ahead_of_five().kept(&hand.drawn()), Some(0));
}

#[test]
fn choices_with_no_spans_say_nothing_was_kept() {
    let ahead = ahead_of_best(495);
    assert_eq!(ahead.kept(&Typed::bare(ahead.choices.clone())), None);
}

/// An attempt shorter than the best's puts the next one before the attempts ahead, so a value
/// the filter kept there isn't one of theirs.
#[test]
fn a_value_kept_before_the_attempts_ahead_is_none_of_them() {
    // 501 is odd, so its attempt draws one more: the attempt is 3 choices, the lowered 2.
    let best = drawn(|number| number % 2 == 1, true, &[1, 1, 501, 0, 7]);
    let ahead = ahead(&best, 2, 102);
    assert_eq!((ahead.from, ahead.end), (1, 4));
    let ran = drawn(|number| number == 1, true, &values(&ahead.choices));
    assert_eq!(ran.spans.from(ran.spans.len() - 1), 3);
    assert_eq!(ahead.kept(&ran), None);
}

/// The pass alone, once, on `start`, a filter that keeps every value failing where `fails` says
/// of the attempt's number: whether it made progress, and the best it came to.
fn lowered_once(start: Typed, fails: impl Fn(u64) -> bool) -> (bool, Typed) {
    let mut test = Seeing(async |candidate: &[Choice]| {
        let drawn = drawn(|_| true, false, &values(candidate));
        let failed = fails(drawn.choices[2].value);
        Ran {
            drawn: Some(drawn),
            failed,
        }
    });
    let mut shrinker = super::super::Shrinker {
        test: &mut test,
        budget: BUDGET,
        current: start,
        tried: std::collections::HashSet::new(),
        nested: false,
        runs: 0,
        steps: 0,
    };
    let progress = crate::checker::now(shrinker.lower_filtered_each());
    (progress, shrinker.current)
}

/// A candidate whose lowered value the filter keeps, failing and simpler, is the best at once,
/// and the search goes on below it: from 500, failing from 100, the pass alone reaches 100.
#[test]
fn a_lowered_value_the_filter_keeps_that_fails_is_taken_and_searched_below() {
    let (progress, best) = lowered_once(drawn(|_| true, false, &[1, 1, 500, 7]), |n| n >= 100);
    assert!(progress);
    // The number after it read the first attempt ahead's flag.
    assert_eq!(values(&best.choices), [1, 1, 100, 1]);
}

/// The first of 1,000 tries from `seed` that fails, replayed keeping each draw's span, as the run
/// starts a shrink; none if none fails, as a filter may give up every time.
fn start<T>(domain: &impl Domain<T>, seed: u64, fails: &dyn Fn(&T) -> bool) -> Option<Typed> {
    (0..1_000).find_map(|each| {
        let mut source = Source::random(seed * 1_000 + each);
        let value = caught(|| source.draw(domain)).ok()?;
        fails(&value).then(|| {
            let mut spanned = Source::spanned(source.choices().choices());
            spanned.draw_in(Label::Draw, domain);
            spanned.drawn()
        })
    })
}

/// The shrink of `domain`'s first failing value from `seed`, by a test that says what a passing
/// candidate drew where `seeing`, within `budget` runs.
fn filtered<T>(
    domain: &impl Domain<T>,
    seed: u64,
    fails: &dyn Fn(&T) -> bool,
    (budget, seeing): (u32, bool),
) -> Trace {
    let start = start(domain, seed, fails).unwrap();
    let draws = |source: &mut Source| source.draw_in(Label::Draw, domain);
    followed(&draws, start, fails, (budget, seeing))
}

/// What the shrink came to, as `domain` draws it.
fn value<T>(domain: &impl Domain<T>, trace: &Trace) -> T {
    Source::replay(&trace.shrunk.choices.kept()).draw(domain)
}

/// The summary of a shrink, its hash of every candidate with its bounds.
fn summary(trace: &Trace) -> String {
    let (runs, steps, found, hash) = trace.typed_summary();
    format!("{runs} runs, {steps} steps, {found}, {hash:016x}")
}

fn tens_of(number: &i32) -> bool {
    number % 10 == 0
}

fn over_100(number: &i32) -> bool {
    *number > 100
}

fn sum_over_100(numbers: &[i32]) -> bool {
    numbers.iter().map(|&number| i64::from(number)).sum::<i64>() > 100
}

/// A test that says only whether a candidate failed, not what it drew when it passed, still
/// shrinks a strictly filtered number to the least it keeps: a candidate whose attempts ahead
/// fail says which the filter kept, and one that passes is taken as passing.
#[test]
fn a_strictly_filtered_number_shrinks_where_only_failures_are_seen() {
    let tens = integers::<i32>().filter(tens_of);
    for seed in 1..=20 {
        let trace = filtered(&tens, seed, &over_100, (BUDGET, false));
        assert_eq!(value(&tens, &trace), 110, "seed {seed}");
    }
}

/// A filter that keeps fewer than one value in a hundred can still stop short: a filter draws 100
/// times before it gives up, so the attempts ahead of a candidate may hold none it keeps.
#[test]
fn a_filter_that_keeps_fewer_than_one_in_a_hundred_can_stop_short() {
    let thousands = integers::<i32>().filter(|number| number % 1_000 == 0);
    let over = |number: &i32| *number > 5_000;
    let stopped: Vec<i32> = (1..=100)
        .filter(|&seed| start(&thousands, seed, &over).is_some())
        .map(|seed| {
            value(
                &thousands,
                &filtered(&thousands, seed, &over, (BUDGET, true)),
            )
        })
        .collect();
    assert!(stopped.iter().any(|&number| number > 10_000), "{stopped:?}");
}

/// Every candidate a strict filter's shrink runs, from the first failing value of seed 1, where
/// the test says what a passing candidate drew and where it doesn't, and in a list: pinned, so
/// each of decision 183's candidates is held, as the contract's traces hold the other passes.
#[test]
fn a_strict_filter_s_shrink_runs_these_candidates() {
    let tens = integers::<i32>().filter(tens_of);
    let in_a_list = lists(tens.clone());
    let summaries = [
        summary(&filtered(&tens, 1, &over_100, (BUDGET, true))),
        summary(&filtered(&tens, 1, &over_100, (BUDGET, false))),
        summary(&filtered(
            &in_a_list,
            1,
            &|numbers: &Vec<i32>| sum_over_100(numbers),
            (BUDGET, true),
        )),
        summary(&filtered(
            &in_a_list,
            1,
            &|numbers: &Vec<i32>| sum_over_100(numbers),
            (BUDGET, false),
        )),
    ];
    assert_eq!(
        summaries,
        [
            "189 runs, 25 steps, 219/4294967295, 8db8456dd4c9dcb0",
            "189 runs, 25 steps, 219/4294967295, 8db8456dd4c9dcb0",
            "242 runs, 45 steps, 1/1 219/4294967295 0/1, a37f17432e1cf641",
            "240 runs, 45 steps, 1/1 219/4294967295 0/1, e4b57ec28f344880"
        ]
    );
}

/// Two numbers, the second filtered, or the first.
fn pairs(second: bool) -> impl Domain<(i32, i32)> + Clone {
    let plain = integers::<i32>();
    let tens = integers::<i32>().filter(tens_of);
    domain(move |source: &mut Source| {
        if second {
            (source.draw(&plain), source.draw(&tens))
        } else {
            (source.draw(&tens), source.draw(&plain))
        }
    })
}

/// Every candidate the shrinks of other filters run, from seeds 1 to 3: one that keeps one in
/// two, one that keeps one in seven, a filtered number after a plain one and before one, and a
/// list of even numbers.
#[test]
fn other_filters_shrinks_run_these_candidates() {
    let evens = integers::<i32>().filter(|number| number % 2 == 0);
    let sevens = integers::<i32>().filter(|number| number % 7 == 3);
    let even_items = lists(
        integers::<i32>()
            .at_least(0)
            .at_most(1_000)
            .filter(|number| number % 2 == 0),
    );
    let pinned = |trace: Trace| summary(&trace);
    let seeing = (BUDGET, true);
    let mut summaries = Vec::new();
    for seed in 1..=3 {
        summaries.push(pinned(filtered(&evens, seed, &|n| *n > 100, seeing)));
        summaries.push(pinned(filtered(&sevens, seed, &|n| *n > 50, seeing)));
        let second = |&(first, second): &(i32, i32)| first > 5 && second > 100;
        summaries.push(pinned(filtered(&pairs(true), seed, &second, seeing)));
        let sum = |numbers: &Vec<i32>| numbers.iter().map(|&n| i64::from(n)).sum::<i64>() > 1_100;
        summaries.push(pinned(filtered(&even_items, seed, &sum, seeing)));
        let first = |&(first, second): &(i32, i32)| first > 100 && second > 5;
        summaries.push(pinned(filtered(&pairs(false), seed, &first, seeing)));
    }
    assert_eq!(
        summaries,
        [
            "250 runs, 34 steps, 203/4294967295, 2c7391aa00a425fc",
            "109 runs, 9 steps, 103/4294967295, 6bf64f89fafdf982",
            "654 runs, 142 steps, 11/4294967295 219/4294967295, 92e52329dfd5d128",
            "278 runs, 14 steps, 1/1 102/1000 1/1 1000/1000 0/1, bf110c3e207b4067",
            "340 runs, 83 steps, 219/4294967295 11/4294967295, 1954519649c8046c",
            "104 runs, 3 steps, 203/4294967295, b14ab309b23d664b",
            "104 runs, 4 steps, 103/4294967295, d15f16451ff32667",
            "286 runs, 79 steps, 11/4294967295 219/4294967295, 446914acd12e69f8",
            "267 runs, 11 steps, 1/1 102/1000 1/1 1000/1000 0/1, 59ce0e1f9599ea87",
            "406 runs, 63 steps, 219/4294967295 11/4294967295, 02e182fd9ac16b49",
            "284 runs, 53 steps, 203/4294967295, bc307b6b8a3a0513",
            "218 runs, 12 steps, 103/4294967295, 99c624e9721ef007",
            "636 runs, 119 steps, 11/4294967295 219/4294967295, ca7613e423bdcfd8",
            "273 runs, 8 steps, 1/1 102/1000 1/1 1000/1000 0/1, b060598f9a0f7c4f",
            "493 runs, 97 steps, 219/4294967295 11/4294967295, 74cb01092c4e8591"
        ]
    );
}

/// A strict filter's shrink within any budget runs the first candidates of the whole shrink and
/// no more.
#[test]
fn a_strict_filter_s_shrink_keeps_to_its_budget() {
    let in_a_list = lists(integers::<i32>().filter(tens_of));
    let whole = filtered(
        &in_a_list,
        1,
        &|numbers: &Vec<i32>| sum_over_100(numbers),
        (BUDGET, true),
    )
    .candidates;
    for budget in 0..=whole.len() + 1 {
        let within = u32::try_from(budget).unwrap();
        let candidates = filtered(
            &in_a_list,
            1,
            &|numbers: &Vec<i32>| sum_over_100(numbers),
            (within, true),
        )
        .candidates;
        assert_eq!(
            candidates,
            whole[..budget.min(whole.len())],
            "within {budget}"
        );
    }
}

/// A test that says a candidate failed but not what it drew leaves the start as it is.
#[test]
fn a_failure_that_says_nothing_it_drew_is_no_progress() {
    let start = drawn(tens, false, &[1, 1, 500, 7]);
    let mut test = |_: &[Choice]| Ran {
        drawn: None,
        failed: true,
    };
    let shrunk = shrink_seeing(start.clone(), &mut test, 100);
    assert_eq!(shrunk.choices, start);
}

/// A test that says what each candidate drew says a passing one didn't fail.
#[test]
fn a_seeing_test_says_which_failed() {
    let drawn = Typed::bare(under(10, &[7]));
    let failing = |failed: bool| {
        let drawn = drawn.clone();
        let mut test = Seeing(async move |_: &[Choice]| Ran {
            drawn: Some(drawn.clone()),
            failed,
        });
        crate::checker::now(test.failing(&under(10, &[7])))
    };
    assert_eq!(failing(false), None);
    assert_eq!(failing(true), Some(drawn.clone()));
}

/// How many seeds from 1 to 300 a property under a filter that keeps one in ten shrank to each
/// counterexample, as the run shrinks it.
fn tens_reached(id: &str, list: bool) -> BTreeMap<String, u32> {
    let scratch = Scratch::new(id);
    let tens = integers::<i32>().filter(tens_of);
    reached(|seed| {
        if list {
            for_all(lists(tens.clone()))
                .id(id)
                .seed(seed)
                .run(scratch.settings(), |numbers: Vec<i32>| {
                    assert!(!sum_over_100(&numbers));
                })
                .err()
        } else {
            for_all(tens.clone())
                .id(id)
                .seed(seed)
                .run(scratch.settings(), |number: i32| {
                    assert!(!over_100(&number))
                })
                .err()
        }
    })
}

/// A number under a filter that keeps one in ten shrinks to the least value the filter keeps that
/// fails, from every seed, alone or in a list: the values between those it keeps read as passes
/// to a binary search, which stopped at 150 or in the millions, so a search draws the filter's
/// attempt again after each candidate, one higher each time, and one run finds the least value at
/// or above it the filter keeps.
#[test]
fn a_strictly_filtered_number_shrinks_to_the_least_it_keeps() {
    let alone = tens_reached("filtered_tens", false);
    assert_eq!(alone, BTreeMap::from([("110".to_string(), 300)]));
    let in_a_list = tens_reached("filtered_tens_in_a_list", true);
    assert_eq!(in_a_list, BTreeMap::from([("[110]".to_string(), 300)]));
}
