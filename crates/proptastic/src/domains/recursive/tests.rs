use std::collections::BTreeSet;

use proptastic_files::choices::Choices;

use super::*;
use crate::checker::now;
use crate::shrink::{Ran, Replaying, Shrunk};
use crate::shrinking::shrunk_related;
use crate::{domain, domain_of, integers, lists};

#[derive(Debug, Clone, PartialEq)]
enum Expr {
    Num(i32),
    Add(Box<Expr>, Box<Expr>),
}

impl Expr {
    fn depth(&self) -> usize {
        match self {
            Self::Num(_) => 0,
            Self::Add(left, right) => 1 + left.depth().max(right.depth()),
        }
    }

    fn holds(&self, wanted: i32) -> bool {
        match self {
            Self::Num(number) => *number == wanted,
            Self::Add(left, right) => left.holds(wanted) || right.holds(wanted),
        }
    }
}

fn add(left: Expr, right: Expr) -> Expr {
    Expr::Add(Box::new(left), Box::new(right))
}

fn sums() -> Recursive<Expr> {
    recursive(integers::<i32>().map(Expr::Num), |inner| {
        domain_of((inner.clone(), inner), |(left, right)| add(left, right))
    })
}

fn parsed(text: &str) -> Choices {
    Choices::parse(text).unwrap()
}

fn replayed<T>(domain: &impl Domain<T>, text: &str) -> T {
    domain.draw(&mut Source::replay(&parsed(text)))
}

fn drawn<T>(domain: &impl Domain<T>, count: u64) -> Vec<T> {
    (0..count)
        .map(|seed| domain.draw(&mut Source::random(seed)))
        .collect()
}

#[test]
fn a_leaf_is_the_simplest_and_a_branch_holds_more() {
    assert_eq!(replayed(&sums(), "0/1 0/9"), Expr::Num(0));
    let one_and_two = add(Expr::Num(1), Expr::Num(2));
    assert_eq!(replayed(&sums(), "1/1 0/1 1/9 0/1 3/9"), one_and_two);
}

#[test]
fn every_depth_up_to_four_is_drawn_and_none_below() {
    let depths: BTreeSet<usize> = drawn(&sums(), 2_000).iter().map(Expr::depth).collect();
    assert_eq!(depths, BTreeSet::from([0, 1, 2, 3, 4]));
}

#[test]
fn a_value_goes_on_less_often_the_deeper_it_is() {
    let depths: Vec<usize> = drawn(&sums(), 4_000).iter().map(Expr::depth).collect();
    // Three in four hold others at the top; of the 4,000, one in four is a leaf.
    let leaves = depths.iter().filter(|&&depth| depth == 0).count();
    assert!((900..1_100).contains(&leaves), "{leaves}");
}

#[test]
fn a_list_of_branches_stays_small() {
    // How many leaves a list of lists, and so on, has.
    let leaves = recursive(integers::<i32>().map(|_| 1), |inner| {
        lists(inner).map(|each| each.iter().sum::<usize>())
    });
    let all: usize = drawn(&leaves, 1_000).iter().sum();
    assert!((5_000..200_000).contains(&all), "{all}");
}

#[test]
fn a_rule_that_never_ends_says_so() {
    let endless = recursive_from(1, |told: i32, inner| inner(told + 1));
    let endless: Recursive<i32> = endless;
    let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        replayed(&endless, "");
    }));
    let message = panicked.unwrap_err();
    assert_eq!(
        message.downcast_ref::<String>().unwrap(),
        "proptastic: recursive_from() went 100 branches deep, and was told 101 there: draw a \
         value with no branches once what it's told runs out"
    );
}

/// A node of a red-black tree.
#[derive(Debug, Clone)]
struct Node {
    red: bool,
    key: i32,
    branches: Vec<Node>,
}

impl Node {
    fn size(&self) -> usize {
        1 + self.branches.iter().map(Self::size).sum::<usize>()
    }

    fn has(&self, wanted: i32) -> bool {
        self.key == wanted || self.branches.iter().any(|each| each.has(wanted))
    }

    /// Whether `wanted` is somewhere below a red node.
    fn below_red(&self, wanted: i32) -> bool {
        let below = |each: &Self| (self.red && each.has(wanted)) || each.below_red(wanted);
        self.branches.iter().any(below)
    }

    fn keys(&self) -> Vec<i32> {
        let (before, after): (Vec<_>, Vec<_>) =
            self.branches.iter().partition(|each| each.key < self.key);
        let below = |each: Vec<&Self>| each.into_iter().flat_map(Self::keys).collect::<Vec<_>>();
        [below(before), vec![self.key], below(after)].concat()
    }

    fn red_below_red(&self) -> bool {
        let both = |each: &Self| (self.red && each.red) || each.red_below_red();
        self.branches.iter().any(both)
    }
}

/// What a branch is told: its keys, the black nodes on every way down, and whether it may be red.
#[derive(Debug, Clone, Copy)]
struct Told {
    low: i32,
    high: i32,
    black: u32,
    may_be_red: bool,
}

/// A red-black tree, or none, up to three black nodes high, as `shrinks.recursive` in the contract
/// says it's drawn.
fn balanced() -> impl Domain<Option<Node>> {
    integers::<u32>().at_most(3).flat_map(|height| {
        let top = Told {
            low: -1000,
            high: 1000,
            black: height,
            may_be_red: false,
        };
        recursive_from(top, |told, inner| {
            domain(move |source| node(source, told, &*inner))
        })
    })
}

fn node(
    source: &mut Source,
    told: Told,
    inner: &dyn Fn(Told) -> Recursive<Option<Node>>,
) -> Option<Node> {
    let room = |black: u32| (1 << black) - 1;
    let fits = told.low + room(told.black) <= told.high - room(told.black);
    let red = told.may_be_red && fits && source.draw(crate::booleans());
    if !red && told.black == 0 {
        return None;
    }
    let black = if red { told.black } else { told.black - 1 };
    let may_be_red = !red;
    let key = source.draw(told.low + room(black)..=told.high - room(black));
    let left = source.draw(inner(Told {
        high: key - 1,
        black,
        may_be_red,
        ..told
    }));
    let right = source.draw(inner(Told {
        low: key + 1,
        black,
        may_be_red,
        ..told
    }));
    Some(Node {
        red,
        key,
        branches: left.into_iter().chain(right).collect(),
    })
}

#[test]
fn each_branch_is_told_what_it_may_be() {
    let trees: Vec<Node> = drawn(&balanced(), 500).into_iter().flatten().collect();
    for tree in &trees {
        assert!(tree.keys().is_sorted_by(|a, b| a < b), "{tree:?}");
        assert!(!tree.red_below_red(), "{tree:?}");
    }
    assert!(trees.iter().any(|tree| tree.size() > 7));
}

/// What `start` shrinks to where `fails` says, as a run shrinks it.
fn shrunk<T>(domain: &impl Domain<T>, fails: impl Fn(&T) -> bool, start: &Choices) -> Shrunk {
    let run = |mut source: Source| {
        let value = source.draw_in(Label::Draw, domain);
        Ran {
            drawn: Some(source.drawn()),
            failed: fails(&value),
        }
    };
    let start = run(Source::spanned(start.choices()));
    assert!(start.failed);
    let mut test = Replaying(async |replay: &dyn Fn() -> Source| run(replay()));
    now(shrunk_related(start.drawn.unwrap(), &mut test))
}

/// What the first failure of each of 20 seeds shrinks to.
fn from_seeds<T>(domain: &impl Domain<T>, fails: impl Fn(&T) -> bool) -> Vec<T> {
    let found = |seed: u64| {
        (seed * 100_000..)
            .map(Source::random)
            .find_map(|mut source| {
                let failed = fails(&domain.draw(&mut source));
                failed.then(|| source.choices())
            })
    };
    (0..20)
        .map(|seed| {
            let ended = shrunk(domain, &fails, &found(seed).unwrap());
            domain.draw(&mut Source::replay(&ended.choices.kept()))
        })
        .collect()
}

#[test]
fn a_sum_shrinks_to_the_branch_that_fails() {
    for ended in from_seeds(&sums(), |sum| sum.holds(7)) {
        assert_eq!(ended, Expr::Num(7));
    }
}

fn asked() -> impl Domain<(Option<Node>, i32)> {
    (balanced(), integers::<i32>()).into_domain()
}

/// A key two levels below the top, under a red node: a tree one level lower has one only if
/// another node turns red, and then holds other keys.
fn is_below_red((tree, key): &(Option<Node>, i32)) -> bool {
    let tree = tree.as_ref();
    tree.is_some_and(|tree| tree.size() >= 5 && tree.below_red(*key))
}

#[test]
fn a_balanced_tree_shrinks_to_the_lowest_that_fails() {
    for (tree, _) in from_seeds(&asked(), is_below_red) {
        assert_eq!(tree.map(|tree| tree.size()), Some(5));
    }
}

/// The contract's own shrinks of the same failure, which every edition's test holds to.
#[test]
fn a_shrink_is_every_edition_s_shrink() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../contract/v1.json");
    let contract: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let shrinks = contract["shrinks"]["recursive"]["shrinks"]
        .as_array()
        .unwrap();
    assert!(!shrinks.is_empty());
    for each in shrinks {
        let start = parsed(each["from"].as_str().unwrap());
        let ended = shrunk(&asked(), is_below_red, &start);
        assert_eq!(
            ended.choices.kept().to_string(),
            each["found"].as_str().unwrap()
        );
        assert_eq!(
            [ended.runs, ended.steps].map(u64::from).map(Some),
            [each["runs"].as_u64(), each["steps"].as_u64()]
        );
    }
}
