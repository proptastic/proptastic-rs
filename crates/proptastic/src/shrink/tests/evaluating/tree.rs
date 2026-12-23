//! The trees the benchmark's programs keep: keys and values in order, each node with a colour in
//! a red-black tree and none in a search tree. Read from the paper's notation, and drawn by it.

use std::fmt;
use std::rc::Rc;

use crate::Arbitrary;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Arbitrary)]
pub(super) enum Colour {
    Red,
    Black,
}

/// Shared branches, as the searches rebuild millions of trees.
#[derive(Clone, PartialEq, Eq, Hash, Default)]
pub(super) enum Tree {
    #[default]
    E,
    T(Rc<Node>),
}

#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) struct Node {
    pub colour: Option<Colour>,
    pub left: Tree,
    pub key: i32,
    pub value: i32,
    pub right: Tree,
}

/// A node of a search tree.
pub(super) fn node(left: &Tree, (key, value): (i32, i32), right: &Tree) -> Tree {
    coloured(None, left, (key, value), right)
}

pub(super) fn coloured(
    colour: Option<Colour>,
    left: &Tree,
    (key, value): (i32, i32),
    right: &Tree,
) -> Tree {
    Tree::T(Rc::new(Node {
        colour,
        left: left.clone(),
        key,
        value,
        right: right.clone(),
    }))
}

impl Node {
    pub(super) fn entry(&self) -> (i32, i32) {
        (self.key, self.value)
    }
}

impl Tree {
    pub(super) fn node(&self) -> Option<&Node> {
        match self {
            Tree::E => None,
            Tree::T(node) => Some(node),
        }
    }

    pub(super) fn get(&self, key: i32) -> Option<i32> {
        let node = self.node()?;
        match key.cmp(&node.key) {
            std::cmp::Ordering::Less => node.left.get(key),
            std::cmp::Ordering::Equal => Some(node.value),
            std::cmp::Ordering::Greater => node.right.get(key),
        }
    }

    /// The entries, left to right.
    pub(super) fn entries(&self) -> Vec<(i32, i32)> {
        let mut all = Vec::new();
        self.gather(&mut all);
        all
    }

    fn gather(&self, all: &mut Vec<(i32, i32)>) {
        if let Some(node) = self.node() {
            node.left.gather(all);
            all.push(node.entry());
            node.right.gather(all);
        }
    }

    /// Whether every key is above the ones to its left: the order holds in each subtree exactly
    /// where it holds in the whole.
    pub(super) fn in_order(&self) -> bool {
        self.entries().windows(2).all(|pair| pair[0].0 < pair[1].0)
    }
}

/// As the paper prints one: `(T (B) (E) 0 0 (E))`, a search tree's with no colour.
impl fmt::Display for Tree {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Some(node) = self.node() else {
            return f.write_str("(E)");
        };
        let colour = match node.colour {
            None => "",
            Some(Colour::Red) => "(R) ",
            Some(Colour::Black) => "(B) ",
        };
        let (left, key, value, right) = (&node.left, node.key, node.value, &node.right);
        write!(f, "(T {colour}{left} {key} {value} {right})")
    }
}

/// What a property is given: its trees, then its numbers.
#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) struct Input {
    pub trees: Vec<Tree>,
    pub ints: Vec<i32>,
}

impl Input {
    pub(super) fn new(trees: &[&Tree], ints: &[i32]) -> Self {
        Self {
            trees: trees.iter().map(|&tree| tree.clone()).collect(),
            ints: ints.to_vec(),
        }
    }

    /// The input the paper prints as `text`.
    pub(super) fn read(text: &str) -> Self {
        let spaced = text
            .replace('(', " ( ")
            .replace(')', " ) ")
            .replace(',', " ");
        let mut words: Vec<&str> = spaced.split_whitespace().rev().collect();
        // A property of one tree alone prints it bare; any other prints a tuple.
        let bare = text.starts_with("(T");
        if !bare {
            words.pop();
        }
        let (mut trees, mut ints) = (Vec::new(), Vec::new());
        while let Some(&word) = words.last().filter(|&&word| word != ")") {
            if word == "(" {
                trees.push(read_tree(&mut words));
            } else {
                ints.push(word.parse().unwrap());
                words.pop();
            }
        }
        Self { trees, ints }
    }
}

/// The tree at the end of `words`, which are in reverse, taken off them.
fn read_tree(words: &mut Vec<&str>) -> Tree {
    assert_eq!(words.pop(), Some("("));
    let tree = if words.pop() == Some("E") {
        Tree::E
    } else {
        let colour = read_colour(words);
        let left = read_tree(words);
        let mut int = || words.pop().unwrap().parse().unwrap();
        let entry = (int(), int());
        coloured(colour, &left, entry, &read_tree(words))
    };
    assert_eq!(words.pop(), Some(")"));
    tree
}

fn read_colour(words: &mut Vec<&str>) -> Option<Colour> {
    let colour = match words[words.len() - 2] {
        "R" => Colour::Red,
        "B" => Colour::Black,
        _ => return None,
    };
    words.truncate(words.len() - 3);
    Some(colour)
}

impl fmt::Display for Input {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let trees = self.trees.iter().map(ToString::to_string);
        let parts: Vec<String> = trees
            .chain(self.ints.iter().map(ToString::to_string))
            .collect();
        match &parts[..] {
            [only] => f.write_str(only),
            _ => write!(f, "({})", parts.join(",")),
        }
    }
}

impl fmt::Debug for Input {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self}")
    }
}

impl fmt::Debug for Tree {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self}")
    }
}
