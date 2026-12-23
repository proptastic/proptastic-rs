//! What would have taken a stuck shrink further: the least change to the choices it stopped at,
//! of a few kinds, that still fails and is simpler. It names the gap; the shrinker isn't told.

use std::cell::Cell;

/// The most candidates tried before giving up on a shrink, as a long input has very many.
const MOST: u32 = 60_000;

/// A kind of change, and the choices after it.
pub(super) type Closer = Option<(&'static str, Vec<u64>)>;

/// The first change to `values` that `fails`, which also asks that it be simpler: from the kinds
/// that touch the fewest places to those that touch the most.
pub(super) fn closer(values: &[u64], fails: impl Fn(&[u64]) -> bool) -> Closer {
    let tried = Cell::new(0);
    let works = |candidate: &Vec<u64>| {
        tried.set(tried.get() + 1);
        tried.get() <= MOST && fails(candidate)
    };
    let find = |kind, candidates: &mut dyn Iterator<Item = Vec<u64>>| {
        let within = &mut candidates.take_while(|_| tried.get() < MOST);
        within.find(works).map(|found| (kind, found))
    };
    let shorter = || deleted(values);
    find("one changed", &mut changed(values, 1, NEAR))
        .or_else(|| find("a run deleted", &mut shorter()))
        .or_else(|| find("equals changed together", &mut equals_changed(values)))
        .or_else(|| find("two changed", &mut changed(values, 2, NEAR)))
        .or_else(|| {
            let mut both = shorter().flat_map(|left| changed(&left, 1, NEAR).collect::<Vec<_>>());
            find("a run deleted, one changed", &mut both)
        })
        .or_else(|| find("three changed", &mut changed(values, 3, FEW)))
        .or_else(|| {
            let mut both = shorter().flat_map(|left| changed(&left, 2, FEW).collect::<Vec<_>>());
            find("a run deleted, two changed", &mut both)
        })
}

/// How many of the lowest values a choice is changed to, and how far to each side of its own.
type Reach = (u64, u64);

const NEAR: Reach = (4, 2);
const FEW: Reach = (2, 0);

/// `values` with each `count` of its places changed, to each value in `reach`.
fn changed(values: &[u64], count: usize, reach: Reach) -> Box<dyn Iterator<Item = Vec<u64>>> {
    changed_from(values.to_vec(), 0, count, reach)
}

fn changed_from(
    values: Vec<u64>,
    from: usize,
    count: usize,
    reach: Reach,
) -> Box<dyn Iterator<Item = Vec<u64>>> {
    if count == 0 {
        return Box::new(std::iter::once(values));
    }
    let places = from..values.len();
    Box::new(places.flat_map(move |at| {
        let values = values.clone();
        let each = others(values[at], reach).into_iter();
        each.flat_map(move |other| {
            let mut next = values.clone();
            next[at] = other;
            changed_from(next, at + 1, count - 1, reach)
        })
    }))
}

fn others(value: u64, (lowest, near): Reach) -> Vec<u64> {
    let around = value.saturating_sub(near)..=value.saturating_add(near);
    let mut all: Vec<u64> = (0..=lowest).chain(around).collect();
    all.sort_unstable();
    all.dedup();
    all.retain(|&other| other != value);
    all
}

/// `values` with each value that is in several places lowered in all of them.
fn equals_changed(values: &[u64]) -> impl Iterator<Item = Vec<u64>> {
    let mut each = values.to_vec();
    each.sort_unstable();
    each.dedup();
    let lowered = each.into_iter().flat_map(|value| {
        let lower = others(value, NEAR).into_iter();
        lower
            .filter(move |&other| other < value)
            .map(move |other| (value, other))
    });
    lowered.map(|(value, other)| {
        let swap = |&one: &u64| if one == value { other } else { one };
        values.iter().map(swap).collect()
    })
}

/// `values` with each run of them deleted, the longest first.
fn deleted(values: &[u64]) -> impl Iterator<Item = Vec<u64>> {
    let runs = (1..=values.len())
        .rev()
        .flat_map(|length| (0..=values.len() - length).map(move |at| (at, at + length)));
    runs.map(|(from, to)| [&values[..from], &values[to..]].concat())
}

#[test]
fn the_least_change_that_fails_is_named() {
    let kind = |values: &[u64], fails: fn(&[u64]) -> bool| {
        let simpler = |candidate: &[u64]| {
            (candidate.len(), candidate) < (values.len(), values) && fails(candidate)
        };
        closer(values, simpler).map(|(kind, _)| kind)
    };
    assert_eq!(kind(&[5, 0], |v| v[0] < 5), Some("one changed"));
    assert_eq!(kind(&[2, 0], |v| v == [0, 1]), Some("two changed"));
    assert_eq!(
        kind(&[1, 7, 7, 7], |v| v == [1, 0, 0, 0]),
        Some("equals changed together")
    );
    assert_eq!(
        kind(&[1, 2, 3], |v| v == [1, 4]),
        Some("a run deleted, one changed")
    );
    assert_eq!(kind(&[0], |_| false), None);
}
