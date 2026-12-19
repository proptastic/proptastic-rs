//! "Follow a model" and the design guides: the reservation desk follows spec Reserve, on a trading
//! floor whose steps are the spec's actions, and a desk with a race doesn't.

use std::collections::{BTreeMap, BTreeSet};

use docs::reservation::{LEASE, ManualClock, ReservationDesk, Status, race_desk};
use proptastic::{Spec, elements, for_all, spec, step_builder};
use serde::Serialize;

// snippet: spec-actions
/// Spec Reserve's actions, as the test takes them: each method is one,
/// named for it, on an order.
#[step_builder]
trait Reserve {
    fn reserve(&mut self, order: String);

    fn execute(&mut self, order: String);

    fn crash(&mut self, order: String);

    fn expire(&mut self, order: String);
}
// end snippet

/// How a test opens a desk on the floor's clock: its constructor.
type Desks = fn(ManualClock) -> ReservationDesk;

/// The desk and the world around it: the workers placing orders, the ones that die, and the
/// clock. A stateful test's steps are what this world does, so the desk needs no method for a
/// crash.
struct TradingFloor {
    clock: ManualClock,
    desk: ReservationDesk,
    abandoned: BTreeSet<String>,
    placed: BTreeSet<String>,
}

impl TradingFloor {
    /// A floor around the desk `desks` opens on this floor's clock.
    fn new(desks: Desks) -> Self {
        let clock = ManualClock::default();
        Self {
            desk: desks(clock.clone()),
            clock,
            abandoned: BTreeSet::new(),
            placed: BTreeSet::new(),
        }
    }

    /// An order's status as the spec sees it: an approved order whose worker died is crashed,
    /// which the desk can't know.
    fn status(&self, order: &str) -> &'static str {
        let status = self.desk.status(order);
        if self.abandoned.contains(order) && status == Status::Approved {
            "crashed"
        } else {
            status.label()
        }
    }
}

/// `position 80, reserved 15, {"A": Approved}`, and the orders whose worker died.
impl std::fmt::Debug for TradingFloor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}", self.desk)?;
        if !self.abandoned.is_empty() {
            write!(f, ", abandoned {:?}", self.abandoned)?;
        }
        Ok(())
    }
}

// snippet: trading-floor
impl Reserve for TradingFloor {
    /// A worker places an order: the desk reserves it, or rejects it.
    fn reserve(&mut self, order: String) {
        self.desk.reserve(&order);
        self.placed.insert(order);
    }

    /// The worker executes the order it placed.
    fn execute(&mut self, order: String) {
        if self.placed.contains(&order) && !self.abandoned.contains(&order) {
            self.desk.execute(&order);
        }
    }

    /// The worker holding an approved order dies: nothing calls the desk
    /// for that order again.
    fn crash(&mut self, order: String) {
        if self.desk.status(&order) == Status::Approved {
            self.abandoned.insert(order);
        }
    }

    /// Time passes until a dead worker's lease has run out.
    fn expire(&mut self, order: String) {
        let approved = self.desk.status(&order) == Status::Approved;
        if self.abandoned.contains(&order) && approved {
            self.clock.advance(LEASE);
        }
    }
}

impl TradingFloor {
    /// Whether time can pass: only while no live worker holds a lease.
    /// A live worker executes in time, as the spec assumes, and one clock
    /// moving on would expire its lease too.
    fn no_live_lease(&self) -> bool {
        !self
            .placed
            .iter()
            .any(|order| self.status(order) == "approved")
    }
}
// end snippet

// snippet: spec-trading
const ORDERS: [&str; 3] = ["A", "B", "C"];

/// The floor's state, named as the spec names it.
#[derive(Serialize)]
struct Named {
    position: i64,
    reserved: i64,
    status: BTreeMap<&'static str, &'static str>,
}

/// Spec Reserve, as TLC checked it with three orders.
fn reserve_spec() -> Spec<TradingFloor> {
    spec(
        "Reserve",
        |floor: &TradingFloor| Named {
            position: floor.desk.position(),
            reserved: floor.desk.reserved(),
            status: ORDERS.map(|o| (o, floor.status(o))).into(),
        },
        |_| true,
    )
}

/// What the world does to a desk: the spec's actions, on any order.
fn the_desk(desks: Desks) -> ReserveSteps<TradingFloor> {
    let orders = || elements(ORDERS.map(String::from));
    ReserveSteps::steps(move || TradingFloor::new(desks))
        .reserve(orders())
        .execute(orders())
        .crash(orders())
        .expire(orders())
        .when(TradingFloor::no_live_lease)
        .show()
}
// end snippet

/// The design's desk: 80 held, orders of 15, a limit of 100.
fn the_design(clock: ManualClock) -> ReservationDesk {
    ReservationDesk::new(80, 15, 100, clock)
}

/// A desk with the race planted.
fn racing(clock: ManualClock) -> ReservationDesk {
    race_desk(ReservationDesk::new(80, 15, 100, clock))
}

#[ignore = "the page shows what it prints, run by its test"]
// snippet: spec-follows
#[test]
fn the_desk_follows_the_spec() {
    let steps = the_desk(the_design);
    for_all(steps).seed(0x5eed).follows(reserve_spec());
}
// end snippet

#[ignore = "fails on purpose: its page shows the failure"]
// snippet: spec-race
#[test]
fn a_check_then_execute_desk_doesnt() {
    for_all(the_desk(racing)).follows(reserve_spec());
}
// end snippet

#[ignore = "the page shows what it prints, run by its test"]
// snippet: keep-the-fix
#[test]
fn the_fix_keeps_the_race_out() {
    for_all(the_desk(the_design))
        .example([
            reserve_step::reserve("A".to_string()),
            reserve_step::reserve("B".to_string()),
        ]) // the race, pinned
        .seed(0x5eed)
        .follows(reserve_spec());
}
// end snippet

#[ignore = "run by the_graphs_are_tlcs, with TLC"]
#[test]
fn the_graphs_are_checked() {
    proptastic::models::check();
}

mod support;

/// Each graph in `models/tla` is the one TLC dumps from its spec, so a page never follows a
/// graph its spec has moved on from: `cargo run -p docs --example models` writes them again.
#[test]
fn the_graphs_are_tlcs() {
    let Some(jar) = support::tlc() else {
        eprintln!("skipped: set PROPTASTIC_TEST_TLC to TLC's tla2tools.jar");
        return;
    };
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .env("PROPTASTIC_TLC", jar)
        .args(["the_graphs_are_checked", "--exact", "--ignored"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
}

#[test]
fn the_failure_is_the_pages() {
    if support::tlc().is_none() {
        eprintln!("skipped: set PROPTASTIC_TEST_TLC to TLC's tla2tools.jar");
        return;
    }
    support::failures(
        "reserve",
        &[support::Failing {
            name: "race",
            test: "a_check_then_execute_desk_doesnt",
            seed: "0x5eed",
            under: &[],
        }],
    );
}

#[test]
fn the_passes_are_the_pages() {
    if support::tlc().is_none() {
        eprintln!("skipped: set PROPTASTIC_TEST_TLC to TLC's tla2tools.jar");
        return;
    }
    let passing = |name, test| support::Passing {
        name,
        test,
        seed: "0x5eed",
        under: &[],
    };
    support::passes(
        "reserve-passes",
        &[
            passing("follows", "the_desk_follows_the_spec"),
            passing("keep-the-fix", "the_fix_keeps_the_race_out"),
        ],
    );
}
