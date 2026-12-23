//! A recursive value's shape changed and its branches kept, tried once nothing else makes progress
//! (decision 207): a balanced tree one level lower, say, takes other branches to stay balanced, and
//! every choice after the height belongs to another draw. So each candidate is replayed by
//! [`Branches`].

use std::collections::HashSet;

use super::{Shrinker, Shrunk, Test};
use crate::branches::{Branches, TOP};
use crate::typed::Typed;

/// The most candidates it looks at before it gives up, as a large tree has very many.
const MOST: usize = 1_500;

/// One past the highest value a later number is set to, along with a change of shape.
const VALUES: u64 = 7;

/// The first simpler failure from `start`, which fails, that a change of shape gives, or `start`,
/// within `budget` runs of `test`.
pub(crate) async fn reshaped(start: Typed, test: &mut impl Test, budget: u32) -> Shrunk {
    let tree = Branches::of(&start);
    let mut shrinker = Shrinker::new(start, test, budget);
    // Each is made only once the ones before it have run.
    let mut tried = HashSet::new();
    for candidate in tree.iter().flat_map(candidates).take(MOST) {
        if shrinker.try_branches(&candidate, &mut tried).await {
            break;
        }
    }
    shrinker.shrunk()
}

/// Each shape alone, then with one number outside the tree set to a small value, as the key a
/// failure deletes has to be one the new tree has.
fn candidates(start: &Branches) -> impl Iterator<Item = Branches> {
    let with = |value| {
        shapes(start).flat_map(move |shape| {
            let later = shape.numbers(TOP).into_iter().filter(|&at| at > 0);
            later
                .map(|at| shape.with(TOP, at, value))
                .collect::<Vec<_>>()
        })
    };
    shapes(start).chain((0..VALUES).flat_map(with))
}

/// Each number outside the tree one lower, as its height is, then none; each with each change.
fn shapes(start: &Branches) -> impl Iterator<Item = Branches> {
    let own = start.own(TOP);
    let lowered = start.numbers(TOP).into_iter().filter_map(move |at| {
        let value = own[at].value.checked_sub(1)?;
        Some(start.with(TOP, at, value))
    });
    lowered
        .chain(std::iter::once_with(|| start.clone()))
        .flat_map(|shape| changed(&shape))
}

/// `shape` as it is, then each branch's flag turned, each branch replaced by one inside it, and
/// each branch's number lowered.
fn changed(shape: &Branches) -> Vec<Branches> {
    let branches = TOP + 1..shape.len();
    let turned = branches.clone().flat_map(|branch| turned(shape, branch));
    let lowered = branches.clone().filter_map(|branch| lowered(shape, branch));
    let replaced = branches.flat_map(|outer| {
        let inside = shape.inside(outer).into_iter();
        inside.map(move |inner| shape.replaced(outer, inner))
    });
    std::iter::once(shape.clone())
        .chain(turned)
        .chain(replaced)
        .chain(lowered)
        .collect()
}

/// `shape` with the first number of `branch` one lower: a key the failure looks for and the branch
/// that has it go down together, each lowered alone passing.
fn lowered(shape: &Branches, branch: usize) -> Option<Branches> {
    let at = shape.numbers(branch).into_iter().next()?;
    let value = shape.own(branch)[at].value.checked_sub(1)?;
    Some(shape.with(branch, at, value))
}

/// `shape` with the first flag of `branch` turned: raised, it's tried again with the first number
/// of the branch around it one higher, which makes room for what the flag adds.
fn turned(shape: &Branches, branch: usize) -> Vec<Branches> {
    let own = shape.own(branch);
    let Some(at) = own.iter().position(|choice| choice.bound == 1) else {
        return Vec::new();
    };
    let raised = own[at].value == 0;
    let turned = shape.with(branch, at, u64::from(raised));
    let outer = shape.outer(branch);
    let room = shape.numbers(outer).into_iter().next();
    let roomier = room.filter(|_| raised && outer != TOP).map(|number| {
        turned.with(
            outer,
            number,
            shape.own(outer)[number].value.wrapping_add(1),
        )
    });
    std::iter::once(turned).chain(roomier).collect()
}

#[cfg(test)]
mod tests;
