//! The smallest failures, by trying every input in order of size: our own check that a bug is the
//! paper's, whose answers came from a search of the same kind.
//!
//! Where the paper has no answer the smallest failures are large, so there the trees' values are
//! all 0. Those bugs only move whole entries or change colours, so a value never decides whether
//! one fails, and a failure with any other value isn't a smallest one.

use std::collections::HashMap;
use std::rc::Rc;

use super::benchmark::{Benchmark, Task};
use super::program::Program;
use super::tree::{Colour, Input, Tree, coloured};

/// The numbers in order of size: 0, 1, -1, 2, -2.
fn number(rank: usize) -> i32 {
    let half = rank.div_ceil(2) as i32;
    if rank % 2 == 1 { half } else { -half }
}

fn rank(number: i32) -> usize {
    let twice = 2 * number.unsigned_abs() as usize;
    twice - usize::from(number > 0)
}

/// An input's size: 1 for each node, and each number's place in the order above.
pub(super) fn size(input: &Input) -> usize {
    let entries = input.trees.iter().flat_map(Tree::entries);
    let nodes: usize = entries.map(|(k, v)| 1 + rank(k) + rank(v)).sum();
    nodes + input.ints.iter().map(|&n| rank(n)).sum::<usize>()
}

/// What a red-black subtree has to be: how many black nodes are on each way down, and whether its
/// top may be red. None for a search tree's.
type Form = Option<(u32, bool)>;

/// Where a subtree's keys are, its size and its form.
type Place = (i32, i32, usize, Form);

/// Every valid tree of each size, kept, as larger ones hold them.
#[derive(Default)]
pub(super) struct Trees {
    /// Whether every value in them is 0.
    zeroes: bool,
    whole: HashMap<(usize, bool), Rc<Vec<Tree>>>,
    parts: HashMap<Place, Rc<Vec<Tree>>>,
}

impl Trees {
    /// Trees whose values are all 0.
    pub(super) fn of_zeroes() -> Self {
        Self {
            zeroes: true,
            ..Self::default()
        }
    }

    fn of(&mut self, size: usize, coloured: bool) -> Rc<Vec<Tree>> {
        if let Some(known) = self.whole.get(&(size, coloured)) {
            return known.clone();
        }
        let far = size as i32;
        // A red-black tree's top is black, and one `height` black nodes deep has as many nodes.
        let forms: Vec<Form> = match coloured {
            true => (0..=size as u32)
                .map(|height| Some((height, false)))
                .collect(),
            false => vec![None],
        };
        let each = forms
            .into_iter()
            .map(|form| self.part((-far, far, size, form)));
        let all = Rc::new(each.flat_map(|trees| trees.to_vec()).collect());
        self.whole.insert((size, coloured), Rc::clone(&all));
        all
    }

    fn part(&mut self, (low, high, size, form): Place) -> Rc<Vec<Tree>> {
        let far = size as i32;
        let place = (low.max(-far), high.min(far), size, form);
        if let Some(known) = self.parts.get(&place) {
            return known.clone();
        }
        let mut trees = Vec::new();
        if size == 0 {
            trees.extend(
                form.is_none_or(|(height, _)| height == 0)
                    .then_some(Tree::E),
            );
        } else {
            tops(form).for_each(|top| self.topped(place, top, &mut trees));
        }
        let trees = Rc::new(trees);
        self.parts.insert(place, Rc::clone(&trees));
        trees
    }

    /// The trees at `place` with a top of `colour`, its branches of `form`.
    fn topped(
        &mut self,
        (low, high, size, _): Place,
        (colour, form): (Option<Colour>, Form),
        trees: &mut Vec<Tree>,
    ) {
        for key in (low..=high).filter(|&key| rank(key) < size) {
            let left = size - 1 - rank(key);
            let values = if self.zeroes { 0 } else { left };
            let splits = (0..=values).flat_map(|value| (0..=left - value).map(move |l| (value, l)));
            for (value, on_left) in splits {
                let lefts = self.part((low, key - 1, on_left, form));
                let rights = self.part((key + 1, high, left - value - on_left, form));
                let pairs = lefts
                    .iter()
                    .flat_map(|l| rights.iter().map(move |r| (l, r)));
                trees.extend(pairs.map(|(l, r)| coloured(colour, l, (key, number(value)), r)));
            }
        }
    }
}

/// The tops a subtree of `form` may have, each with the form its branches then have.
fn tops(form: Form) -> impl Iterator<Item = (Option<Colour>, Form)> {
    let (height, may_be_red) = form.unwrap_or_default();
    let black = (height > 0).then(|| (Some(Colour::Black), Some((height - 1, true))));
    let red = may_be_red.then_some((Some(Colour::Red), Some((height, false))));
    let plain = form.is_none().then_some((None, None));
    [plain, red, black].into_iter().flatten()
}

/// Hands `see` every valid input of `shape` and `size`.
fn each(
    trees: &mut Trees,
    (shape, coloured): ((usize, usize), bool),
    size: usize,
    see: &mut impl FnMut(&Input),
) {
    let mut input = Input::new(&[], &[]);
    filled(trees, (shape, coloured), size, &mut input, see);
}

fn filled(
    trees: &mut Trees,
    (shape, coloured): ((usize, usize), bool),
    size: usize,
    input: &mut Input,
    see: &mut impl FnMut(&Input),
) {
    let (more_trees, more_ints) = (shape.0 - input.trees.len(), shape.1 - input.ints.len());
    let last = more_trees + more_ints == 1;
    for part in if last { size } else { 0 }..=size {
        if more_trees == 0 {
            input.ints.push(number(part));
            if last {
                see(input)
            } else {
                filled(trees, (shape, coloured), size - part, input, see)
            }
            input.ints.pop();
            continue;
        }
        for tree in trees.of(part, coloured).iter() {
            input.trees.push(tree.clone());
            if last {
                see(input)
            } else {
                filled(trees, (shape, coloured), size - part, input, see)
            }
            input.trees.pop();
        }
    }
}

/// Every failure of the smallest size up to `most` that has any.
pub(super) fn smallest(
    program: &Program,
    task: &Task<Input>,
    most: usize,
    trees: &mut Trees,
) -> Option<Vec<Input>> {
    (0..=most).find_map(|size| {
        let mut failures = Vec::new();
        each(
            trees,
            (task.shape(), program.coloured),
            size,
            &mut |input| {
                if !program.holds(task, input) {
                    failures.push(input.clone());
                }
            },
        );
        (!failures.is_empty()).then_some(failures)
    })
}
