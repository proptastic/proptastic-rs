//! What a benchmark's program is, and the properties the tasks break, from "How to Specify It!".

use proptastic_files::choices::Choices;

use super::benchmark::{Benchmark, Task};
use super::draw::Way;
use super::search::Trees;
use super::tree::{Input, Tree};
use super::{bst, draw, rbt, search};
use crate::Domain;

/// A program under test: its tasks, its operations with a bug planted, none where the bug leaves
/// a tree an operation has no case for, which fails, and its trees drawn.
pub(super) struct Program {
    pub name: &'static str,
    /// The paper's tasks, one a line: the property, the bug and the smallest failure it prints.
    pub tasks: &'static str,
    /// The smallest failures of the tasks the paper prints none for, every one of the smallest
    /// size, one a line, as [`super::search`] found them.
    pub ours: &'static str,
    pub insert: fn(&str, (i32, i32), &Tree) -> Option<Tree>,
    pub delete: fn(&str, i32, &Tree) -> Option<Tree>,
    pub union: fn(&str, &Tree, &Tree) -> Tree,
    pub valid: fn(&Tree) -> bool,
    /// Whether its trees are red-black ones, their nodes coloured.
    pub coloured: bool,
}

pub(super) const BST: Program = Program {
    name: "bst",
    tasks: include_str!("bst.txt"),
    ours: "",
    insert: |bug, entry, tree| Some(bst::insert(bug, entry, tree)),
    delete: |bug, key, tree| Some(bst::delete(bug, key, tree)),
    union: bst::union,
    valid: Tree::in_order,
    coloured: false,
};

pub(super) const RBT: Program = Program {
    name: "rbt",
    tasks: include_str!("rbt.txt"),
    ours: include_str!("rbt-ours.txt"),
    insert: |bug, entry, tree| Some(rbt::insert(bug, entry, tree)),
    delete: rbt::delete,
    union: |_, _, _| unreachable!("no red-black task joins two trees"),
    valid: Tree::balanced,
    coloured: true,
};

impl Benchmark for Program {
    type Input = Input;
    type Way = Way;
    type Known = Trees;
    const EVERYDAY: usize = 4;

    fn name(&self) -> &'static str {
        self.name
    }

    fn tasks(&self) -> Vec<Task<Input>> {
        let lines = self.tasks.lines();
        lines.map(|line| Task::read(line, Input::read)).collect()
    }

    fn inputs(&'static self, way: Way, task: &Task<Input>) -> Box<dyn Domain<Input>> {
        draw::inputs(self, way, task.shape())
    }

    fn choices_of(&'static self, way: Way, _: &Task<Input>, input: &Input) -> Option<Choices> {
        draw::choices_of(self, way, input)
    }

    fn valid(&self, _: &Task<Input>, input: &Input) -> bool {
        input.trees.iter().all(self.valid)
    }

    fn holds(&self, task: &Task<Input>, input: &Input) -> bool {
        self.judged(task, input).unwrap_or(false)
    }

    fn size(&self, input: &Input) -> usize {
        search::size(input)
    }

    fn smallest(&self, task: &Task<Input>, most: usize, trees: &mut Trees) -> Option<Vec<Input>> {
        search::smallest(self, task, most, trees)
    }

    fn ours(&self, task: &Task<Input>) -> Vec<Input> {
        let all = self.ours.lines().map(|line| Task::read(line, Input::read));
        all.filter(|one| (one.property, one.bug) == (task.property, task.bug))
            .filter_map(|one| one.printed)
            .collect()
    }
}

impl Program {
    fn judged(&self, task: &Task<Input>, input: &Input) -> Option<bool> {
        let bug = task.bug;
        let insert = |k: i32, v: i32, t: &Tree| (self.insert)(bug, (k, v), t);
        let delete = |k: i32, t: &Tree| (self.delete)(bug, k, t);
        let union = |t: &Tree, u: &Tree| (self.union)(bug, t, u);
        let alike = |t: &Tree, u: &Tree| t.entries() == u.entries();
        Some(match (task.property, &input.trees[..], &input.ints[..]) {
            ("InsertValid", [t], &[k, v]) => (self.valid)(&insert(k, v, t)?),
            ("DeleteValid", [t], &[k]) => (self.valid)(&delete(k, t)?),
            ("UnionValid", [t, u], []) => (self.valid)(&union(t, u)),
            ("InsertPost", [t], &[k, other, v]) => {
                let kept = if k == other { Some(v) } else { t.get(other) };
                insert(k, v, t)?.get(other) == kept
            }
            ("DeletePost", [t], &[k, other]) => {
                delete(k, t)?.get(other) == t.get(other).filter(|_| k != other)
            }
            ("UnionPost", [t, u], &[k]) => union(t, u).get(k) == t.get(k).or_else(|| u.get(k)),
            ("InsertModel", [t], &[k, v]) => insert(k, v, t)?.entries() == with(t, k, Some(v)),
            ("DeleteModel", [t], &[k]) => delete(k, t)?.entries() == with(t, k, None),
            ("UnionModel", [t, u], []) => union(t, u).entries() == merged(t, u),
            ("InsertInsert", [t], &[k, l, v, w]) => {
                let once = insert(k, v, t)?;
                let expected = if k == l { once } else { insert(l, w, &once)? };
                alike(&insert(k, v, &insert(l, w, t)?)?, &expected)
            }
            ("InsertDelete", [t], &[k, l, v]) => {
                let once = insert(k, v, t)?;
                let expected = if k == l { once } else { delete(l, &once)? };
                alike(&insert(k, v, &delete(l, t)?)?, &expected)
            }
            ("InsertUnion", [t, u], &[k, v]) => {
                alike(&insert(k, v, &union(t, u))?, &union(&insert(k, v, t)?, u))
            }
            ("DeleteInsert", [t], &[k, l, v]) => {
                let once = delete(k, t)?;
                let expected = if k == l { once } else { insert(l, v, &once)? };
                alike(&delete(k, &insert(l, v, t)?)?, &expected)
            }
            ("DeleteDelete", [t], &[k, l]) => {
                alike(&delete(k, &delete(l, t)?)?, &delete(l, &delete(k, t)?)?)
            }
            ("DeleteUnion", [t, u], &[k]) => alike(
                &delete(k, &union(t, u))?,
                &union(&delete(k, t)?, &delete(k, u)?),
            ),
            ("UnionDeleteInsert", [t, u], &[k, v]) => alike(
                &union(&delete(k, t)?, &insert(k, v, u)?),
                &insert(k, v, &union(t, u))?,
            ),
            ("UnionUnionIdem", [t], []) => alike(&union(t, t), t),
            // The one property that asks for the same shape too.
            ("UnionUnionAssoc", [t, u, w], []) => union(&union(t, u), w) == union(t, &union(u, w)),
            _ => panic!("{} isn't given {input}", task.property),
        })
    }
}

/// `tree`'s entries, `key`'s taken out, then put in with `value`, if any.
fn with(tree: &Tree, key: i32, value: Option<i32>) -> Vec<(i32, i32)> {
    let mut entries = tree.entries();
    entries.retain(|entry| entry.0 != key);
    entries.extend(value.map(|value| (key, value)));
    entries.sort_unstable();
    entries
}

/// Both trees' entries in order, the first's where both have a key.
fn merged(one: &Tree, other: &Tree) -> Vec<(i32, i32)> {
    let mut entries = one.entries();
    let more = other.entries().into_iter();
    entries.extend(more.filter(|entry| one.get(entry.0).is_none()));
    entries.sort_unstable();
    entries
}

impl Task<Input> {
    /// How many trees and numbers the property is given.
    pub(super) fn shape(&self) -> (usize, usize) {
        match self.property {
            "UnionUnionIdem" => (1, 0),
            "UnionValid" | "UnionModel" => (2, 0),
            "UnionUnionAssoc" => (3, 0),
            "DeleteValid" | "DeleteModel" => (1, 1),
            "UnionPost" | "DeleteUnion" => (2, 1),
            "InsertUnion" | "UnionDeleteInsert" => (2, 2),
            "InsertValid" | "InsertModel" | "DeletePost" | "DeleteDelete" => (1, 2),
            "InsertInsert" => (1, 4),
            _ => (1, 3),
        }
    }
}
