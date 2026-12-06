//! The fluent chain, shown: six patterns, the three report properties,
//! and two properties that fail on purpose so the report is checked.

use demo::*;
use proptastic::*;

// ------------------------------------------------------------------ domains

fn trades() -> impl Domain<Trade> {
    domain(|d| Trade {
        symbol: d.draw(elements(["AAPL", "MSFT"])).into(),
        quantity: d.draw(1..=1_000_000),
        side: d.draw(any::<Side>()),
    })
}

fn operations() -> impl Domain<Op> {
    one_of((
        domain(|d| Op::Deposit {
            to: d.draw(0..=1),
            amount: d.draw(1..=500),
        }),
        domain(|d| Op::Withdraw {
            from: d.draw(0..=1),
            amount: d.draw(1..=500),
        }),
        domain(|d| Op::Transfer {
            from: d.draw(0..=1),
            to: d.draw(0..=1),
            amount: d.draw(1..=500),
        }),
    ))
}

#[derive(Debug, SourceForm)]
struct Time {
    hour: u8,
    minute: u8,
}

/// The combined form: the domains first, then one closure builds the value.
fn times_of_day() -> impl Domain<Time> {
    domain_of((0..=23, 0..=59), |(hour, minute)| Time { hour, minute })
}

fn portfolios() -> impl Domain<Portfolio> {
    lists(integers::<i64>().at_least(-1_000_000).at_most(1_000_000))
        .of_size(at_most(20))
        .map(|positions| Portfolio { positions })
}

// -------------------------------------------------- the three report properties

#[test]
fn trades_round_trip() {
    for_all(trades()).check(|t| assert_eq!(decode(&encode(&t)), Some(t)));
}

#[test]
fn sort_keeps_size() {
    for_all(lists(integers::<i32>()))
        .example(vec![0, 0])
        .check(|xs| assert_eq!(xs.len(), sorted(&xs).len()));
}

#[test]
fn money_is_conserved() {
    for_all(lists(operations()).of_size(0..=50)).check(|ops| {
        let mut bank = Bank::new(100, 100);
        let mut expected = 200;
        for op in &ops {
            if bank.apply(op) {
                expected += op.change();
            }
            assert_eq!(bank.total(), expected);
        }
    });
}

// ------------------------------------------------------------ the six patterns

/// Idempotence. (Round trip is `trades_round_trip`, above.)
#[test]
fn normalising_twice_changes_nothing() {
    for_all(strings())
        .examples(["  a  b ".to_string(), "\t".to_string()])
        .check(|text| {
            let once = normalize_spaces(&text);
            assert_eq!(normalize_spaces(&once), once);
        });
}

/// Commutativity.
#[test]
fn trade_order_does_not_matter() {
    for_all((lists(trades()), lists(trades()))).check(|(a, b)| {
        let ab: Vec<Trade> = a.iter().chain(&b).cloned().collect();
        let ba: Vec<Trade> = b.iter().chain(&a).cloned().collect();
        assert_eq!(positions(&ab), positions(&ba));
    });
}

/// Conservation, with an assumption.
#[test]
fn transfer_keeps_the_total() {
    for_all((0..=1_000, 0..=1_000, 1..=1_000)).check(|(a, b, amount)| {
        assume(amount <= a);
        let mut bank = Bank::new(a, b);
        assert!(bank.apply(&Op::Transfer {
            from: 0,
            to: 1,
            amount
        }));
        assert_eq!(bank.total(), a + b);
    });
}

/// Equivalence, with a distribution.
#[test]
fn fast_median_matches_the_reference() {
    for_all(lists(integers::<i64>()).of_size((at_least(1), at_most(200))))
        .tries(500)
        .check(|xs| {
            classify(xs.len() % 2 == 0, "even length");
            classify(xs.len() % 2 == 1, "odd length");
            assert_eq!(median_fast(&xs), median_reference(&xs));
        });
}

/// Metamorphic, with a pinned seed.
#[test]
fn scaling_exposures_scales_risk() {
    for_all((portfolios(), 1..=10))
        .seed(0x2a)
        .check(|(p, k)| assert_eq!(gross_exposure(&p.scaled_by(k)), k * gross_exposure(&p)));
}

// --------------------------------------------------- the rest of the vocabulary

#[test]
fn the_other_domains_draw_what_they_say() {
    for_all((
        doubles(),
        booleans(),
        strings().of_length(1..=8),
        sets(0..10u8).of_size(1..=5),
        maps(elements(["a", "b", "c"]), booleans()).non_empty(),
        optionals(integers::<u8>().greater_than(0).less_than(10)),
    ))
    .check(|(x, _, s, set, map, digit)| {
        assert!(x.is_finite());
        assert!((1..=8).contains(&s.chars().count()));
        assert!((1..=5).contains(&set.len()) && set.iter().all(|&n| n < 10));
        assert!((1..=3).contains(&map.len()));
        assert!(digit.is_none_or(|n| (1..=9).contains(&n)));
    });
}

#[test]
fn a_time_of_day_round_trips_through_text() {
    for_all(times_of_day()).check(|t| {
        let text = format!("{:02}:{:02}", t.hour, t.minute);
        let (h, m) = text.split_once(':').unwrap();
        assert_eq!((h.parse(), m.parse()), (Ok(t.hour), Ok(t.minute)));
    });
}

/// Dependent values: the size decides the list's domain.
#[test]
fn a_drawn_size_decides_the_list() {
    let sized = integers::<usize>()
        .at_most(10)
        .flat_map(|n| lists(booleans()).of_size(n).map(move |xs| (n, xs)));
    for_all(sized).check(|(n, xs)| assert_eq!(xs.len(), n));
}

#[test]
fn filter_and_any_by_type() {
    for_all((any::<Side>(), integers::<u32>().filter(|n| n % 2 == 0)))
        .example((Side::Sell, 4))
        .via("written by hand")
        .check(|(side, even)| {
            assert!(matches!(side, Side::Buy | Side::Sell));
            assert_eq!(even % 2, 0);
        });
}

// ------------------------------------------------------------ failing on purpose

#[test]
/// Checks the aligned block: two spaces before the counterexample key,
/// the other keys right-aligned to it.
#[should_panic(
    expected = "  shrunk counterexample: xs = [0, 0]\n                 pin it: .example(vec![0, 0])\n"
)]
fn sorting_through_a_set_loses_duplicates() {
    for_all(lists(integers::<i32>())).check(|xs| assert_eq!(xs.len(), sorted_via_set(&xs).len()));
}

#[test]
/// Checks that `assert_eq!`'s own `left`/`right` block comes first,
/// untouched, then a blank line and the report.
#[should_panic(expected = r#"
  left: Some(Trade { symbol: "AAPL", quantity: 0, side: Buy })
 right: Some(Trade { symbol: "AAPL", quantity: 1000, side: Buy })

a_narrow_quantity_field_breaks_the_round_trip failed after "#)]
fn a_narrow_quantity_field_breaks_the_round_trip() {
    for_all(trades()).check(|t| assert_eq!(decode(&encode_narrow(&t)), Some(t)));
}
