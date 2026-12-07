//! What the macros write into a person's crate, under the lints a strict crate denies: clippy's
//! pedantic and nursery groups and rustc's stricter lints. `just clippy` checks every target with
//! warnings as errors, so a lint that fires on the macros' output fails CI here before it fails a
//! person's build. Each macro is used once, on the shapes it reads.

#![deny(
    clippy::pedantic,
    clippy::nursery,
    elided_lifetimes_in_paths,
    missing_debug_implementations,
    single_use_lifetimes,
    trivial_casts,
    trivial_numeric_casts,
    unreachable_pub,
    unused_qualifications,
    unused_results
)]

use proptastic::{Arbitrary, SourceForm, any, for_all, step_builder};

/// Which way a trade goes: a derive on an enum of unit variants, one weighted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Arbitrary, SourceForm)]
enum Side {
    Buy,
    #[proptastic(weighted = 3)]
    Sell,
}

/// A trade: a derive on a struct with named fields.
#[derive(Debug, Clone, PartialEq, Eq, Arbitrary, SourceForm)]
struct Trade {
    symbol: String,
    side: Side,
    quantity: i32,
}

/// An order: a derive on an enum with a struct variant and a tuple variant.
#[derive(Debug, Clone, PartialEq, Eq, Arbitrary, SourceForm)]
enum Order {
    Market { symbol: String, quantity: i32 },
    Limit(String, i32, u16),
}

/// A bank's steps: a trait with a step that opens an account, as a handle, and one that takes it.
#[step_builder]
trait Accounts {
    #[handle("account")]
    fn open(&mut self) -> u64;

    fn deposit(&mut self, #[handle("account")] to: u64, amount: i64);
}

/// A service's steps: a trait of `async fn`s, its steps awaited, with a handle.
#[step_builder]
trait Service {
    #[handle("session")]
    async fn connect(&mut self) -> u64;

    async fn send(&mut self, #[handle("session")] to: u64, bytes: Vec<u8>);
}

#[test]
fn the_derives_draw_under_strict_lints() {
    for_all((any::<Trade>(), any::<Order>())).check(|(trade, order)| {
        assert_eq!(trade.clone(), trade);
        assert_eq!(order.clone(), order);
    });
}

#[test]
fn the_steps_pin_under_strict_lints() {
    let pinned = [
        AccountsStep::open(),
        AccountsStep::deposit(accounts_step::account(1), 5),
    ];
    assert_eq!(pinned.len(), 2);
}

#[test]
fn async_steps_pin_under_strict_lints() {
    let pinned = [
        ServiceStep::connect(),
        ServiceStep::send(service_step::session(1), vec![1]),
    ];
    assert_eq!(pinned.len(), 2);
}
