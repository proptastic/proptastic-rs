//! Red-black trees: Okasaki's insert, and the delete Kahrs gave it, each written from its
//! description, with a bug planted in one place at a time. The bugs are the paper's by name; what
//! each does is worked out from its name and the answers the paper prints.

use std::cmp::Ordering::{Equal, Greater, Less};

use super::tree::Colour::{Black, Red};
use super::tree::{Colour, Node, Tree, coloured};

type Entry = (i32, i32);

fn red(left: &Tree, entry: Entry, right: &Tree) -> Tree {
    coloured(Some(Red), left, entry, right)
}

fn black(left: &Tree, entry: Entry, right: &Tree) -> Tree {
    coloured(Some(Black), left, entry, right)
}

/// `wrong` where the bug planted is `named`, else `right`.
fn miscoloured(bug: &str, named: &str, right: Colour, wrong: Colour) -> Option<Colour> {
    Some(if bug == named { wrong } else { right })
}

impl Tree {
    fn is(&self, colour: Colour) -> Option<&Node> {
        self.node().filter(|top| top.colour == Some(colour))
    }

    fn painted(&self, colour: Colour) -> Tree {
        match self.node() {
            None => Tree::E,
            Some(top) => coloured(Some(colour), &top.left, top.entry(), &top.right),
        }
    }

    /// Whether this is a red-black tree: in order, its top black, no red node under a red one,
    /// and as many black nodes on every way down.
    pub(super) fn balanced(&self) -> bool {
        self.is(Red).is_none() && self.in_order() && self.height().is_some()
    }

    /// How many black nodes are on each way down, if as many are on all, and no red node is under
    /// a red one.
    pub(super) fn height(&self) -> Option<u32> {
        let Some(top) = self.node() else {
            return Some(0);
        };
        let (left, right) = (top.left.height()?, top.right.height()?);
        let is_red = top.colour == Some(Red);
        let red_below = top.left.is(Red).or(top.right.is(Red)).is_some();
        (left == right && !(is_red && red_below)).then_some(left + u32::from(!is_red))
    }
}

pub(super) fn insert(bug: &str, entry: Entry, tree: &Tree) -> Tree {
    if bug == "insert_1" {
        return black(&Tree::E, entry, &Tree::E);
    }
    grown(bug, entry, tree).painted(Black)
}

/// `tree` with `entry` in it, its top perhaps red over a red node.
fn grown(bug: &str, (key, value): Entry, tree: &Tree) -> Tree {
    let Some(top) = tree.node() else {
        let colour = miscoloured(bug, "miscolor_insert", Red, Black);
        return coloured(colour, &Tree::E, (key, value), &Tree::E);
    };
    let (left, right, is_red) = (&top.left, &top.right, top.colour == Some(Red));
    let more = |side: &Tree| grown(bug, (key, value), side);
    match key.cmp(&top.key) {
        Less if is_red => red(&more(left), top.entry(), right),
        Less if bug == "no_balance_insert_1" => black(&more(left), top.entry(), right),
        Less => balance(bug, &more(left), top.entry(), right),
        Greater if bug == "insert_2" => coloured(top.colour, left, (top.key, value), right),
        Greater if is_red => red(left, top.entry(), &more(right)),
        // The printed answer needs more than no rebalancing: the branch's top is black too, as
        // when the whole insert goes on there, not its inner step.
        Greater if bug == "no_balance_insert_2" => {
            black(left, top.entry(), &insert(bug, (key, value), right))
        }
        Greater => balance(bug, left, top.entry(), &more(right)),
        Equal if bug == "insert_3" => tree.clone(),
        Equal => coloured(top.colour, left, (key, value), right),
    }
}

/// A black node over `left` and `right`, or, where one of them is a red node over a red one, the
/// three nodes as a red one over two black. The swaps are planted in the first case.
fn balance(bug: &str, left: &Tree, z: Entry, right: &Tree) -> Tree {
    if let Some(y) = left.is(Red) {
        if let Some(x) = y.left.is(Red) {
            let (a, mut b, mut c, mut d) = (&x.left, &x.right, &y.right, right);
            match bug {
                "swap_bc" => std::mem::swap(&mut b, &mut c),
                "swap_cd" => std::mem::swap(&mut c, &mut d),
                _ => {}
            }
            return red(&black(a, x.entry(), b), y.entry(), &black(c, z, d));
        }
        if let Some(x) = y.right.is(Red) {
            let first = black(&y.left, y.entry(), &x.left);
            return red(&first, x.entry(), &black(&x.right, z, right));
        }
    }
    if let Some(y) = right.is(Red) {
        if let Some(x) = y.left.is(Red) {
            let last = black(&x.right, y.entry(), &y.right);
            return red(&black(left, z, &x.left), x.entry(), &last);
        }
        if let Some(x) = y.right.is(Red) {
            let last = black(&x.left, x.entry(), &x.right);
            return red(&black(left, z, &y.left), y.entry(), &last);
        }
    }
    black(left, z, right)
}

/// `tree` without `key`; none where a bug left it a shape rebalancing has no case for.
pub(super) fn delete(bug: &str, key: i32, tree: &Tree) -> Option<Tree> {
    let colour = if bug == "miscolor_delete" { Red } else { Black };
    Some(without(bug, key, tree)?.painted(colour))
}

/// `tree` without `key`, one black node less deep where its top was black.
fn without(bug: &str, key: i32, tree: &Tree) -> Option<Tree> {
    let Some(top) = tree.node() else {
        return Some(Tree::E);
    };
    let side = match key.cmp(&top.key) {
        Equal => return join(bug, &top.left, &top.right),
        side if bug == "delete_5" => side.reverse(),
        side => side,
    };
    let (left, right) = (&top.left, &top.right);
    let shrunk = without(bug, key, if side == Less { left } else { right })?;
    match side {
        _ if bug == "delete_4" => Some(shrunk),
        Less if left.is(Black).is_some() => bal_left(bug, &shrunk, top.entry(), right),
        Less => Some(red(&shrunk, top.entry(), right)),
        _ if right.is(Black).is_some() => bal_right(bug, left, top.entry(), &shrunk),
        _ => Some(red(left, top.entry(), &shrunk)),
    }
}

/// `left`, one black node short, and `right` under one node.
fn bal_left(bug: &str, left: &Tree, x: Entry, right: &Tree) -> Option<Tree> {
    if left.is(Red).is_some() {
        return Some(red(&left.painted(Black), x, right));
    }
    if right.is(Black).is_some() {
        return Some(balance(bug, left, x, &right.painted(Red)));
    }
    let z = right.is(Red)?;
    let y = z.left.is(Black)?;
    // Painted red, `z`'s right branch gives up the black node its left one lost.
    let colour = miscoloured(bug, "miscolor_balLeft", Red, Black)?;
    let last = z.right.is(Black).map(|_| z.right.painted(colour))?;
    let rest = balance(bug, &y.right, z.entry(), &last);
    Some(red(&black(left, x, &y.left), y.entry(), &rest))
}

/// `left` and `right`, one black node short, under one node: [`bal_left`]'s mirror image.
fn bal_right(bug: &str, left: &Tree, z: Entry, right: &Tree) -> Option<Tree> {
    if right.is(Red).is_some() {
        return Some(red(left, z, &right.painted(Black)));
    }
    if left.is(Black).is_some() {
        return Some(balance(bug, &left.painted(Red), z, right));
    }
    let x = left.is(Red)?;
    let y = x.right.is(Black)?;
    let colour = miscoloured(bug, "miscolor_balRight", Red, Black)?;
    let first = x.left.is(Black).map(|_| x.left.painted(colour))?;
    let rest = balance(bug, &first, x.entry(), &y.left);
    Some(red(&rest, y.entry(), &black(&y.right, z, right)))
}

/// Two trees as deep as each other as one, every key of the first below the second's.
fn join(bug: &str, left: &Tree, right: &Tree) -> Option<Tree> {
    let (Some(a), Some(d)) = (left.node(), right.node()) else {
        return Some(if left.node().is_none() { right } else { left }.clone());
    };
    match (left.is(Red), right.is(Red)) {
        (None, Some(_)) => Some(red(&join(bug, left, &d.left)?, d.entry(), &d.right)),
        (Some(_), None) => Some(red(&a.left, a.entry(), &join(bug, &a.right, right)?)),
        (Some(_), Some(_)) => {
            let middle = join(bug, &a.right, &d.left)?;
            let colour = miscoloured(bug, "miscolor_join_1", Red, Black);
            Some(match middle.is(Red) {
                Some(m) => red(
                    &coloured(colour, &a.left, a.entry(), &m.left),
                    m.entry(),
                    &coloured(colour, &m.right, d.entry(), &d.right),
                ),
                None => red(&a.left, a.entry(), &red(&middle, d.entry(), &d.right)),
            })
        }
        (None, None) => {
            let middle = join(bug, &a.right, &d.left)?;
            let colour = miscoloured(bug, "miscolor_join_2", Black, Red);
            match middle.is(Red) {
                Some(m) => Some(red(
                    &coloured(colour, &a.left, a.entry(), &m.left),
                    m.entry(),
                    &coloured(colour, &m.right, d.entry(), &d.right),
                )),
                None => bal_left(
                    bug,
                    &a.left,
                    a.entry(),
                    &black(&middle, d.entry(), &d.right),
                ),
            }
        }
    }
}
