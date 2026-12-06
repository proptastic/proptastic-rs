//! "Finding a deadlock": the desk's own tests, which pass, then its moves on two threads, which
//! find the deadlock, and the fix, which passes and holds the trace TLC found.

use std::fmt;

use docs::deadlock::{Book, OrderedTransferDesk, TransferDesk, Transfers};
use proptastic::{
    Domain, SharedSteps, elements, for_all, integers, lock, shared_steps, step, thread,
};

// snippet: deadlock-tests
#[test]
fn a_move_takes_from_one_book_and_gives_to_the_other() {
    let london = Book::new("London", 80, 100);
    let new_york = Book::new("NewYork", 80, 100);
    TransferDesk.transfer(&london, &new_york, 15);
    assert_eq!(london.position(), 65);
    assert_eq!(new_york.position(), 95);
}

#[test]
fn a_move_that_would_pass_the_limit_does_nothing() {
    let london = Book::new("London", 80, 100);
    let new_york = Book::new("NewYork", 90, 100);
    TransferDesk.transfer(&london, &new_york, 15);
    assert_eq!(london.position(), 80);
    assert_eq!(new_york.position(), 90);
}

#[test]
fn moves_go_both_ways() {
    let london = Book::new("London", 80, 100);
    let new_york = Book::new("NewYork", 80, 100);
    TransferDesk.transfer(&london, &new_york, 15);
    TransferDesk.transfer(&new_york, &london, 15);
    assert_eq!(london.position(), 80);
    assert_eq!(new_york.position(), 80);
}
// end snippet

// snippet: deadlock-booking
/// What the desk's callers do to the books: one step, a transfer.
trait Booking {
    fn transfer(&self, from: &str, to: &str, quantity: i64);
}
// end snippet

/// The state the threads share: London and New York at 80 of 100, each on a lock proptastic
/// names, and the desk under test.
struct Books<D> {
    london: Book,
    new_york: Book,
    desk: D,
}

impl<D> Books<D> {
    fn on(desk: D) -> Self {
        Self {
            london: Book::locked_by("London", 80, 100, lock("London")),
            new_york: Book::locked_by("NewYork", 80, 100, lock("NewYork")),
            desk,
        }
    }

    fn named(&self, name: &str) -> &Book {
        if name == "London" {
            &self.london
        } else {
            &self.new_york
        }
    }
}

// snippet: deadlock-books
impl<D: Transfers> Booking for Books<D> {
    /// Moves `quantity` between the books named, on the desk.
    fn transfer(&self, from: &str, to: &str, quantity: i64) {
        // a book's lock isn't reentrant: from a book to itself is no move
        if from != to {
            self.desk
                .transfer(self.named(from), self.named(to), quantity);
        }
    }
}

impl<D> Books<D> {
    /// Whether both books are within their limits: the spec's Within.
    fn within_limits(&self) -> bool {
        fits(&self.london) && fits(&self.new_york)
    }
}

fn fits(book: &Book) -> bool {
    book.position() <= book.limit()
}
// end snippet

/// Books are alike when their positions are, whichever desk they're on.
impl<D> PartialEq for Books<D> {
    fn eq(&self, other: &Self) -> bool {
        self.london.position() == other.london.position()
            && self.new_york.position() == other.new_york.position()
    }
}

/// `Books { London: 80, NewYork: 80 }`.
impl<D> fmt::Debug for Books<D> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Books")
            .field("London", &self.london.position())
            .field("NewYork", &self.new_york.position())
            .finish()
    }
}

// snippet: deadlock-steps
/// Transfers between the two books, on whichever desk is given.
fn moves<D>(desk: D) -> SharedSteps<Books<D>>
where
    D: Transfers + Copy + Send + Sync + 'static,
{
    shared_steps(move || Books::on(desk))
        .step(
            "transfer",
            (books(), books(), quantities()),
            |books: &Books<D>, (from, to, quantity)| {
                books.transfer(from, to, quantity);
            },
        )
        .invariant("no book passes its limit", Books::within_limits)
        .compared()
}

fn books() -> impl Domain<&'static str> {
    elements(["London", "NewYork"])
}

fn quantities() -> impl Domain<i64> {
    integers::<i64>().at_least(1).at_most(20)
}
// end snippet

#[ignore = "fails on purpose: its page shows the failure"]
// snippet: deadlock-threads
#[test]
fn the_inherited_desk_never_deadlocks() {
    for_all(moves(TransferDesk)).threads(2).check();
}
// end snippet

#[ignore = "the page shows what it prints, run by its test"]
// snippet: deadlock-fixed
#[test]
fn the_fix_never_deadlocks() {
    for_all(moves(OrderedTransferDesk)).threads(2).check();
}
// end snippet

#[ignore = "the page shows what it prints, run by its test"]
// snippet: deadlock-pinned
#[test]
fn the_trace_tlc_found_stays_fixed() {
    for_all(moves(OrderedTransferDesk))
        .threads(2)
        .example([
            // the trace TLC found
            thread([step("transfer", ("London", "NewYork", 15_i64))]),
            thread([step("transfer", ("NewYork", "London", 15_i64))]),
        ])
        .check();
}
// end snippet

mod support;

#[test]
fn the_failure_is_the_pages() {
    support::failures(
        "deadlock",
        &[support::Failing {
            name: "inherited",
            test: "the_inherited_desk_never_deadlocks",
            seed: "0x2",
            under: &[],
        }],
    );
}

#[test]
fn the_passes_are_the_pages() {
    let passing = |name, test| support::Passing {
        name,
        test,
        seed: "0x2",
        under: &[],
    };
    support::passes(
        "deadlock-passes",
        &[
            passing("fixed", "the_fix_never_deadlocks"),
            passing("pinned", "the_trace_tlc_found_stays_fixed"),
        ],
    );
}
