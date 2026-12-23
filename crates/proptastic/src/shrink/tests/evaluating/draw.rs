//! The trees drawn three ways, each as a person would write it with proptastic's own domains, and
//! the choices that draw a given tree, to tell whether shrinking could have reached it.

use proptastic_files::choices::{Choice, Choices};

use super::program::Program;
use super::tree::{Colour, Input, Tree, coloured, node};
use crate::attempt::caught;
use crate::domains::Integers;
use crate::{Arbitrary, Domain, IntoDomain, Source, any, domain, integers, lists, recursive_from};

/// How a property's trees are drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Way {
    /// Any tree, by its type: the property's precondition rejects one that isn't valid.
    Any,
    /// Valid trees only, each key within the ones above it.
    Valid,
    /// Whatever a list of inserts makes of an empty tree.
    Built,
}

/// A search tree's type as a person has it, whose `Arbitrary` draws its trees.
#[derive(Debug, Arbitrary)]
enum AnyBst {
    E,
    T(Box<AnyBst>, i32, i32, Box<AnyBst>),
}

impl From<AnyBst> for Tree {
    fn from(tree: AnyBst) -> Self {
        match tree {
            AnyBst::E => Tree::E,
            AnyBst::T(left, k, v, right) => node(&(*left).into(), (k, v), &(*right).into()),
        }
    }
}

/// A red-black tree's type as a person has it.
#[derive(Debug, Arbitrary)]
enum AnyRbt {
    E,
    T(Colour, Box<AnyRbt>, i32, i32, Box<AnyRbt>),
}

impl From<AnyRbt> for Tree {
    fn from(tree: AnyRbt) -> Self {
        match tree {
            AnyRbt::E => Tree::E,
            AnyRbt::T(colour, left, k, v, right) => {
                coloured(Some(colour), &(*left).into(), (k, v), &(*right).into())
            }
        }
    }
}

/// How many levels a valid search tree is drawn down to.
const LEVELS: u32 = 5;

/// How likely a valid search tree goes on at each branch: some 8 nodes in all.
const GROWS: f64 = 0.7;

fn trees(program: &'static Program, way: Way) -> Box<dyn Domain<Tree>> {
    match way {
        Way::Any if program.coloured => Box::new(any::<AnyRbt>().map(Tree::from)),
        Way::Any => Box::new(any::<AnyBst>().map(Tree::from)),
        Way::Valid if program.coloured => Box::new(domain(|source: &mut Source| {
            let height = source.draw(integers::<u32>().at_most(TALLEST));
            source.draw(valid_rbt(height))
        })),
        Way::Valid => Box::new(valid_bst()),
        Way::Built => {
            let entries = lists((integers::<i32>(), integers::<i32>()));
            Box::new(entries.map(|entries: Vec<_>| built(program, &entries)))
        }
    }
}

/// The least and the most a key may be; the first past the second where none is left.
type Room = (i64, i64);

const ALL: Room = (i32::MIN as i64, i32::MAX as i64);

fn key((low, high): Room) -> Integers<i32> {
    integers().at_least(low as i32).at_most(high as i32)
}

/// A search tree, each branch told the room for its keys and how many levels are left.
fn valid_bst() -> impl Domain<Tree> {
    recursive_from((ALL, LEVELS), |((low, high), levels), inner| {
        domain(move |source: &mut Source| {
            if low > high || levels == 0 || !source.flag(GROWS) {
                return Tree::E;
            }
            let entry = (source.draw(key((low, high))), source.draw(integers()));
            let at = i64::from(entry.0);
            let left = source.draw(inner(((low, at - 1), levels - 1)));
            node(
                &left,
                entry,
                &source.draw(inner(((at + 1, high), levels - 1))),
            )
        })
    })
}

/// The most black nodes on a way down a valid red-black tree.
const TALLEST: u32 = 3;

/// The room for the key over two branches with `height` black nodes on each way down, which hold
/// at least `2^height - 1` keys each.
fn middle((low, high): Room, height: u32) -> Room {
    let least = (1 << height) - 1;
    (low + least, high - least)
}

/// A red-black tree with `height` black nodes on each way down, each branch told the room for its
/// keys, its own height and whether its top may be red, which it is only where a red one fits.
fn valid_rbt(height: u32) -> impl Domain<Tree> {
    recursive_from(
        (ALL, (height, false)),
        |(room, (height, may_be_red)), inner| {
            domain(move |source: &mut Source| {
                let over = middle(room, height);
                let is_red = may_be_red && over.0 <= over.1 && source.flag(0.5);
                if !is_red && height == 0 {
                    return Tree::E;
                }
                let (colour, below) = below(is_red, height);
                let within = middle(room, below.0);
                let entry = (source.draw(key(within)), source.draw(integers()));
                let at = i64::from(entry.0);
                let left = source.draw(inner(((room.0, at - 1), below)));
                let right = source.draw(inner(((at + 1, room.1), below)));
                coloured(Some(colour), &left, entry, &right)
            })
        },
    )
}

/// A top's colour, and what its branches are to be.
fn below(is_red: bool, height: u32) -> (Colour, (u32, bool)) {
    match is_red {
        true => (Colour::Red, (height, false)),
        false => (Colour::Black, (height - 1, true)),
    }
}

/// The entries put into an empty tree one by one, by the insert with no bug.
fn built(program: &Program, entries: &[(i32, i32)]) -> Tree {
    entries.iter().fold(Tree::E, |tree, &entry| {
        (program.insert)("", entry, &tree).unwrap()
    })
}

/// What a property of `shape` is given, its trees drawn by `way`: several draws, as its own
/// arguments would be.
pub(super) fn inputs(
    program: &'static Program,
    way: Way,
    shape: (usize, usize),
) -> Box<dyn Domain<Input>> {
    let tree = || trees(program, way);
    let int = integers::<i32>;
    macro_rules! drawn {
        ($domains:expr, |$($t:ident)+; $($n:ident)*|) => {
            Box::new($domains.into_domain().map(|($($t,)+ $($n,)*)| {
                Input { trees: vec![$($t),+], ints: vec![$($n),*] }
            }))
        };
    }
    match shape {
        (1, 0) => Box::new(tree().map(|t| Input {
            trees: vec![t],
            ints: vec![],
        })),
        (1, 1) => drawn!((tree(), int()), |t; a|),
        (1, 2) => drawn!((tree(), int(), int()), |t; a b|),
        (1, 3) => drawn!((tree(), int(), int(), int()), |t; a b c|),
        (1, 4) => drawn!((tree(), int(), int(), int(), int()), |t; a b c d|),
        (2, 0) => drawn!((tree(), tree()), |t u;|),
        (2, 1) => drawn!((tree(), tree(), int()), |t u; a|),
        (2, 2) => drawn!((tree(), tree(), int(), int()), |t u; a b|),
        (3, 0) => drawn!((tree(), tree(), tree()), |t u w;|),
        _ => panic!("no property is given {shape:?}"),
    }
}

/// The simplest choices that draw `input`, its trees by `way`, if any do.
pub(super) fn choices_of(program: &'static Program, way: Way, input: &Input) -> Option<Choices> {
    let domain = inputs(program, way, (input.trees.len(), input.ints.len()));
    let mut spelled = vec![Vec::new()];
    for tree in &input.trees {
        let ways = spellings(program, way, tree);
        let with = |start: &Vec<u64>| {
            ways.iter()
                .map(|more| [&start[..], more].concat())
                .collect()
        };
        spelled = spelled
            .iter()
            .flat_map(|start| -> Vec<_> { with(start) })
            .collect();
    }
    let ints: Vec<u64> = input
        .ints
        .iter()
        .map(|&n| spelled_int(&integers(), n))
        .collect();
    let all = spelled
        .into_iter()
        .filter_map(|start| replayed(&domain, &read_as(&[start, ints.clone()].concat())));
    all.filter(|(found, _)| found == input)
        .map(|(_, choices)| choices)
        .min_by(shortlex)
}

/// Choices of `values`, each to be read under the bound it's drawn with.
pub(in crate::shrink::tests) fn read_as(values: &[u64]) -> Choices {
    let bound = u64::MAX;
    let choices = values.iter().map(|&value| Choice { value, bound });
    Choices::from(choices.collect::<Vec<_>>())
}

pub(in crate::shrink::tests) fn shortlex(a: &Choices, b: &Choices) -> std::cmp::Ordering {
    let key = |choices: &Choices| {
        let values: Vec<u64> = choices
            .choices()
            .iter()
            .map(|choice| choice.value)
            .collect();
        (values.len(), values)
    };
    key(a).cmp(&key(b))
}

fn spelled_int(domain: &Integers<i32>, n: i32) -> u64 {
    domain.plain_choices(&n).unwrap()[0]
}

/// Every run of choices `way` might draw `tree` from.
fn spellings(program: &Program, way: Way, tree: &Tree) -> Vec<Vec<u64>> {
    match way {
        Way::Any => vec![any_spelled(tree)],
        Way::Valid if program.coloured => {
            let height = tree.height().unwrap();
            let rest = valid_rbt_spelled(tree, ALL, (height, false));
            vec![[vec![u64::from(height)], rest].concat()]
        }
        Way::Valid => vec![valid_bst_spelled(tree, ALL)],
        Way::Built => orders(&tree.entries())
            .into_iter()
            .filter(|order| built(program, order) == *tree)
            .map(|order| built_spelled(&order))
            .collect(),
    }
}

fn any_spelled(tree: &Tree) -> Vec<u64> {
    let Some(top) = tree.node() else {
        return vec![0];
    };
    let colour = top.colour.map(|colour| u64::from(colour == Colour::Black));
    let entry = [top.key, top.value].map(|n| spelled_int(&integers(), n));
    let (left, right) = (any_spelled(&top.left), any_spelled(&top.right));
    let start: Vec<u64> = [1].into_iter().chain(colour).collect();
    [&start[..], &left, &entry, &right].concat()
}

fn valid_bst_spelled(tree: &Tree, (low, high): Room) -> Vec<u64> {
    let Some(top) = tree.node() else {
        // No room, no choice.
        return if low > high { vec![] } else { vec![0] };
    };
    let at = i64::from(top.key);
    let start = [
        1,
        spelled_int(&key((low, high)), top.key),
        spelled_int(&integers(), top.value),
    ];
    let left = valid_bst_spelled(&top.left, (low, at - 1));
    [
        &start[..],
        &left,
        &valid_bst_spelled(&top.right, (at + 1, high)),
    ]
    .concat()
}

fn valid_rbt_spelled(tree: &Tree, room: Room, (height, may_be_red): (u32, bool)) -> Vec<u64> {
    let top = tree.node();
    let is_red = top.is_some_and(|top| top.colour == Some(Colour::Red));
    let over = middle(room, height);
    let flag = (may_be_red && over.0 <= over.1).then_some(u64::from(is_red));
    let mut spelled: Vec<u64> = flag.into_iter().collect();
    if let Some(top) = top {
        let (_, below) = below(is_red, height);
        spelled.push(spelled_int(&key(middle(room, below.0)), top.key));
        spelled.push(spelled_int(&integers(), top.value));
        let at = i64::from(top.key);
        spelled.extend(valid_rbt_spelled(&top.left, (room.0, at - 1), below));
        spelled.extend(valid_rbt_spelled(&top.right, (at + 1, room.1), below));
    }
    spelled
}

fn built_spelled(entries: &[(i32, i32)]) -> Vec<u64> {
    let int = |n| spelled_int(&integers(), n);
    let each = entries.iter().flat_map(|&(k, v)| [1, int(k), int(v)]);
    each.chain([0]).collect()
}

/// Every order of `entries`.
fn orders(entries: &[(i32, i32)]) -> Vec<Vec<(i32, i32)>> {
    if entries.is_empty() {
        return vec![vec![]];
    }
    let from = |first: usize| {
        let mut rest = entries.to_vec();
        let first = rest.remove(first);
        orders(&rest)
            .into_iter()
            .map(move |rest| [vec![first], rest].concat())
    };
    (0..entries.len()).flat_map(from).collect()
}

/// What `choices` draw, with the choices it read; none where the domain rejects them.
pub(in crate::shrink::tests) fn replayed<T>(
    domain: &impl Domain<T>,
    choices: &Choices,
) -> Option<(T, Choices)> {
    let mut source = Source::replay(choices);
    let value = caught(|| source.draw(domain)).ok()?;
    Some((value, source.choices()))
}
