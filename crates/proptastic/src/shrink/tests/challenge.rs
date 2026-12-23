//! The public shrinking challenge, github.com/jlink/shrinking-challenge: eleven failures that are
//! hard to shrink, each written here from its description alone, shrunk from many seeds.
//! `PROPTASTIC_CHALLENGE_SEEDS=300` takes that many seeds and prints what each check's failures
//! shrank to, as our docs' results are measured.

use std::collections::{BTreeMap, HashSet};

use super::sparse::Scratch;
use crate::{Domain as _, IntoDomain, Source, assume, domain, for_all, integers, lists};

/// What each seed's failure of `domain` shrank to, where the property is that `holds`.
fn shrunk<T: crate::SourceForm + 'static, D: IntoDomain<T>>(
    id: &str,
    domain: impl Fn() -> D,
    holds: impl Fn(&T) -> bool,
) -> BTreeMap<String, u64> {
    let scratch = Scratch::new(id);
    let mut counts = BTreeMap::new();
    for seed in 1..=seeds() {
        let ended = for_all(domain())
            .id(id)
            .seed(seed)
            .tries(10_000)
            .run(scratch.settings(), |value: T| assert!(holds(&value)));
        if let Err(message) = ended {
            *counts.entry(smallest(&message)).or_insert(0) += 1;
        }
    }
    counts
}

/// The value a failure's message pins, on one line, or, for a type with no source, shows.
fn smallest(message: &str) -> String {
    let between = |from: &str, to: &str| {
        let (_, after) = message.split_once(from)?;
        Some(after.split_once(to)?.0)
    };
    let value = between("pin it:", "failed at:")
        .filter(|pin| pin.contains(".example("))
        .or_else(|| between("counterexample:", "pin it:"))
        .unwrap_or_else(|| panic!("no counterexample in {message}"));
    let line: String = value.split_whitespace().collect::<Vec<_>>().join(" ");
    let bare = ["_i32", "_usize", "_i16", "vec!"]
        .iter()
        .fold(line, |line, part| line.replace(part, ""));
    bare.strip_prefix(".example(")
        .and_then(|pin| pin.strip_suffix(')'))
        .unwrap_or(&bare)
        .to_string()
}

/// How many seeds to measure, where a person asks to.
pub(super) fn measuring() -> Option<u64> {
    let seeds = std::env::var("PROPTASTIC_CHALLENGE_SEEDS").ok()?;
    Some(seeds.parse().unwrap())
}

fn seeds() -> u64 {
    measuring().unwrap_or(50)
}

/// Holds that every seed's failure ended at `smallest`.
fn every(name: &str, smallest: &str, counts: &BTreeMap<String, u64>) {
    said(name, counts);
    assert_eq!(*counts, BTreeMap::from([(smallest.to_string(), seeds())]));
}

fn said(name: &str, counts: &BTreeMap<String, u64>) {
    if measuring().is_none() {
        return;
    }
    println!("{name}: {} ways to end", counts.len());
    let mut ranked: Vec<_> = counts.iter().collect();
    ranked.sort_by_key(|(_, count)| std::cmp::Reverse(**count));
    for (value, count) in ranked.iter().take(5) {
        println!("  {count}  {value}");
    }
}

#[test]
fn bound5() {
    let five = || {
        let list = || lists(integers::<i16>());
        domain(move |source: &mut Source| [(); 5].map(|()| source.draw(list())))
    };
    every(
        "bound5",
        "[[], [], [], [-1], [-32768]]",
        &shrunk("bound5", five, |all: &[Vec<i16>; 5]| {
            let sum = |list: &Vec<i16>| list.iter().fold(0_i16, |sum, &n| sum.wrapping_add(n));
            all.iter().any(|list| sum(list) >= 256)
                || all.iter().map(sum).fold(0_i16, i16::wrapping_add) < 5 * 256
        }),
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
        "calculator",
        "Div(Int(0), Add(Int(0), Int(0)))",
        &shrunk("calculator", exps, |exp: &Exp| {
            assume(!exp.divides_by_a_literal_0());
            exp.value().is_some()
        }),
    );
}

#[test]
fn coupling() {
    // The rule is the published paper's, as the description only calls it unusual: with every number an index into the list, one that points elsewhere isn't
    // pointed back at.
    let numbers = || lists(integers::<usize>().at_most(10));
    every(
        "coupling",
        "[1, 0]",
        &shrunk("coupling", numbers, |list: &Vec<usize>| {
            assume(list.iter().all(|&n| n < list.len()));
            list.iter()
                .enumerate()
                .all(|(i, &n)| n == i || list[n] != i)
        }),
    );
}

#[test]
fn deletion() {
    let pairs = || (lists(integers::<i32>()), integers::<i32>());
    every(
        "deletion",
        "([0, 0], 0)",
        &shrunk("deletion", pairs, |(list, n): &(Vec<i32>, i32)| {
            let mut left = list.clone();
            if let Some(at) = left.iter().position(|each| each == n) {
                left.remove(at);
            }
            !left.contains(n)
        }),
    );
}

#[test]
fn difference() {
    let pairs = || {
        let positive = || integers::<i32>().at_least(1);
        (positive(), positive())
    };
    let apart = |(a, b): &(i32, i32)| (a - b).abs();
    every(
        "difference 1",
        "(10, 10)",
        &shrunk("difference1", pairs, |p| p.0 < 10 || apart(p) != 0),
    );
    every(
        "difference 2",
        "(10, 6)",
        &shrunk("difference2", pairs, |p| {
            p.0 < 10 || !(1..=4).contains(&apart(p))
        }),
    );
    every(
        "difference 3",
        "(10, 9)",
        &shrunk("difference3", pairs, |p| p.0 < 10 || apart(p) != 1),
    );
}

#[test]
fn distinct() {
    let numbers = || lists(integers::<i32>());
    every(
        "distinct",
        "[0, 1, -1]",
        &shrunk("distinct", numbers, |list: &Vec<i32>| {
            list.iter().collect::<HashSet<_>>().len() < 3
        }),
    );
}

#[test]
fn large_union_list() {
    let numbers = || lists(lists(integers::<i32>()));
    every(
        "large union list",
        "[[0, 1, -1, 2, -2]]",
        &shrunk("union", numbers, |list: &Vec<Vec<i32>>| {
            list.iter().flatten().collect::<HashSet<_>>().len() <= 4
        }),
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
        "length list",
        "[900]",
        &shrunk("length", bound, |list: &Vec<i32>| {
            list.iter().all(|&n| n < 900)
        }),
    );
}

#[test]
fn nested_lists() {
    let numbers = || lists(lists(integers::<i32>()));
    every(
        "nested lists",
        "[[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]]",
        &shrunk("nested", numbers, |list: &Vec<Vec<i32>>| {
            list.iter().map(Vec::len).sum::<usize>() <= 10
        }),
    );
}

#[test]
fn reverse() {
    let numbers = || lists(integers::<i32>());
    every(
        "reverse",
        "[0, 1]",
        &shrunk("reverse", numbers, |list: &Vec<i32>| {
            list.iter().rev().eq(list.iter())
        }),
    );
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
        "wrong heap",
        "Some(Heap(0, None, Some(Heap(0, Some(Heap(0, None, None)), Some(Heap(1, None, None))))))",
        &shrunk("binheap", heaps, |given: &Option<Box<Heap>>| {
            let Some(top) = given else { return true };
            // Wrong: only the top is taken in order.
            let mut list = vec![top.0];
            numbers(merged(top.1.clone(), top.2.clone()).as_deref(), &mut list);
            list.is_sorted()
        }),
    );
}
