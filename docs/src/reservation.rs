//! "Follow a model" and the design guides: a trading desk that reserves capacity before it
//! executes, spec Reserve's design, with leases timed by a clock the test moves on. A lease outlasts
//! the slowest fill, and a desk reopened after a release takes no order for its first lease, so
//! neither a slow fill nor a restart gives away room an order still holds.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::fmt;
use std::rc::Rc;
use std::time::Duration;

/// How long a reservation holds its capacity unless it's executed: past the slowest fill.
pub const LEASE: Duration = Duration::from_secs(60);

/// The longest the market has taken to fill an order once it's sent. A lease must outlast it: one
/// that ran out first would free the room of an order still filling, and the desk would give it
/// away again.
pub const SLOWEST_FILL: Duration = Duration::from_secs(45);

/// An order's state, as the spec names it: [`Status::label`] is the spec's string.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    New,
    Approved,
    Rejected,
    Done,
    Expired,
}

impl Status {
    /// How the spec spells it: `"approved"`.
    pub fn label(self) -> &'static str {
        match self {
            Self::New => "new",
            Self::Approved => "approved",
            Self::Rejected => "rejected",
            Self::Done => "done",
            Self::Expired => "expired",
        }
    }
}

/// A clock that stands still until a test moves it on: time passing is a step the test takes.
/// Its clones share one time.
#[derive(Debug, Clone, Default)]
pub struct ManualClock(Rc<Cell<Duration>>);

impl ManualClock {
    /// The time since the clock started.
    pub fn now(&self) -> Duration {
        self.0.get()
    }

    /// Moves the clock on by `time`.
    pub fn advance(&self, time: Duration) {
        self.0.set(self.0.get() + time);
    }
}

/// A trading desk that reserves capacity before it executes. Deciding and reserving is one step,
/// so two orders can't both pass the check on the same position. A reservation is a lease: when it
/// runs out, by the desk's clock, the capacity returns.
pub struct ReservationDesk {
    quantity: i64,
    limit: i64,
    clock: ManualClock,
    position: i64,
    statuses: BTreeMap<String, Status>,
    leases: BTreeMap<String, Duration>,
    /// When it takes its first order: a lease after it reopened.
    opens: Duration,
    /// How long a reservation holds, which a desk with a planted bug shortens.
    lease: Duration,
    /// What an order is checked beside, which a desk with a planted bug changes.
    held: fn(&ReservationDesk) -> i64,
    /// Whether a total is within a limit, which a desk with a planted bug changes.
    within: fn(i64, i64) -> bool,
}

impl ReservationDesk {
    /// A desk at `start`, ordering `quantity` at a time up to `limit`, its leases timed by `clock`.
    pub fn new(start: i64, quantity: i64, limit: i64, clock: ManualClock) -> Self {
        Self {
            quantity,
            limit,
            position: start,
            statuses: BTreeMap::new(),
            leases: BTreeMap::new(),
            opens: clock.now(),
            lease: LEASE,
            held: Self::held,
            within,
            clock,
        }
    }

    // snippet: desk-reopened
    /// This desk, opened again after a release, from the position the
    /// market has filled. What the desk before it reserved went with it,
    /// and those orders may still fill, so it takes no order until a lease
    /// has passed: by then each has filled, and been counted, or run out.
    pub fn reopened(self) -> Self {
        let opens = self.clock.now() + LEASE;
        Self { opens, ..self }
    }
    // end snippet

    /// A desk on a clock of its own, for a test that never moves it.
    pub fn standing(start: i64, quantity: i64, limit: i64) -> Self {
        Self::new(start, quantity, limit, ManualClock::default())
    }

    // snippet: desk
    /// Whether an order of `amount` fits beside `held`, within the limit.
    pub fn can_execute(&self, held: i64, amount: i64) -> bool {
        (self.within)(held + amount, self.limit)
    }

    /// What an order is checked beside: the position and every reservation.
    fn held(&self) -> i64 {
        self.position + self.reserved()
    }

    /// Decides a new order and, if it fits, reserves its quantity for one
    /// lease: one step, so no order slips by. A desk just reopened takes
    /// none, and a lease that doesn't outlast the slowest fill is refused.
    pub fn reserve(&mut self, order: &str) {
        let lease = self.lease;
        let slowest = SLOWEST_FILL;
        assert!(
            lease > slowest,
            "a lease of {lease:?} doesn't outlast the slowest fill, {slowest:?}"
        );
        if self.status(order) == Status::New {
            let now = self.clock.now();
            let open = now >= self.opens;
            let fits = open && self.can_execute((self.held)(self), self.quantity);
            if fits {
                self.leases.insert(order.to_string(), now + lease);
            }
            let status = if fits {
                Status::Approved
            } else {
                Status::Rejected
            };
            self.statuses.insert(order.to_string(), status);
        }
    }

    /// An order filled: its quantity becomes position, unless the desk
    /// rejected it or has counted it. That's so whichever desk approved it,
    /// this one or the one before a release, and however late the fill.
    pub fn execute(&mut self, order: &str) {
        let status = self.status(order);
        if status != Status::Rejected && status != Status::Done {
            self.position += self.quantity;
            self.leases.remove(order);
            self.statuses.insert(order.to_string(), Status::Done);
        }
    }

    /// What's reserved: the quantity of every lease still running.
    pub fn reserved(&self) -> i64 {
        let running = self.leases.keys().filter(|o| !self.ran_out(o));
        self.quantity * running.count() as i64
    }

    /// An approved order whose lease ran out is expired: its room is free.
    pub fn status(&self, order: &str) -> Status {
        let status = self.statuses.get(order).copied().unwrap_or(Status::New);
        if status == Status::Approved && self.ran_out(order) {
            Status::Expired
        } else {
            status
        }
    }

    fn ran_out(&self, order: &str) -> bool {
        let ends = self.leases.get(order);
        ends.is_some_and(|ends| self.clock.now() >= *ends)
    }
    // end snippet

    /// The position.
    pub fn position(&self) -> i64 {
        self.position
    }
}

// snippet: within
/// The calculation: a total within the limit, the limit itself included.
fn within(total: i64, limit: i64) -> bool {
    total <= limit
}
// end snippet

// snippet: walkthrough-off-by-one
/// The limit itself is refused: `<` where the calculation says `<=`.
pub fn off_by_one_desk(desk: ReservationDesk) -> ReservationDesk {
    ReservationDesk {
        within: |total, limit| total < limit,
        ..desk
    }
}
// end snippet

/// The desk's old lease, 30 seconds, which a fill of 45 outlasts.
pub fn short_lease_desk(desk: ReservationDesk) -> ReservationDesk {
    ReservationDesk {
        lease: Duration::from_secs(30),
        ..desk
    }
}

// snippet: race-desk
/// Check then execute: the check forgets what's reserved, so two orders
/// can pass it at once.
pub fn race_desk(desk: ReservationDesk) -> ReservationDesk {
    ReservationDesk {
        held: ReservationDesk::position,
        ..desk
    }
}
// end snippet

/// `position 80, reserved 15, {A: Approved}`, as a failure shows the desk.
impl fmt::Debug for ReservationDesk {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let shown: BTreeMap<&str, Status> = self
            .statuses
            .keys()
            .map(|order| (order.as_str(), self.status(order)))
            .collect();
        let (position, reserved) = (self.position, self.reserved());
        write!(f, "position {position}, reserved {reserved}, {shown:?}")
    }
}
