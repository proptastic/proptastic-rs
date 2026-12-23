//! The recursive guide: a printer that drops the brackets a subtraction needs, a search tree whose
//! branches are told which keys are left, and how JSON and folders are drawn.

mod support;

use std::cmp::Ordering;
use std::collections::HashMap;
use std::ops::RangeInclusive;

use proptastic::domains::Recursive;
use proptastic::{
    Domain, SourceForm, any, booleans, domain, domain_of, elements, for_all, integers, lists, maps,
    one_of, recursive, recursive_from, strings,
};
use support::Failing;

// snippet: nested-expressions
#[derive(Clone, Debug, PartialEq, SourceForm)]
enum Expr {
    Num(u32),
    Minus(Box<Expr>, Box<Expr>),
}
// end snippet

// snippet: nested-print
fn print(expr: &Expr) -> String {
    match expr {
        Expr::Num(value) => value.to_string(),
        Expr::Minus(left, right) => print(left) + " - " + &print(right),
    }
}
// end snippet

/// Reads what [`print`] writes, from the left, as every calculator does.
fn parse(text: &str) -> Expr {
    match text.rsplit_once(" - ") {
        None => Expr::Num(text.parse().unwrap_or(u32::MAX)),
        Some((left, right)) => Expr::Minus(Box::new(parse(left)), Box::new(parse(right))),
    }
}

// snippet: nested-drawn
fn expressions() -> Recursive<Expr> {
    let numbers = integers::<u32>().at_most(99).map(Expr::Num);
    recursive(numbers, |inner| {
        domain_of((inner.clone(), inner), |(left, right)| {
            Expr::Minus(Box::new(left), Box::new(right))
        })
    })
}
// end snippet

#[ignore = "fails on purpose: its page shows the failure"]
// snippet: nested-reads-back
#[test]
#[proptastic::property]
fn what_is_printed_reads_back() {
    for_all(expressions()).check(|expr| {
        assert_eq!(parse(&print(&expr)), expr);
    });
}
// end snippet

// snippet: nested-tree
#[derive(Clone, Debug, SourceForm)]
struct Tree {
    left: Option<Box<Tree>>,
    key: i32,
    right: Option<Box<Tree>>,
}
// end snippet

fn keys(tree: &Option<Box<Tree>>) -> Vec<i32> {
    tree.iter()
        .flat_map(|at| [keys(&at.left), vec![at.key], keys(&at.right)].concat())
        .collect()
}

// snippet: nested-remove
fn remove(tree: Option<Box<Tree>>, key: i32) -> Option<Box<Tree>> {
    let mut at = tree?;
    match key.cmp(&at.key) {
        Ordering::Less => at.left = remove(at.left, key),
        Ordering::Greater => at.right = remove(at.right, key),
        Ordering::Equal => return at.left.or(at.right), // loses the right
    }
    Some(at)
}
// end snippet

// snippet: nested-told
fn trees() -> Recursive<Option<Box<Tree>>> {
    recursive_from(0..=9, |keys: RangeInclusive<i32>, inner| {
        domain(move |source| {
            if keys.is_empty() || !source.draw(booleans()) {
                return None;
            }
            let key = source.draw(keys.clone());
            let left = source.draw(inner(*keys.start()..=key - 1));
            let right = source.draw(inner(key + 1..=*keys.end()));
            Some(Box::new(Tree { left, key, right }))
        })
    })
}
// end snippet

#[ignore = "fails on purpose: its page shows the failure"]
// snippet: nested-only-that-key
#[test]
#[proptastic::property]
fn removing_a_key_keeps_the_others() {
    for_all((trees(), 0..=9)).tries(1_000).check(|(tree, key)| {
        let mut others = keys(&tree);
        others.retain(|each| *each != key);
        assert_eq!(keys(&remove(tree, key)), others);
    });
}
// end snippet

// snippet: nested-json
#[derive(Clone, Debug, SourceForm)]
enum Json {
    Bool(bool),
    Number(i64),
    Text(String),
    List(Vec<Json>),
    Object(HashMap<String, Json>),
}

fn json() -> Recursive<Json> {
    let plain = one_of((
        booleans().map(Json::Bool),
        any::<i64>().map(Json::Number),
        strings().map(Json::Text),
    ));
    recursive(plain, |inner| {
        one_of((
            lists(inner.clone()).map(Json::List),
            maps(strings(), inner).map(Json::Object),
        ))
    })
}
// end snippet

// snippet: nested-folders
#[derive(Clone, Debug, SourceForm)]
struct Folder {
    name: String,
    inside: Vec<Folder>,
}

fn folders() -> Recursive<Folder> {
    let names = elements(["docs", "old", "src", "tmp"]).map(String::from);
    let empty = names.clone().map(|name| Folder {
        name,
        inside: vec![],
    });
    recursive(empty, move |inner| {
        domain_of((names.clone(), lists(inner)), |(name, inside)| Folder {
            name,
            inside,
        })
    })
}
// end snippet

fn levels(json: &Json) -> usize {
    match json {
        Json::Bool(_) | Json::Number(_) | Json::Text(_) => 0,
        Json::List(items) => 1 + items.iter().map(levels).max().unwrap_or(0),
        Json::Object(entries) => 1 + entries.values().map(levels).max().unwrap_or(0),
    }
}

fn below(folder: &Folder) -> usize {
    assert!(!folder.name.is_empty());
    folder
        .inside
        .iter()
        .map(|each| 1 + below(each))
        .max()
        .unwrap_or(0)
}

#[test]
#[proptastic::property]
fn json_holds_at_most_four_levels() {
    for_all(json()).check(|json| assert!(levels(&json) <= 4));
}

#[test]
#[proptastic::property]
fn folders_hold_at_most_four_levels() {
    for_all(folders()).check(|folder| assert!(below(&folder) <= 4));
}

#[test]
fn the_failures_are_the_pages() {
    support::failures(
        "recursive",
        &[
            Failing {
                name: "reads-back",
                test: "what_is_printed_reads_back",
                seed: "0x5eed",
                under: &[],
            },
            Failing {
                name: "only-that-key",
                test: "removing_a_key_keeps_the_others",
                seed: "0x5eed",
                under: &[],
            },
        ],
    );
}
