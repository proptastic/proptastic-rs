//! `#[derive(Arbitrary)]` as a user's crate sees it: every shape it takes drawn by `any::<T>()`,
//! its field tokens with the fields' own visibility, `.with` reaching a field at any depth, and a
//! failure shrunk to the simplest variant and the smallest fields.

use std::collections::BTreeSet;

use proptastic::{Arbitrary, Domain, Source, SourceForm, any, for_all};

#[derive(Debug, Arbitrary, SourceForm)]
enum Side {
    Buy,
    #[proptastic(weighted = 3)]
    Sell,
}

/// A trade, public with fields of each visibility, as a user's own type is: each field's token
/// has its field's visibility.
#[derive(Debug, Arbitrary, SourceForm)]
pub struct Trade {
    side: Side,
    /// How many are traded.
    pub quantity: u32,
    pub(crate) r#type: Option<u8>,
    next: Option<Box<Self>>,
}

mod shop {
    use proptastic::{Arbitrary, SourceForm};

    #[derive(Debug, Arbitrary, SourceForm)]
    pub struct Line {
        pub quantity: u16,
        pub(crate) note: bool,
    }

    #[derive(Debug, Arbitrary, SourceForm)]
    pub struct Order {
        pub lines: Vec<Line>,
        pub(super) tags: std::collections::BTreeSet<u8>,
    }
}

#[derive(Debug, Arbitrary, SourceForm)]
struct Pair(u8, i16);

#[derive(Debug, Arbitrary, SourceForm)]
struct Marker;

#[derive(Debug, Arbitrary, SourceForm)]
enum Shape {
    Dot,
    Circle(u8),
    Rect { w: u8, h: u8 },
}

#[derive(Debug, Arbitrary, SourceForm)]
enum Expr {
    Lit(u8),
    Neg(Box<Expr>),
    Add { left: Box<Expr>, right: Box<Expr> },
    Many(Vec<Expr>),
}

/// How many values `expr` is made of.
fn size(expr: &Expr) -> usize {
    match expr {
        Expr::Lit(_) => 1,
        Expr::Neg(inner) => 1 + size(inner),
        Expr::Add { left, right } => 1 + size(left) + size(right),
        Expr::Many(all) => 1 + all.iter().map(size).sum::<usize>(),
    }
}

#[test]
fn every_shape_draws_by_type() {
    let mut source = Source::random(7);
    let all = any::<(Trade, Pair, Marker, Shape, Expr, shop::Order)>();
    for _ in 0..200 {
        let (trade, pair, marker, shape, expr, order) = all.draw(&mut source);
        assert!(trade.source_form().is_some());
        assert!(pair.source_form().is_some() && marker.source_form().is_some());
        assert!(matches!(
            shape,
            Shape::Dot | Shape::Circle(_) | Shape::Rect { .. }
        ));
        assert!(size(&expr) < 10_000);
        assert!(order.tags.iter().collect::<BTreeSet<_>>().len() == order.tags.len());
    }
}

#[test]
fn with_reaches_a_field_in_another_module_at_any_depth() {
    let orders = any::<shop::Order>().with(shop::Line::QUANTITY, 1..=3_u16);
    for_all(orders).check(|order| {
        assert!(
            order
                .lines
                .iter()
                .all(|line| (1..=3).contains(&line.quantity))
        );
    });
    let trades = any::<Trade>()
        .with(Trade::QUANTITY, 9..=9_u32)
        .with(Trade::TYPE, proptastic::elements([Some(1_u8)]));
    for_all(trades).check(|trade| {
        let mut at = Some(&trade);
        while let Some(trade) = at {
            assert_eq!((trade.quantity, trade.r#type), (9, Some(1)));
            at = trade.next.as_deref();
        }
    });
}

#[test]
#[should_panic(expected = ".example(Shape::Rect { w: 0_u8, h: 0_u8 })")]
fn a_failure_shrinks_to_the_first_variant_that_fails() {
    for_all(any::<Shape>()).check(|shape| assert!(!matches!(shape, Shape::Rect { .. })));
}

#[test]
#[should_panic(expected = ".example(Pair(0_u8, 10_i16))")]
fn a_failure_shrinks_each_field() {
    for_all(any::<Pair>()).check(|pair| assert!(pair.1 < 10));
}
