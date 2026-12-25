//! The public shrinking challenge, github.com/jlink/shrinking-challenge: eleven failures that are
//! hard to shrink, each written here from its description alone, shrunk from many seeds.
//! `PROPTASTIC_CHALLENGE_SEEDS=1000` takes that many seeds, from `PROPTASTIC_CHALLENGE_FROM` on,
//! and prints what each check's failures shrank to and what that cost, as our docs' results are
//! measured. That nothing simpler fails is checked too, by running every simpler input whose
//! numbers are small, or as large as they go.

use std::cell::Cell;
use std::collections::{BTreeMap, HashSet};
use std::fmt::Debug;

use proptastic_files::choices::Choices;

use super::evaluating::{found_by, read_as, replayed, shortlex};
use crate::attempt::{Outcome, caught};
use crate::checker::{Synchronous, now};
use crate::run::tried;
use crate::shrinking::shrunk;
use crate::source::SplitMix64;
use crate::{Domain, IntoDomain, Source, assume, domain, integers, lists};

/// One seed's failure, shrunk.
struct Ended {
    /// The value it shrank to.
    value: String,
    /// Its choices, as found and as shrunk.
    choices: (Choices, Choices),
    /// How many times shrinking ran the check.
    runs: u32,
}

/// The first of 10,000 tries of `domain` from `seed` for which `holds` doesn't, shrunk as a run
/// shrinks it.
fn ended<T: Debug>(
    seed: u64,
    domain: &impl Domain<T>,
    holds: &impl Fn(&T) -> bool,
) -> Option<Ended> {
    let runs = Cell::new(0);
    let mut check = Synchronous(|value: T| {
        runs.set(runs.get() + 1);
        if holds(&value) { Ok(()) } else { Err("fails") }
    });
    let mut stream = SplitMix64(seed);
    let (found, failure) = (0..10_000).find_map(|_| {
        let mut source = Source::random(stream.next());
        match now(tried(&mut source, domain, &mut check)) {
            Outcome::Failed(failure) => Some((source.choices(), failure)),
            _ => None,
        }
    })?;
    runs.set(0);
    let start = found_by(found.clone(), failure, seed);
    let shrunk = now(shrunk(start, (true, None), domain, &mut check));
    let (value, choices) = replayed(domain, &shrunk.choices)?;
    Some(Ended {
        value: format!("{value:?}"),
        choices: (found, choices),
        // Two runs aren't shrinking's: they check the failure before it and after.
        runs: runs.get() - 2,
    })
}

/// A number the environment gives, where a person asks to measure.
fn given(name: &str) -> Option<u64> {
    Some(std::env::var(name).ok()?.parse().unwrap())
}

/// How many seeds to measure, where a person asks to.
pub(super) fn measuring() -> Option<u64> {
    given("PROPTASTIC_CHALLENGE_SEEDS")
}

/// Holds that every seed's failure of `domain`, where the property is that `holds`, ends at
/// `smallest`, and that nothing simpler whose numbers are at most `most`, or at their bounds,
/// fails.
fn every<T: Debug, D: IntoDomain<T>>(
    (name, smallest): (&str, &str),
    most: u64,
    domain: D,
    holds: impl Fn(&T) -> bool,
) {
    let domain = domain.into_domain();
    let from = given("PROPTASTIC_CHALLENGE_FROM").unwrap_or(1);
    let seeds = from..from + measuring().unwrap_or(50);
    let all: Vec<Ended> = seeds
        .clone()
        .filter_map(|seed| ended(seed, &domain, &holds))
        .collect();
    said(name, &all);
    let least = all.iter().find(|end| end.value == smallest).unwrap();
    assert_eq!(simpler(&least.choices.1, most, &domain, &holds), None);
    let ends: Vec<&str> = all.iter().map(|end| &end.value[..]).collect();
    assert_eq!(ends, vec![smallest; seeds.count()]);
}

fn said(name: &str, all: &[Ended]) {
    if measuring().is_none() {
        return;
    }
    let mut counts = BTreeMap::new();
    for end in all {
        *counts.entry(&end.value).or_insert(0) += 1;
    }
    let mean =
        |of: &dyn Fn(&Ended) -> usize| all.iter().map(of).sum::<usize>() as f64 / all.len() as f64;
    println!(
        "{name}: {} failures, {} ways to end, {:.1} choices to {:.1}, {:.0} runs, {} at most",
        all.len(),
        counts.len(),
        mean(&|end| end.choices.0.choices().len()),
        mean(&|end| end.choices.1.choices().len()),
        mean(&|end| end.runs as usize),
        all.iter().map(|end| end.runs).max().unwrap_or(0),
    );
    let mut ranked: Vec<_> = counts.into_iter().collect();
    ranked.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    for (value, count) in ranked.iter().take(5) {
        println!("  {count}  {value}");
    }
}

/// An input that fails and is simpler than `least`, looked for among all whose numbers are at most
/// `most`, or at their bounds.
fn simpler<T: Debug>(
    least: &Choices,
    most: u64,
    domain: &impl Domain<T>,
    holds: &impl Fn(&T) -> bool,
) -> Option<String> {
    let mut starts = vec![vec![]];
    while let Some(start) = starts.pop() {
        let Some((value, drawn)) = replayed(domain, &read_as(&start)) else {
            continue;
        };
        let choices = drawn.choices();
        // What follows a start is at its shortest where it's all 0.
        if choices.len() > least.choices().len() || choices.len() < start.len() {
            continue;
        }
        if shortlex(&drawn, least).is_lt() && matches!(caught(|| holds(&value)), Ok(false)) {
            return Some(format!("{value:?}"));
        }
        for at in start.len()..choices.len() {
            let bound = choices[at].bound;
            let small = 1..=bound.min(most.max(1));
            let edges = (most > 0).then_some([bound.saturating_sub(1), bound]);
            let edges = edges
                .into_iter()
                .flatten()
                .filter(|&edge| edge > most.max(1));
            // Past a cap of 0, only flags change.
            let changed = small.filter(|_| bound == 1 || most > 0).chain(edges);
            starts.extend(changed.map(|value| {
                let before = choices[..at].iter().map(|choice| choice.value);
                before.chain([value]).collect::<Vec<u64>>()
            }));
        }
    }
    None
}

type Lists = (Vec<i16>, Vec<i16>, Vec<i16>, Vec<i16>, Vec<i16>);

#[test]
fn bound5() {
    let list = || lists(integers::<i16>());
    every(
        ("bound5", "([], [], [], [-1], [-32768])"),
        20,
        (list(), list(), list(), list(), list()),
        |(a, b, c, d, e): &Lists| {
            let add = |sum: i16, &n: &i16| sum.wrapping_add(n);
            let sums = [a, b, c, d, e].map(|list| list.iter().fold(0, add));
            sums.iter().any(|&sum| sum >= 256) || sums.iter().fold(0, add) < 5 * 256
        },
    );
}

#[derive(Debug, Clone)]
enum Exp {
    Int(i32),
    Add(Box<Exp>, Box<Exp>),
    Div(Box<Exp>, Box<Exp>),
}

impl crate::SourceForm for Exp {}

fn exp(source: &mut Source, depth: u32) -> Exp {
    let kind = if depth == 0 {
        0
    } else {
        source.draw(integers::<u8>().at_most(2))
    };
    let part = |source: &mut Source| Box::new(exp(source, depth - 1));
    match kind {
        0 => Exp::Int(source.draw(integers())),
        1 => Exp::Add(part(source), part(source)),
        _ => Exp::Div(part(source), part(source)),
    }
}

impl Exp {
    fn divides_by_a_literal_0(&self) -> bool {
        match self {
            Exp::Int(_) => false,
            Exp::Div(_, by) if matches!(**by, Exp::Int(0)) => true,
            Exp::Add(a, b) | Exp::Div(a, b) => {
                a.divides_by_a_literal_0() || b.divides_by_a_literal_0()
            }
        }
    }

    fn value(&self) -> Option<i32> {
        match self {
            Exp::Int(n) => Some(*n),
            Exp::Add(a, b) => Some(a.value()?.wrapping_add(b.value()?)),
            Exp::Div(a, b) => {
                let (a, b) = (a.value()?, b.value()?);
                (b != 0).then(|| a.wrapping_div(b))
            }
        }
    }
}

#[test]
fn calculator() {
    let exps = || domain(|source: &mut Source| exp(source, 4));
    every(
        ("calculator", "Div(Int(0), Add(Int(0), Int(0)))"),
        8,
        exps(),
        |exp: &Exp| {
            assume(!exp.divides_by_a_literal_0());
            exp.value().is_some()
        },
    );
}

#[test]
fn coupling() {
    // The rule is the published paper's, as the description only calls it unusual: with every number an index into the list, one that points elsewhere isn't
    // pointed back at.
    let numbers = || lists(integers::<usize>().at_most(10));
    every(
        ("coupling", "[1, 0]"),
        10,
        numbers(),
        |list: &Vec<usize>| {
            assume(list.iter().all(|&n| n < list.len()));
            list.iter()
                .enumerate()
                .all(|(i, &n)| n == i || list[n] != i)
        },
    );
}

#[test]
fn deletion() {
    let pairs = || (lists(integers::<i32>()), integers::<i32>());
    every(
        ("deletion", "([0, 0], 0)"),
        20,
        pairs(),
        |(list, n): &(Vec<i32>, i32)| {
            let mut left = list.clone();
            if let Some(at) = left.iter().position(|each| each == n) {
                left.remove(at);
            }
            !left.contains(n)
        },
    );
}

#[test]
fn difference() {
    let pairs = || {
        let positive = || integers::<i32>().at_least(1);
        (positive(), positive())
    };
    let apart = |(a, b): &(i32, i32)| (a - b).abs();
    every(("difference 1", "(10, 10)"), 40, pairs(), |p| {
        p.0 < 10 || apart(p) != 0
    });
    every(("difference 2", "(10, 6)"), 40, pairs(), |p| {
        p.0 < 10 || !(1..=4).contains(&apart(p))
    });
    every(("difference 3", "(10, 9)"), 40, pairs(), |p| {
        p.0 < 10 || apart(p) != 1
    });
}

/// Not one of the challenge's: a sum past the most, which spent every run before an amount was
/// moved from one number to the next (decision 212).
#[test]
fn a_sum_past_the_most() {
    every(
        ("overflow", "(1, 18446744073709551615)"),
        20,
        (integers::<u64>(), integers::<u64>()),
        |(a, b): &(u64, u64)| a.checked_add(*b).is_some(),
    );
    every(
        ("overflow, a list", "[1, 9223372036854775807]"),
        3,
        lists(integers::<i64>()),
        |list: &Vec<i64>| {
            let sum: i128 = list.iter().copied().map(i128::from).sum();
            sum <= i128::from(i64::MAX)
        },
    );
}

/// Not one of the challenge's: a number of two choices, whose halving went up from each negative
/// number it tried, and spent every run stepping down two at a time (decision 215).
#[test]
fn a_big_number_past_a_limit() {
    every(
        ("big number", "1000"),
        20,
        integers::<i128>(),
        |number: &i128| *number < 1000,
    );
}

/// Not one of the challenge's: a decimal found at an edge, beside two numbers, one about twice the
/// other, that go down a step a round, still with further to go when the runs are spent. It's drawn
/// plainly before then, so it has shrunk past the edges (decision 215).
#[cfg(feature = "rust_decimal")]
#[test]
fn an_edge_beside_numbers_still_going_down() {
    use rust_decimal::Decimal;

    let limit = Decimal::new(25, 1);
    let near = || integers::<i32>().at_least(0).at_most(10_000);
    let domain = (near(), near(), crate::decimals()).into_domain();
    let mut check = Synchronous(|(low, high, price): (i32, i32, Decimal)| {
        if (2 * low - high).abs() <= 1 && low >= 100 && price > limit {
            Err("fails")
        } else {
            Ok(())
        }
    });
    let edge = (0..10_000)
        .map(Source::random)
        .find_map(|mut source| {
            let price = crate::decimals().draw(&mut source);
            (price > limit && source.drawn().plain.is_some()).then(|| source.choices())
        })
        .unwrap();
    let start = Choices::parse(&format!("4000/10000 8000/10000 {edge}")).unwrap();
    let Outcome::Failed(failure) = now(tried(&mut Source::replay(&start), &domain, &mut check))
    else {
        panic!("the start doesn't fail");
    };
    let start = found_by(start, failure, 0);
    let shrunk = now(shrunk(start, (true, None), &domain, &mut check));
    let ((low, _, price), _) = replayed(&domain, &shrunk.choices).unwrap();
    assert!(low > 100, "the runs weren't spent: {low}");
    assert_eq!(price, Decimal::from(3));
}

#[test]
fn distinct() {
    let numbers = || lists(integers::<i32>());
    every(
        ("distinct", "[0, 1, -1]"),
        10,
        numbers(),
        |list: &Vec<i32>| list.iter().collect::<HashSet<_>>().len() < 3,
    );
}

#[test]
fn large_union_list() {
    let numbers = || lists(lists(integers::<i32>()));
    every(
        ("large union list", "[[0, 1, -1, 2, -2]]"),
        4,
        numbers(),
        |list: &Vec<Vec<i32>>| list.iter().flatten().collect::<HashSet<_>>().len() <= 4,
    );
}

#[test]
fn length_list() {
    let bound = || {
        integers::<usize>()
            .at_least(1)
            .at_most(100)
            .flat_map(|length| lists(integers::<i32>().at_least(0).at_most(1000)).of_size(length))
    };
    every(
        ("length list", "[900]"),
        1000,
        bound(),
        |list: &Vec<i32>| list.iter().all(|&n| n < 900),
    );
}

#[test]
fn nested_lists() {
    let numbers = || lists(lists(integers::<i32>()));
    every(
        ("nested lists", "[[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]]"),
        0,
        numbers(),
        |list: &Vec<Vec<i32>>| list.iter().map(Vec::len).sum::<usize>() <= 10,
    );
}

#[test]
fn reverse() {
    let numbers = || lists(integers::<i32>());
    every(("reverse", "[0, 1]"), 20, numbers(), |list: &Vec<i32>| {
        list.iter().rev().eq(list.iter())
    });
}

#[derive(Debug, Clone)]
struct Heap(i32, Option<Box<Heap>>, Option<Box<Heap>>);

impl crate::SourceForm for Heap {}

fn heap(source: &mut Source, least: i32, depth: u32) -> Option<Box<Heap>> {
    if depth == 0 || !source.flag(0.5) {
        return None;
    }
    let top = source.draw(integers().at_least(least));
    let left = heap(source, top, depth - 1);
    Some(Box::new(Heap(top, left, heap(source, top, depth - 1))))
}

fn merged(a: Option<Box<Heap>>, b: Option<Box<Heap>>) -> Option<Box<Heap>> {
    match (a, b) {
        (None, only) | (only, None) => only,
        (Some(a), Some(b)) => {
            let (low, high) = if a.0 <= b.0 { (a, b) } else { (b, a) };
            let Heap(top, left, right) = *low;
            Some(Box::new(Heap(top, merged(right, Some(high)), left)))
        }
    }
}

/// Every number in the heap, in no order: the right side before the left.
fn numbers(heap: Option<&Heap>, all: &mut Vec<i32>) {
    if let Some(Heap(top, left, right)) = heap {
        all.push(*top);
        numbers(right.as_deref(), all);
        numbers(left.as_deref(), all);
    }
}

#[test]
fn wrong_heap() {
    let heaps = || domain(|source: &mut Source| heap(source, 0, 6));
    every(
        (
            "wrong heap",
            "Some(Heap(0, None, Some(Heap(0, Some(Heap(0, None, None)), Some(Heap(1, None, None))))))",
        ),
        3,
        heaps(),
        |given: &Option<Box<Heap>>| {
            let Some(top) = given else { return true };
            // Wrong: only the top is taken in order.
            let mut list = vec![top.0];
            numbers(merged(top.1.clone(), top.2.clone()).as_deref(), &mut list);
            list.is_sorted()
        },
    );
}
