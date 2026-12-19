//! "From design to code", what the spec leaves out: the desk through a day of releases and slow
//! fills, which the spec, with one desk that fills at once, never takes.

use std::collections::BTreeSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::Duration;

use docs::reservation::{
    LEASE, ManualClock, ReservationDesk, SLOWEST_FILL, Status, short_lease_desk,
};
use proptastic::{Steps, assume, elements, for_all, steps};

const START: i64 = 80;
const QUANTITY: i64 = 15;
const LIMIT: i64 = 100;

/// How a release opens the desk again, a new one from the position the market has filled:
/// `ReservationDesk::reopened`, or [`as_new`].
type Reopens = fn(ReservationDesk) -> ReservationDesk;

/// A desk that opens after a release as a new one does, taking orders at once.
fn as_new(desk: ReservationDesk) -> ReservationDesk {
    desk
}

/// A day on the floor, as the spec doesn't see it: releases restart the desk, and the market takes
/// its time. The spec gives a desk one life and fills an order the moment it's executed; a real
/// day has both, and each is a way past the limit.
struct TradingDay {
    clock: ManualClock,
    reopens: Reopens,
    placed: BTreeSet<String>,
    /// Each order out at the market, and when it was sent, the first sent first.
    sent: Vec<(String, Duration)>,
    desk: ReservationDesk,
    filled: i64,
}

impl TradingDay {
    /// A day whose desk opens at the start, and after each release as `reopens` opens it.
    fn new(reopens: Reopens) -> Self {
        let clock = ManualClock::default();
        Self {
            desk: ReservationDesk::new(START, QUANTITY, LIMIT, clock.clone()),
            clock,
            reopens,
            placed: BTreeSet::new(),
            sent: Vec::new(),
            filled: 0,
        }
    }

    // snippet: trading-day
    /// A worker places an order, once a day, and sends it to the market
    /// once the desk approves it.
    fn reserve(&mut self, order: String) {
        if self.placed.insert(order.clone()) {
            self.desk.reserve(&order);
            if self.desk.status(&order) == Status::Approved {
                self.sent.push((order, self.clock.now()));
            }
        }
    }

    /// The market fills an order it was sent, and the worker executes it.
    fn fill(&mut self, order: String) {
        if let Some(at) = self.sent.iter().position(|(sent, _)| *sent == order) {
            self.sent.remove(at);
            self.filled += QUANTITY;
            self.desk.execute(&order);
        }
    }

    /// The market takes as long as it ever has: the slowest fill, for the
    /// order sent first, as every other order still fills in time.
    fn fill_slowly(&mut self, order: String) {
        let first = self.sent.first().filter(|(sent, _)| *sent == order);
        let due = first.map(|(_, at)| *at + SLOWEST_FILL);
        assume(due.is_some());
        if let Some(due) = due.filter(|due| *due > self.clock.now()) {
            self.clock.advance(due - self.clock.now());
        }
        self.fill(order);
    }

    /// A lease passes, while no order is out at the market.
    fn a_lease_passes(&mut self) {
        if self.sent.is_empty() {
            self.clock.advance(LEASE);
        }
    }

    /// A release: the desk starts again from the position the market has
    /// filled, and what it held in memory is gone.
    fn restart(&mut self) {
        let position = START + self.filled;
        let clock = self.clock.clone();
        let desk = ReservationDesk::new(position, QUANTITY, LIMIT, clock);
        self.desk = (self.reopens)(desk);
    }

    /// The market never takes the position past the limit.
    fn within_the_limit(&self) -> bool {
        START + self.filled <= LIMIT
    }

    /// The desk counts every fill.
    fn counts_every_fill(&self) -> bool {
        self.desk.position() == START + self.filled
    }
    // end snippet
}

/// `filled 110, sent [], desk position 110, reserved 0, {"A": Done, "B": Done}`, as a failure
/// shows the day.
impl std::fmt::Debug for TradingDay {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let sent: Vec<&str> = self.sent.iter().map(|(order, _)| order.as_str()).collect();
        let filled = START + self.filled;
        write!(f, "filled {filled}, sent {sent:?}, desk {:?}", self.desk)
    }
}

// snippet: trading-day-steps
const ORDERS: [&str; 3] = ["A", "B", "C"];

/// The day's steps, on a desk a release opens as `reopens` does.
fn the_day(reopens: Reopens) -> Steps<TradingDay> {
    let orders = || elements(ORDERS.map(String::from));
    steps(move || TradingDay::new(reopens))
        .step("reserve", orders(), TradingDay::reserve)
        .step("fill", orders(), TradingDay::fill)
        .step("fill slowly", orders(), TradingDay::fill_slowly)
        .step("a lease passes", (), |day: &mut TradingDay, ()| {
            day.a_lease_passes();
        })
        .step("restart", (), |day: &mut TradingDay, ()| day.restart())
        .invariant("counts every fill", TradingDay::counts_every_fill)
        .invariant("within the limit", TradingDay::within_the_limit)
        .show()
}

#[test]
fn the_desk_keeps_the_limit_through_the_day() {
    for_all(the_day(ReservationDesk::reopened))
        .seed(0x5eed)
        .check();
}
// end snippet

#[ignore = "fails on purpose: its page shows the failure"]
// snippet: trading-day-restarted
#[test]
fn a_desk_restarted_as_new_doesnt() {
    for_all(the_day(as_new)).seed(0x5eed).check();
}
// end snippet

/// What `run` panicked with.
// `cfg(test)` marks a helper as a test's, where clippy lets `unwrap` stand as its assertion.
#[cfg(test)]
fn panicked(run: impl FnOnce()) -> String {
    let failure = catch_unwind(AssertUnwindSafe(run)).unwrap_err();
    match failure.downcast::<String>() {
        Ok(message) => *message,
        Err(failure) => failure.downcast::<&str>().unwrap().to_string(),
    }
}

#[test]
fn a_desk_restarted_as_new_passes_the_limit() {
    let failure = panicked(|| {
        for_all(the_day(as_new)).seed(0x5eed).check();
    });
    // Its colour taken out, where the run paints it.
    let failure = support::stripped(&failure);
    assert!(
        failure.starts_with("invariant \"within the limit\" broke"),
        "{failure}"
    );
}

#[test]
fn a_lease_the_slowest_fill_outlasts_is_refused() {
    let desk = short_lease_desk(ReservationDesk::standing(80, 15, 100));
    let refused = panicked(move || {
        let mut desk = desk;
        desk.reserve("A");
    });
    assert_eq!(
        refused,
        "a lease of 30s doesn't outlast the slowest fill, 45s"
    );
}

#[test]
fn the_lease_outlasts_the_slowest_fill() {
    const { assert!(LEASE.as_secs() > SLOWEST_FILL.as_secs()) };
}

/// A desk reopened takes no order for a lease, and counts the fills it didn't approve.
#[test]
fn a_reopened_desk_waits_a_lease_and_counts_fills_it_didn_t_approve() {
    let clock = ManualClock::default();
    let mut desk = ReservationDesk::new(70, 15, 100, clock.clone()).reopened();
    desk.reserve("A");
    assert_eq!(desk.status("A"), Status::Rejected);
    desk.execute("B");
    assert_eq!(desk.position(), 85);
    clock.advance(LEASE - Duration::from_secs(1));
    desk.reserve("C");
    assert_eq!(desk.status("C"), Status::Rejected);
    clock.advance(Duration::from_secs(1));
    desk.reserve("D");
    assert_eq!(desk.status("D"), Status::Approved);
}

/// A fill of an order the desk rejected, or already counted, isn't counted again; one whose lease
/// ran out still is.
#[test]
fn a_fill_is_counted_once() {
    let clock = ManualClock::default();
    let mut desk = ReservationDesk::new(70, 15, 100, clock.clone());
    desk.reserve("A");
    desk.reserve("B");
    desk.reserve("C");
    assert_eq!(desk.status("C"), Status::Rejected);
    desk.execute("A");
    desk.execute("A");
    desk.execute("C");
    clock.advance(LEASE);
    assert_eq!(desk.status("B"), Status::Expired);
    desk.execute("B");
    assert_eq!(desk.position(), 100);
}

mod support;

#[test]
fn the_failure_is_the_pages() {
    support::failures(
        "trading-day",
        &[support::Failing {
            name: "restarted",
            test: "a_desk_restarted_as_new_doesnt",
            seed: "0x5eed",
            under: &[],
        }],
    );
}
