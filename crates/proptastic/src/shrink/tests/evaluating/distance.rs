//! How far apart two inputs are: the fewest labels to change, add or take out to turn one's tree
//! into the other's (Zhang and Shasha's tree edit distance, 1989), each edit costing 1.

use super::tree::{Colour, Input, Tree};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Label {
    Input,
    Node,
    Empty,
    Colour(Colour),
    Number(i32),
    /// A term's or a type's constructor.
    Word(&'static str),
}

/// What has a tree of labels to compare.
pub(super) trait Labels {
    /// Adds its labels to `all`.
    fn label(&self, all: &mut Labelled);
}

/// A labelled tree as its labels, children before parents, and for each the place of the first
/// leaf under it.
#[derive(Default)]
pub(super) struct Labelled {
    labels: Vec<Label>,
    first_leaf: Vec<usize>,
}

impl Labelled {
    fn of(input: &impl Labels) -> Self {
        let mut all = Self::default();
        input.label(&mut all);
        all
    }

    /// Adds the constructor `word`, over what `parts` adds.
    pub(super) fn word(&mut self, word: &'static str, parts: impl FnOnce(&mut Self)) {
        let from = self.labels.len();
        parts(self);
        self.parent(from, Label::Word(word));
    }

    pub(super) fn number(&mut self, n: i32) {
        self.leaf(Label::Number(n));
    }

    fn tree(&mut self, tree: &Tree) {
        let Some(node) = tree.node() else {
            return self.leaf(Label::Empty);
        };
        let from = self.labels.len();
        if let Some(colour) = node.colour {
            self.leaf(Label::Colour(colour));
        }
        self.tree(&node.left);
        self.leaf(Label::Number(node.key));
        self.leaf(Label::Number(node.value));
        self.tree(&node.right);
        self.parent(from, Label::Node);
    }

    fn leaf(&mut self, label: Label) {
        self.parent(self.labels.len(), label);
    }

    fn parent(&mut self, first_leaf: usize, label: Label) {
        self.labels.push(label);
        self.first_leaf.push(first_leaf);
    }

    /// The places whose subtree starts at a leaf no later place's does: the only ones whose
    /// distances have to be worked out from nothing.
    fn key_roots(&self) -> Vec<usize> {
        let last = |&at: &usize| !self.first_leaf[at + 1..].contains(&self.first_leaf[at]);
        (0..self.labels.len()).filter(last).collect()
    }
}

impl Labels for Input {
    fn label(&self, all: &mut Labelled) {
        self.trees.iter().for_each(|tree| all.tree(tree));
        self.ints.iter().for_each(|&n| all.number(n));
        all.parent(0, Label::Input);
    }
}

/// The tree edit distance between `one` and `other`.
pub(super) fn distance<I: Labels>(one: &I, other: &I) -> usize {
    let (a, b) = (Labelled::of(one), Labelled::of(other));
    let mut trees = vec![vec![0; b.labels.len()]; a.labels.len()];
    for &i in &a.key_roots() {
        for &j in &b.key_roots() {
            forests((&a, i), (&b, j), &mut trees);
        }
    }
    trees[a.labels.len() - 1][b.labels.len() - 1]
}

/// Fills in `trees` for each pair of subtrees that start where those at `i` and `j` do.
fn forests((a, i): (&Labelled, usize), (b, j): (&Labelled, usize), trees: &mut [Vec<usize>]) {
    let (from_a, from_b) = (a.first_leaf[i], b.first_leaf[j]);
    let (rows, columns) = (i - from_a + 2, j - from_b + 2);
    // The distance between the first `x` places of one and the first `y` of the other.
    let mut forest = vec![vec![0; columns]; rows];
    for (x, row) in forest.iter_mut().enumerate() {
        row[0] = x;
    }
    forest[0] = (0..columns).collect();
    for x in 1..rows {
        for y in 1..columns {
            let (at, to) = (from_a + x - 1, from_b + y - 1);
            let least = (forest[x - 1][y] + 1).min(forest[x][y - 1] + 1);
            let whole = a.first_leaf[at] == from_a && b.first_leaf[to] == from_b;
            let kept = if whole {
                forest[x - 1][y - 1] + usize::from(a.labels[at] != b.labels[to])
            } else {
                forest[a.first_leaf[at] - from_a][b.first_leaf[to] - from_b] + trees[at][to]
            };
            forest[x][y] = least.min(kept);
            if whole {
                trees[at][to] = forest[x][y];
            }
        }
    }
}

#[test]
fn distances_count_the_labels_that_change() {
    let apart = |one: &str, other: &str| distance(&Input::read(one), &Input::read(other));
    assert_eq!(apart("((T (E) 0 0 (E)),1)", "((T (E) 0 0 (E)),1)"), 0);
    assert_eq!(apart("((T (E) 0 0 (E)),1)", "((T (E) 0 0 (E)),2)"), 1);
    // The empty tree's label becomes the node's, and four more are added.
    assert_eq!(apart("((E),1)", "((T (E) 0 0 (E)),1)"), 4);
    // A node taken out from between two others leaves the one below in its place.
    let chain = "((T (E) 0 0 (T (E) 1 0 (T (E) 2 0 (E)))),0)";
    assert_eq!(apart(chain, "((T (E) 0 0 (T (E) 2 0 (E))),0)"), 4);
    // Mirror images are apart, though they're one size: one node goes and another comes.
    let left = "((T (T (E) 0 0 (E)) 1 0 (E)),0)";
    assert_eq!(apart(left, "((T (E) 0 0 (T (E) 1 0 (E))),0)"), 2);
    let black = "((T (B) (E) 0 0 (E)),0)";
    assert_eq!(apart(black, "((T (R) (E) 0 0 (E)),0)"), 1);
}
