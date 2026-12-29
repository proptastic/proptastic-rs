//! What's timed: the same properties, by the same names, in every edition of proptastic. Those
//! that fail are timed to the end of shrinking and the report.

use proptastic::{Domain, assume, for_all, integers, lists, steps, strings};

/// One property timed: whether it fails, and whether it's timed only with `--slow`.
pub(crate) struct Scenario {
    pub(crate) name: &'static str,
    pub(crate) fails: bool,
    pub(crate) slow: bool,
    pub(crate) check: fn(),
}

const fn passes(name: &'static str, check: fn()) -> Scenario {
    Scenario {
        name,
        fails: false,
        slow: false,
        check,
    }
}

const fn fails(name: &'static str, check: fn()) -> Scenario {
    Scenario {
        fails: true,
        ..passes(name, check)
    }
}

pub(crate) const SCENARIOS: &[Scenario] = &[
    passes("integer", integer),
    passes("integers", four_integers),
    passes("list", list),
    passes("string", string),
    passes("strings", list_of_strings),
    passes("pattern", pattern),
    passes("map", mapped),
    passes("filter", filtered),
    passes("assume", assumed),
    passes("steps", counter),
    passes("every-state", small_shop),
    passes("suite", suite),
    fails("shrink-integer", shrink_integer),
    fails("shrink-list", shrink_list),
    fails("shrink-string", shrink_string),
    fails("shrink-steps", shrink_steps),
    Scenario {
        slow: true,
        ..passes("every-state-100", large_shop)
    },
];

/// The seed every scenario draws from, so two runs time the same work.
const SEED: u64 = 0x5eed;

fn integer() {
    for_all(integers::<i32>())
        .id("integer")
        .seed(SEED)
        .check(|n| assert_eq!(n.wrapping_add(0), n));
}

/// A test suite's 300 properties, each one try, so what a property costs beside its tries, its
/// files above all, and whether that grows with how many properties a suite has.
fn suite() {
    for n in 0..300 {
        for_all(integers::<i32>())
            .id(&format!("suite-{n}"))
            .seed(SEED)
            .tries(1)
            .check(|n| assert_eq!(n.wrapping_add(0), n));
    }
}

fn four_integers() {
    let n = || integers::<i32>();
    for_all((n(), n(), n(), n()))
        .id("integers")
        .seed(SEED)
        .check(|(a, b, c, d)| assert_eq!(a ^ b ^ c ^ d, d ^ c ^ b ^ a));
}

fn list() {
    for_all(lists(integers::<i32>()))
        .id("list")
        .seed(SEED)
        .check(|list| {
            let mut sorted = list.clone();
            sorted.sort_unstable();
            assert_eq!(sorted.len(), list.len());
        });
}

fn string() {
    for_all(strings())
        .id("string")
        .seed(SEED)
        .check(|text| assert!(text.chars().count() <= text.len()));
}

fn list_of_strings() {
    for_all(lists(strings()))
        .id("strings")
        .seed(SEED)
        .check(|texts| {
            assert!(texts.concat().len() >= texts.iter().map(String::len).max().unwrap_or(0))
        });
}

fn pattern() {
    for_all(strings().matching("[a-z]{1,8}@[a-z]{1,8}\\.(com|org)"))
        .id("pattern")
        .seed(SEED)
        .check(|address| assert!(address.contains('@')));
}

fn mapped() {
    let point = integers::<i32>().map(|n| [n, n]);
    for_all(point)
        .id("map")
        .seed(SEED)
        .check(|point| assert_eq!(point.len(), 2));
}

fn filtered() {
    for_all(integers::<i32>().filter(|n| n % 2 == 0))
        .id("filter")
        .seed(SEED)
        .check(|n| assert_eq!(n % 2, 0));
}

fn assumed() {
    for_all(integers::<i32>())
        .id("assume")
        .seed(SEED)
        .check(|n| {
            assume(n % 2 == 0);
            assert_eq!(n % 2, 0);
        });
}

fn counter() {
    let model = steps(|| 0_i64)
        .step(
            "add",
            integers::<i64>().at_least(0).at_most(9),
            |total: &mut i64, n| *total += n,
        )
        .step("clear", (), |total: &mut i64, ()| *total = 0)
        .invariant("never below 0", |total| *total >= 0);
    for_all(model).id("steps").seed(SEED).check();
}

/// What a shop took and gave back.
#[derive(Default)]
struct Purchase {
    paid: u64,
    refunded: u64,
}

fn shop(most: u64) {
    let gold = integers::<u64>().at_least(1).at_most(most);
    let model = steps(Purchase::default)
        .step("pay", gold.clone(), move |purchase: &mut Purchase, gold| {
            assume(purchase.paid + gold <= most * 4);
            purchase.paid += gold;
        })
        .step("refund", gold, |purchase: &mut Purchase, gold| {
            if gold <= purchase.paid - purchase.refunded {
                purchase.refunded += gold;
            }
        })
        .invariant("never refund more than was paid", |shop| {
            shop.refunded <= shop.paid
        });
    for_all(model)
        .id("every-state")
        .seed(SEED)
        .in_every_state(|shop| (shop.paid, shop.refunded))
        .limit(100_000_000)
        .check();
}

fn small_shop() {
    shop(5);
}

fn large_shop() {
    shop(100);
}

fn shrink_integer() {
    for_all(integers::<i32>())
        .id("shrink-integer")
        .seed(SEED)
        .check(|n| assert!(n < 1_000));
}

fn shrink_list() {
    for_all(lists(integers::<i32>()))
        .id("shrink-list")
        .seed(SEED)
        .check(|list| assert!(list.iter().map(|&n| i64::from(n)).sum::<i64>() < 1_000));
}

fn shrink_string() {
    for_all(strings())
        .id("shrink-string")
        .seed(SEED)
        .check(|text| assert!(text.chars().count() < 5));
}

fn shrink_steps() {
    let model = steps(|| 0_i64)
        .step(
            "add",
            integers::<i64>().at_least(0).at_most(9),
            |total: &mut i64, n| *total += n,
        )
        .step("clear", (), |total: &mut i64, ()| *total = 0)
        .invariant("under 20", |total| *total < 20);
    for_all(model).id("shrink-steps").seed(SEED).check();
}
