//! The contract's `nesting.cases`, which every edition's test holds to: how deep a type that holds
//! itself is drawn.

use std::collections::BTreeMap;

use crate::arbitrary::by_type::DEEP;
use crate::domains::sampled;
use crate::{Arbitrary, SourceForm, any};

#[derive(Debug, PartialEq, Arbitrary, SourceForm)]
struct Branch {
    value: i32,
    left: Option<Box<Branch>>,
    right: Option<Box<Branch>>,
}

#[derive(Debug, PartialEq, Arbitrary, SourceForm)]
enum Expr {
    Num(i32),
    Neg(Box<Expr>),
    Add(Box<Expr>, Box<Expr>),
}

#[derive(Debug, PartialEq, Arbitrary, SourceForm)]
struct Letter {
    reply: Option<Box<Reply>>,
}

#[derive(Debug, PartialEq, Arbitrary, SourceForm)]
struct Reply {
    letter: Option<Box<Letter>>,
}

#[derive(Debug, PartialEq, Arbitrary, SourceForm)]
struct Hour {
    first: Option<Box<Minute>>,
    second: Option<Box<Minute>>,
}

#[derive(Debug, PartialEq, Arbitrary, SourceForm)]
struct Minute {
    next: Option<Box<Second>>,
}

#[derive(Debug, PartialEq, Arbitrary, SourceForm)]
struct Second {
    next: Option<Box<Hour>>,
}

/// How many values are one inside the next, at most, the first counted.
trait Row {
    fn row(&self) -> usize;
}

impl<T: Row> Row for Option<Box<T>> {
    fn row(&self) -> usize {
        self.as_ref().map_or(0, |held| held.row())
    }
}

impl Row for Branch {
    fn row(&self) -> usize {
        1 + self.left.row().max(self.right.row())
    }
}

impl Row for Expr {
    fn row(&self) -> usize {
        1 + match self {
            Expr::Num(_) => 0,
            Expr::Neg(inner) => inner.row(),
            Expr::Add(left, right) => left.row().max(right.row()),
        }
    }
}

impl Row for Letter {
    fn row(&self) -> usize {
        1 + self.reply.row()
    }
}

impl Row for Reply {
    fn row(&self) -> usize {
        1 + self.letter.row()
    }
}

impl Row for Hour {
    fn row(&self) -> usize {
        1 + self.first.row().max(self.second.row())
    }
}

impl Row for Minute {
    fn row(&self) -> usize {
        1 + self.next.row()
    }
}

impl Row for Second {
    fn row(&self) -> usize {
        1 + self.next.row()
    }
}

/// The longest row any of 4,000 draws of `T` holds.
fn longest<T: Arbitrary + Row + 'static>() -> u64 {
    let rows = sampled(any::<T>(), 7, 4_000).iter().map(Row::row).max();
    rows.unwrap() as u64
}

#[test]
fn a_type_that_holds_itself_is_drawn_as_deep_as_the_contract_says() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../contract/v1.json");
    let contract: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let nesting = &contract["nesting"];
    assert_eq!(nesting["levels"], DEEP);
    let said: BTreeMap<&str, u64> = nesting["cases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|case| {
            let types = case["types"].as_str().unwrap();
            (types, case["longest"].as_u64().unwrap())
        })
        .collect();
    let drawn = BTreeMap::from([
        (
            "a record of an integer and two optionals of itself",
            longest::<Branch>(),
        ),
        (
            "a sum type of an integer, one of itself, and two of itself",
            longest::<Expr>(),
        ),
        (
            "two records, each of an optional of the other",
            longest::<Letter>(),
        ),
        (
            "three records in a ring, each of one or two optionals of the next",
            longest::<Hour>(),
        ),
    ]);
    assert_eq!(drawn, said);
}
