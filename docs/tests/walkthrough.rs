//! "From design to code", its walkthrough: the desk's decision follows the Lean model of it, the
//! program Lake builds in `models/lean`, and a desk off by one at the limit doesn't.
//!
//! Lean isn't on every machine, so the pages are checked only where `lake` is on the PATH, which
//! builds a copy of `models/lean`. CI installs Lean and sets `PROPTASTIC_TEST_LEAN=required`, so
//! there they never skip.

use docs::reservation::{ReservationDesk, off_by_one_desk};
use proptastic::{Domain, Model, SourceForm, domain, for_all, integers, lean};
use serde::Serialize;

// snippet: walkthrough-reservation
/// An order of `quantity` at a desk holding `position` and `reserved`.
#[derive(Debug, Clone, SourceForm, Serialize)]
struct Reservation {
    position: i64,
    reserved: i64,
    quantity: i64,
    limit: i64,
}

impl Reservation {
    /// What the order is checked beside: the position and every reservation.
    fn held(&self) -> i64 {
        self.position + self.reserved
    }
}
// end snippet

// snippet: walkthrough-follows-lean
/// The Lean model of the desk's decision, the program `lake build`
/// built in models/lean.
fn trading() -> Model {
    lean("Trading")
}

/// Reservations whose limit is drawn beside what they'd hold, so an
/// order that exactly fills it comes up often: drawn apart, four numbers
/// seldom meet there.
fn reservations() -> impl Domain<Reservation> {
    domain(|source| {
        let position = source.draw(integers::<i64>().at_least(0).at_most(200));
        let reserved = source.draw(integers::<i64>().at_least(0).at_most(100));
        let quantity = source.draw(integers::<i64>().at_least(1).at_most(100));
        let slack = source.draw(integers::<i64>().at_least(-3).at_most(3));
        let limit = 0.max(position + reserved + quantity + slack);
        Reservation {
            position,
            reserved,
            quantity,
            limit,
        }
    })
}

#[ignore = "the page shows what it prints, run by its test"]
#[test]
fn the_desk_follows_the_model() {
    let answer = approved_by(ReservationDesk::standing);
    for_all(reservations()).follows(trading(), answer);
}

/// How a test opens a desk: its constructor.
type Desks = fn(i64, i64, i64) -> ReservationDesk;

/// The code's answer for an order: whether a desk, the design's or one
/// with a bug, approves it.
fn approved_by(desks: Desks) -> impl Fn(Reservation) -> bool {
    move |order| {
        let desk = desks(order.position, order.quantity, order.limit);
        desk.can_execute(order.held(), order.quantity)
    }
}
// end snippet

// snippet: walkthrough-off-by-one-check
/// A desk off by one at the limit, opened as the design's is.
fn off_by_one(start: i64, quantity: i64, limit: i64) -> ReservationDesk {
    off_by_one_desk(ReservationDesk::standing(start, quantity, limit))
}

#[ignore = "fails on purpose: its page shows the failure"]
#[test]
fn an_off_by_one_desk_doesnt() {
    for_all(reservations()).follows(trading(), approved_by(off_by_one));
}
// end snippet

mod support;

#[test]
fn the_pages_follow_the_model() {
    let Some(models) = support::lean_models("walkthrough") else {
        eprintln!("skipped: no lake on the PATH");
        return;
    };
    let under: &'static [(&str, &str)] = Box::leak(Box::new([("PROPTASTIC_MODELS", models)]));
    support::failures(
        "walkthrough",
        &[support::Failing {
            name: "off-by-one",
            test: "an_off_by_one_desk_doesnt",
            seed: "0x5eed",
            under,
        }],
    );
    support::passes(
        "walkthrough-passes",
        &[support::Passing {
            name: "follows",
            test: "the_desk_follows_the_model",
            seed: "0x5eed",
            under,
        }],
    );
}
