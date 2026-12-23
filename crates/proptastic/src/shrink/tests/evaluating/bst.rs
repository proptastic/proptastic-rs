//! Binary search trees, and the eight bugs of "How to Specify It!", each as its prose says but
//! for `insert_2`: see [`insert`].

use std::cmp::Ordering::{Equal, Greater, Less};

use super::tree::{Tree, node};

/// `tree` with `value` at `key`.
///
/// The prose's second bug inserts a duplicate, which would also break the trees' order. The
/// paper has no task where `insert_2` does, and its answers fail only where a key above a node's
/// is taken for the node's own, so that is the bug here.
pub(super) fn insert(bug: &str, (key, value): (i32, i32), tree: &Tree) -> Tree {
    let alone = || node(&Tree::E, (key, value), &Tree::E);
    let Some(top) = tree.node() else {
        return alone();
    };
    if bug == "insert_1" {
        return alone();
    }
    let grown = |side: &Tree| insert(bug, (key, value), side);
    match key.cmp(&top.key) {
        Less => node(&grown(&top.left), top.entry(), &top.right),
        Greater if bug != "insert_2" => node(&top.left, top.entry(), &grown(&top.right)),
        Equal if bug == "insert_3" => tree.clone(),
        _ => node(&top.left, (top.key, value), &top.right),
    }
}

pub(super) fn delete(bug: &str, key: i32, tree: &Tree) -> Tree {
    let Some(top) = tree.node() else {
        return Tree::E;
    };
    let side = match key.cmp(&top.key) {
        Equal => return join(&top.left, &top.right),
        side if bug == "delete_5" => side.reverse(),
        side => side,
    };
    let left = side == Less;
    let rest = delete(bug, key, if left { &top.left } else { &top.right });
    match () {
        () if bug == "delete_4" => rest,
        () if left => node(&rest, top.entry(), &top.right),
        () => node(&top.left, top.entry(), &rest),
    }
}

/// Two trees as one, every key of the first below the second's.
fn join(left: &Tree, right: &Tree) -> Tree {
    match (left.node(), right.node()) {
        (None, _) => right.clone(),
        (_, None) => left.clone(),
        (Some(a), Some(b)) => {
            let middle = join(&a.right, &b.left);
            node(&a.left, a.entry(), &node(&middle, b.entry(), &b.right))
        }
    }
}

/// Both trees' entries, the first's value where both have a key.
pub(super) fn union(bug: &str, one: &Tree, other: &Tree) -> Tree {
    let (Some(a), Some(b)) = (one.node(), other.node()) else {
        return if one.node().is_none() { other } else { one }.clone();
    };
    let both = |one: &Tree, other: &Tree| union(bug, one, other);
    let a_first = |between: &Tree| {
        let rest = node(&both(&a.right, between), b.entry(), &b.right);
        node(&a.left, a.entry(), &rest)
    };
    match (bug, a.key.cmp(&b.key)) {
        ("union_6", _) => a_first(&b.left),
        ("union_7", Less) => a_first(&b.left),
        ("union_8", Less) => {
            let above = node(&beyond(a.key, Greater, &b.left), b.entry(), &b.right);
            let left = both(&a.left, &beyond(a.key, Less, &b.left));
            node(&left, a.entry(), &both(&a.right, &above))
        }
        ("union_7" | "union_8", Greater) => both(other, one),
        _ => {
            let side = |side| beyond(a.key, side, other);
            let left = both(&a.left, &side(Less));
            node(&left, a.entry(), &both(&a.right, &side(Greater)))
        }
    }
}

/// The part of `tree` on one `side` of `key`.
fn beyond(key: i32, side: std::cmp::Ordering, tree: &Tree) -> Tree {
    let Some(top) = tree.node() else {
        return Tree::E;
    };
    let (left, right) = (beyond(key, side, &top.left), beyond(key, side, &top.right));
    match top.key.cmp(&key) {
        at if at == side => node(&left, top.entry(), &right),
        Less => right,
        Greater => left,
        Equal if side == Less => left,
        Equal => right,
    }
}
