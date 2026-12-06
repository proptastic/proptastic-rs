//! "From code to design": the inherited desk's tests, which pass, the spec backed out of it,
//! which it follows, and the design, which it doesn't.

use std::collections::BTreeMap;

use docs::inherited::{Status, TradingDesk};
use proptastic::{Spec, Steps, elements, for_all, spec, steps};
use serde::Serialize;

// snippet: inherited-tests
#[test]
fn an_order_that_fits_is_executed() {
    let mut desk = TradingDesk::new(80, 15, 100);
    desk.check("A");
    desk.execute("A");
    assert_eq!(desk.position(), 95);
    assert_eq!(desk.fills(), ["A"]);
}

#[test]
fn an_order_past_the_limit_is_rejected() {
    let mut desk = TradingDesk::new(90, 15, 100);
    desk.check("A");
    assert_eq!(desk.status("A"), Status::Rejected);
}

#[test]
fn the_second_order_sees_the_first() {
    let mut desk = TradingDesk::new(80, 15, 100);
    desk.check("A");
    desk.execute("A");
    desk.check("B");
    assert_eq!(desk.status("B"), Status::Rejected);
}
// end snippet

const ORDERS: [&str; 3] = ["A", "B", "C"];

/// Each order's status, as the spec spells it: `A :> "approved"`.
fn statuses(desk: &TradingDesk) -> BTreeMap<&'static str, &'static str> {
    ORDERS
        .map(|order| (order, desk.status(order).label()))
        .into()
}

/// The inherited desk's state, as spec CheckThenExecute names it.
#[derive(Serialize)]
struct Checked {
    position: i64,
    status: BTreeMap<&'static str, &'static str>,
}

/// The inherited desk's state, as spec Reserve names it.
#[derive(Serialize)]
struct Reserved {
    position: i64,
    reserved: i64,
    status: BTreeMap<&'static str, &'static str>,
}

// snippet: inherited-follows
/// The spec backed out of the desk: what the code does, not what it should.
fn check_then_execute() -> Spec<TradingDesk> {
    spec(
        "CheckThenExecute",
        |desk: &TradingDesk| Checked {
            position: desk.position(),
            status: statuses(desk),
        },
        |_| true,
    )
}

/// The desk's steps, named as the spec names them, on any of three orders.
fn the_inherited_desk() -> Steps<TradingDesk> {
    let orders = || elements(ORDERS.map(String::from));
    steps(|| TradingDesk::new(80, 15, 100))
        .step("check", orders(), |desk, order| desk.check(&order))
        .step("execute", orders(), |desk, order| desk.execute(&order))
}

#[ignore = "the page shows what it prints, run by its test"]
#[test]
fn the_desk_follows_the_spec_backed_out_of_it() {
    for_all(the_inherited_desk()).follows(check_then_execute());
}
// end snippet

// snippet: inherited-reserve
/// What spec Reserve calls reserved: 15 for each approved order not yet
/// executed. The inherited desk keeps no such number, but it holds the
/// capacity all the same.
fn reserved(desk: &TradingDesk) -> i64 {
    let statuses = ORDERS.map(|order| desk.status(order));
    15 * statuses.iter().filter(|s| **s == Status::Approved).count() as i64
}

/// Spec Reserve, the intended design, with the inherited desk's state.
fn reserve_spec() -> Spec<TradingDesk> {
    spec(
        "Reserve",
        |desk: &TradingDesk| Reserved {
            position: desk.position(),
            reserved: reserved(desk),
            status: statuses(desk),
        },
        |_| true,
    )
}

/// The inherited desk's check is where the design reserves.
fn as_the_design_names_it() -> Steps<TradingDesk> {
    let orders = || elements(ORDERS.map(String::from));
    steps(|| TradingDesk::new(80, 15, 100))
        .step("reserve", orders(), |desk, order| desk.check(&order))
        .step("execute", orders(), |desk, order| desk.execute(&order))
}

#[ignore = "fails on purpose: its page shows the failure"]
#[test]
fn the_inherited_desk_doesnt_follow_the_design() {
    for_all(as_the_design_names_it()).follows(reserve_spec());
}
// end snippet

mod support;

#[test]
fn the_failure_is_the_pages() {
    if support::tlc().is_none() {
        eprintln!("skipped: set PROPTASTIC_TEST_TLC to TLC's tla2tools.jar");
        return;
    }
    support::failures(
        "inherited",
        &[support::Failing {
            name: "design",
            test: "the_inherited_desk_doesnt_follow_the_design",
            seed: "0x5eed",
            under: &[],
        }],
    );
}

#[test]
fn the_pass_is_the_pages() {
    if support::tlc().is_none() {
        eprintln!("skipped: set PROPTASTIC_TEST_TLC to TLC's tla2tools.jar");
        return;
    }
    support::passes(
        "inherited-passes",
        &[support::Passing {
            name: "follows",
            test: "the_desk_follows_the_spec_backed_out_of_it",
            seed: "0x5eed",
            under: &[],
        }],
    );
}
