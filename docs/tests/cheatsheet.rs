//! The cheatsheet: a property, its settings, domains, inside the check, a failure, steps from a
//! trait, threads, and async: a property and steps that await, and steps on tasks.

mod support;

use std::collections::BTreeSet;

use docs::cheatsheet::{Bank, BankingSteps, Counter, Tally};
use proptastic::alphabets::UPPERCASE;
use proptastic::{
    Domain, SharedSteps, any, assume, at_least, at_most, bytes, classify, domain_of, doubles,
    elements, ibans, isbns, lock, luhn_numbers, maps, one_of, optionals, record, require, sets,
    shared_steps, steps, strings, uuids, weighted,
};
use support::Failing;

fn sort(xs: &[i32]) -> Vec<i32> {
    let mut sorted = xs.to_vec();
    sorted.sort_unstable();
    sorted
}

/// Sorts through a set, which drops what's repeated.
fn by_set(xs: &[i32]) -> Vec<i32> {
    let set: BTreeSet<i32> = xs.iter().copied().collect();
    set.into_iter().collect()
}

// snippet: cheatsheet-property
use proptastic::{for_all, integers, lists};

#[test]
#[proptastic::property]
fn sort_keeps_size() {
    for_all(lists(integers::<i32>())) // which inputs
        .check(|xs| assert_eq!(sort(&xs).len(), xs.len()));
}
// end snippet

#[test]
#[proptastic::property]
fn the_settings_chain() {
    // snippet: cheatsheet-chain
    for_all(lists(integers::<i32>()))
        .example(vec![0, 0]) // runs first, every run
        .tries(1_000) // random tries after the examples
        .seed(0x5eed) // the same tries every run
        .check(|xs| assert_eq!(sort(&xs).len(), xs.len()));
    // end snippet
}

#[test]
#[proptastic::property]
fn two_draws() {
    // snippet: cheatsheet-two-draws
    for_all((integers::<i32>(), integers::<i32>())) // two draws
        .example((0, 1)) // a value for each
        .check(|(one, two)| assert_eq!(one.max(two), two.max(one)));
    // end snippet
}

#[test]
#[proptastic::property]
fn bounds_both_ways() {
    // snippet: cheatsheet-bounds
    let named = integers::<i32>().at_least(1).at_most(10);
    let ranged = 1..=10; // the same draws, as a range
    let sized = lists(1..=99_u32).of_size(1..=5); // sizes too
    // end snippet
    for_all((named, ranged, sized)).check(|(named, ranged, sized)| {
        assert!((1..=10).contains(&named) && (1..=10).contains(&ranged));
        assert!((1..=5).contains(&sized.len()));
    });
}

#[test]
#[proptastic::property]
fn the_domains_draw_what_they_say() {
    #[derive(Debug, Clone, proptastic::Arbitrary, proptastic::SourceForm)]
    struct Trade {
        code: String,
        quantity: i64,
    }
    impl Trade {
        fn new(code: String, quantity: i64) -> Self {
            Self { code, quantity }
        }
    }
    // snippet: cheatsheet-domains
    let counts = integers::<i64>().at_least(1).at_most(1_000);
    let prices = doubles::<f64>().finite().at_least(0.0);
    let codes = strings().of_length(3).from(UPPERCASE);
    let sides = elements(["buy", "sell"]);
    let baskets = lists(counts.clone()).of_size(at_least(1));
    let tags = sets(codes.clone());
    let stock = maps(codes.clone(), counts.clone());
    let notes = optionals(strings());
    let evens = integers::<i32>().map(|half| i64::from(half) * 2);
    let small = integers::<i64>().filter(|number| *number < 100);
    let mixed = one_of((weighted(3, evens), small));
    let parts = (codes.clone(), counts.clone());
    let trades = domain_of(parts, |(code, n)| Trade::new(code, n));
    let typed = any::<Trade>().with(Trade::QUANTITY, counts);
    let sizes = integers::<usize>().at_most(5);
    let sized = sizes.flat_map(|n| lists(sides.clone()).of_size(n));
    // end snippet
    for_all((prices, baskets, tags, stock, notes, mixed))
        .tries(50)
        .check(|(price, basket, tag, held, _, mixed)| {
            assert!(price >= 0.0 && price.is_finite() && !basket.is_empty());
            assert!(tag.iter().chain(held.keys()).all(|code| code.len() == 3));
            assert!(mixed % 2 == 0 || mixed < 100);
        });
    for_all((trades, typed, sized))
        .tries(50)
        .check(|(trade, typed, sized)| {
            assert!((1..=1_000).contains(&trade.quantity) && trade.code.len() == 3);
            assert!((1..=1_000).contains(&typed.quantity) && sized.len() <= 5);
        });
}

#[test]
#[proptastic::property]
fn the_formats_draw_what_they_say() {
    // snippet: cheatsheet-formats
    let ids = uuids();
    let cards = luhn_numbers();
    let accounts = ibans();
    let typos = isbns().mistyped();
    let skus = strings().matching("[A-Z]{3}-[0-9]{4}");
    let payloads = bytes().of_size(at_most(64));
    let encoded = bytes().in_base64();
    // end snippet
    for_all((ids, cards, accounts, typos))
        .tries(50)
        .check(|(_, card, _, _)| {
            assert!(!card.is_empty());
        });
    for_all((skus, payloads, encoded))
        .tries(50)
        .check(|(sku, payload, _)| {
            assert!(sku.len() == 8 && payload.len() <= 64);
        });
}

#[test]
#[proptastic::property]
fn inside_the_check() {
    // snippet: cheatsheet-inside
    let ints = || integers::<i32>().map(i64::from);
    for_all((ints(), ints())).check(|(num, den)| {
        assume(den != 0); // not a try: draw again
        classify(num == 0, "zero"); // counted
        require(10, num < 0, "negative"); // or fail
        assert_eq!(num / den * den + num % den, num);
    });
    // end snippet
}

#[ignore = "fails on purpose: the cheatsheet shows the failure"]
// snippet: cheatsheet-failing
#[test]
#[proptastic::property]
fn by_set_keeps_size() {
    for_all(lists(integers::<i32>())) // sorts through a set
        .check(|xs| assert_eq!(by_set(&xs).len(), xs.len()));
}
// end snippet

// snippet: cheatsheet-built-steps
fn built() -> BankingSteps<Bank> {
    BankingSteps::steps(Bank::default)
        .open()
        .deposit(1..=100) // a range, typed by the step, or any domain
        .withdraw(1..=100)
        .invariant("never below zero", Bank::none_below_zero)
        .show()
}
// end snippet

#[ignore = "fails on purpose: the cheatsheet shows the failure"]
// snippet: cheatsheet-built-check
#[test]
fn the_bank_keeps_its_books() {
    for_all(built()).check();
}
// end snippet

#[ignore = "fails on purpose: its pin is the bug"]
#[test]
fn the_bank_keeps_its_books_pinned() {
    use docs::cheatsheet::banking_step::*;
    // snippet: cheatsheet-built-pinned
    for_all(built())
        .example([open(), withdraw(account(1), 1_i64)]) // pasted
        .check();
    // end snippet
}

// snippet: cheatsheet-threads
fn a_counter() -> SharedSteps<Counter> {
    shared_steps(|| Counter::new(lock("counter")))
        .step("next", (), |c: &Counter, ()| record(c.next()))
}
// end snippet

#[ignore = "fails on purpose: the cheatsheet shows the failure"]
// snippet: cheatsheet-threads-check
#[test]
fn each_next_is_new() {
    for_all(a_counter()).threads(2).check();
}
// end snippet

/// Sorts as [`sort`] does, awaited, as a service would answer.
async fn sorted(xs: &[i32]) -> Vec<i32> {
    tokio::task::yield_now().await;
    sort(xs)
}

/// A payment in cents, awaited, as a service would convert it.
async fn convert(cents: i64) -> i64 {
    tokio::task::yield_now().await;
    cents
}

#[tokio::test]
async fn sort_sorts_awaited() {
    // snippet: cheatsheet-async-property
    for_all(lists(integers::<i32>()))
        .check_async(async |xs| assert!(sorted(&xs).await.is_sorted()))
        .await; // in a #[tokio::test]
    // end snippet
}

#[tokio::test]
async fn the_purse_stays_in_credit() {
    // snippet: cheatsheet-async-steps
    let purse = steps(|| 0_i64)
        .step_async("pay", 1..=9_i64, async |cents, paid| {
            *cents += convert(paid).await;
        })
        .invariant("never in debt", |cents| *cents >= 0);
    for_all(purse).check_async().await; // in a #[tokio::test]
    // end snippet
}

// snippet: cheatsheet-tasks
fn a_tally() -> SharedSteps<Tally> {
    let next = async |tally: &Tally, ()| record(tally.next().await);
    shared_steps(Tally::default).step_async("next", (), next)
}
// end snippet

#[ignore = "fails on purpose: the cheatsheet shows the failure"]
// snippet: cheatsheet-tasks-check
#[tokio::test]
async fn each_next_is_new_on_tasks() {
    for_all(a_tally()).tasks(2).check_async().await;
}
// end snippet

/// What the cheatsheet shows each failure print.
#[test]
fn the_failures_are_the_pages() {
    support::failures(
        "cheatsheet",
        &[
            Failing {
                name: "by-set",
                test: "by_set_keeps_size",
                seed: "0x5eed",
                under: &[],
            },
            Failing {
                name: "steps",
                test: "the_bank_keeps_its_books",
                seed: "0x5eed",
                under: &[],
            },
            Failing {
                name: "threads",
                test: "each_next_is_new",
                seed: "0x5eed",
                under: &[],
            },
            Failing {
                name: "tasks",
                test: "each_next_is_new_on_tasks",
                seed: "0x5eed",
                under: &[],
            },
        ],
    );
}

#[test]
#[proptastic::property]
fn the_dates_draw_what_they_say() {
    use jiff::SignedDuration;
    use jiff::civil::{Date, DateTime, Time, Weekday::*, date};
    use proptastic::serials::Serial;
    use proptastic::zones::zones;
    use proptastic::{date_times, dates, durations, times};
    use std::time::Duration;
    // snippet: cheatsheet-dates
    let days = dates::<Date>().at_least(date(2026, 1, 1));
    let weekdays = dates::<Date>().excluding([Saturday, Sunday]);
    let slots = times::<Time>().every(Duration::from_secs(15 * 60));
    let waits = durations::<SignedDuration>().at_least(SignedDuration::ZERO);
    let zoned = date_times::<DateTime>().in_zones(zones());
    let cells = dates::<Date>().in_serials(Serial::Excel1900);
    // end snippet
    for_all((days, weekdays, slots))
        .tries(50)
        .check(|(day, weekday, slot)| {
            assert!(day >= date(2026, 1, 1));
            assert!(!matches!(weekday.weekday(), Saturday | Sunday));
            assert!(slot.minute() % 15 == 0 && slot.second() == 0);
        });
    for_all((waits, zoned, cells))
        .tries(50)
        .check(|(wait, _, _)| assert!(wait >= SignedDuration::ZERO));
}
