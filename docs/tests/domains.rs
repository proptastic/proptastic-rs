//! The domains guide: numbers, strings, collections, map and filter, assume, structs and enums.

mod support;

use std::collections::{HashMap, HashSet};

use docs::trading::{Order, Side, Trade};
use proptastic::{
    Domain, alphabets, any, assume, at_least, at_most, domain, domain_of, elements, for_all,
    integers, lists, maps, one_of, sets, strings,
};
use support::Failing;

// snippet: quantities-and-prices
fn quantities() -> impl Domain<i32> + Clone {
    integers::<i32>().at_least(1).at_most(10_000)
}

fn prices_in_cents() -> impl Domain<i32> + Clone {
    integers::<i32>().greater_than(0).less_than(1_000_000)
}
// end snippet

// snippet: two-lots
#[test]
#[proptastic::property]
fn a_quantity_splits_into_two_lots() {
    for_all(quantities()).check(|quantity| {
        let first_lot = quantity / 2;
        let second_lot = quantity - first_lot;

        assert_eq!(first_lot + second_lot, quantity);
    });
}
// end snippet

// snippet: symbols-and-sides
fn symbols() -> impl Domain<String> + Clone {
    elements(["AAPL", "MSFT", "NVDA"]).map(String::from)
}

fn sides() -> impl Domain<Side> {
    any::<Side>()
}
// end snippet

// snippet: notes
fn notes() -> impl Domain<String> {
    strings().of_length(at_most(20))
}
// end snippet

// snippet: alphabets
fn tickers() -> impl Domain<String> {
    strings()
        .from(alphabets::UPPERCASE)
        .of_length((at_least(1), at_most(5)))
}

fn order_ids() -> impl Domain<String> {
    strings()
        .from([alphabets::UPPERCASE, alphabets::DIGITS])
        .of_length(12)
}
// end snippet

// snippet: non-blank
fn account_names() -> impl Domain<String> {
    strings().non_blank().single_line().of_length(at_most(40))
}
// end snippet

// snippet: names-are-never-blank
#[test]
#[proptastic::property]
fn an_account_name_trims_to_something() {
    for_all(account_names()).check(|name| assert!(!name.trim().is_empty()));
}
// end snippet

// snippet: collections
fn baskets() -> impl Domain<Vec<String>> {
    lists(symbols()).of_size((at_least(1), at_most(5)))
}

fn watchlists() -> impl Domain<HashSet<String>> {
    sets(symbols())
}

fn holdings() -> impl Domain<HashMap<String, i32>> {
    maps(symbols(), quantities())
}
// end snippet

// snippet: round-lots
fn round_lots() -> impl Domain<i32> {
    integers::<i32>()
        .at_least(1)
        .at_most(100)
        .map(|lots| lots * 100)
}

fn round_lots_by_filter() -> impl Domain<i32> {
    quantities().filter(|quantity| quantity % 100 == 0)
}
// end snippet

// snippet: round-lot-property
#[test]
#[proptastic::property]
fn a_round_lot_is_a_whole_number_of_hundreds() {
    for_all(round_lots()).check(|quantity| assert_eq!(quantity % 100, 0));
}
// end snippet

mod health {
    use super::*;

    #[ignore = "fails on purpose: its page shows the failure"]
    // snippet: health-round-lots
    #[test]
    #[proptastic::property]
    fn a_round_lot_is_a_whole_number_of_hundreds() {
        for_all(round_lots_by_filter()).check(|lot| assert_eq!(lot % 100, 0));
    }
    // end snippet

    /// A document format, which this page only needs to round-trip.
    struct Document;

    impl Document {
        fn format(text: &str) -> String {
            format!("<doc>{text}</doc>")
        }

        fn parse(formatted: &str) -> String {
            formatted["<doc>".len()..formatted.len() - "</doc>".len()].to_string()
        }
    }

    #[ignore = "fails on purpose: its page shows the failure"]
    // snippet: health-large
    #[test]
    #[proptastic::property]
    fn a_document_survives_a_round_trip() {
        for_all(strings().of_length(at_least(11_000))).check(|text| {
            let formatted = Document::format(&text);
            assert_eq!(Document::parse(&formatted), text);
        });
    }
    // end snippet

    // snippet: health-allowed
    #[test]
    #[proptastic::property]
    fn a_round_lot_by_filter_is_a_whole_number_of_hundreds() {
        for_all(round_lots_by_filter())
            .allow("filter", "this page shows the filter's cost")
            .check(|lot| assert_eq!(lot % 100, 0));
    }
    // end snippet
}

// snippet: excluding-zero
fn divisors() -> impl Domain<i32> {
    integers::<i32>()
        .at_least(-1_000)
        .at_most(1_000)
        .excluding([0])
}

#[test]
#[proptastic::property]
fn dividing_then_multiplying_gives_the_number_back() {
    // i32::MIN / -1 overflows, as proptastic found: leave it out
    let numbers = integers::<i32>().greater_than(i32::MIN);
    for_all((numbers, divisors())).check(|(number, divisor)| {
        let back = number / divisor * divisor + number % divisor;
        assert_eq!(back, number);
    });
}
// end snippet

/// `value` brought into `low..=high`.
fn clamp(value: i32, low: i32, high: i32) -> i32 {
    value.max(low).min(high)
}

// snippet: assume-a-range
#[test]
#[proptastic::property]
fn clamping_keeps_a_value_in_its_range() {
    let numbers = || integers::<i32>();
    for_all((numbers(), numbers(), numbers())).check(|(value, low, high)| {
        assume(low <= high);
        let clamped = clamp(value, low, high);
        assert!(low <= clamped && clamped <= high);
    });
}
// end snippet

#[ignore = "fails on purpose: its page shows the failure"]
// snippet: assume-too-much
#[test]
#[proptastic::property]
fn clamping_into_one_value_gives_that_value() {
    let numbers = || integers::<i32>();
    for_all((numbers(), numbers(), numbers())).check(|(value, low, high)| {
        assume(low == high);
        assert_eq!(clamp(value, low, high), low);
    });
}
// end snippet

// snippet: trades
fn trades() -> impl Domain<Trade> {
    let parts = (symbols(), sides(), quantities(), prices_in_cents());
    domain_of(parts, |(symbol, side, quantity, price_in_cents)| Trade {
        symbol,
        side,
        quantity,
        price_in_cents,
    })
}
// end snippet

#[ignore = "fails on purpose: its page shows the failure"]
// snippet: trade-value
#[test]
#[proptastic::property]
fn a_trade_s_value_is_its_quantity_times_its_price() {
    for_all(trades()).check(|trade| {
        let (quantity, price) = (trade.quantity, trade.price_in_cents);
        let expected = i64::from(quantity) * i64::from(price);

        assert_eq!(i64::from(trade.value_in_cents()), expected);
    });
}
// end snippet

// snippet: trades-by-name
fn trades_by_name() -> impl Domain<Trade> {
    domain(|source| Trade {
        symbol: source.draw(symbols()),
        side: source.draw(sides()),
        quantity: source.draw(quantities()),
        price_in_cents: source.draw(prices_in_cents()),
    })
}
// end snippet

// snippet: orders
fn orders() -> impl Domain<Order> {
    one_of((market_orders(), limit_orders()))
}

fn market_orders() -> impl Domain<Order> {
    domain_of((symbols(), quantities()), |(symbol, quantity)| {
        Order::Market { symbol, quantity }
    })
}

fn limit_orders() -> impl Domain<Order> {
    let parts = (symbols(), quantities(), prices_in_cents());
    domain_of(parts, |(symbol, quantity, limit_in_cents)| Order::Limit {
        symbol,
        quantity,
        limit_in_cents,
    })
}
// end snippet

// snippet: order-property
#[test]
#[proptastic::property]
fn an_order_names_its_symbol() {
    for_all(orders()).check(|order| {
        let description = order.describe();
        assert!(description.contains(order.symbol()), "{description}");
    });
}
// end snippet

// snippet: any-order
#[test]
#[proptastic::property]
fn any_order_names_its_symbol() {
    for_all(any::<Order>()).check(|order| {
        let description = order.describe();
        assert!(description.contains(order.symbol()), "{description}");
    });
}
// end snippet

// snippet: any-trades
fn any_trades() -> impl Domain<Trade> {
    any::<Trade>()
        .with(Trade::SYMBOL, symbols())
        .with(Trade::QUANTITY, quantities())
        .with(Trade::PRICE_IN_CENTS, prices_in_cents())
}
// end snippet

/// The domains the page shows but doesn't check draw what it says they draw.
#[test]
#[proptastic::property]
fn the_domains_draw_what_the_page_says() {
    for_all((notes(), tickers(), order_ids(), baskets())).check(|(note, ticker, id, basket)| {
        assert!(note.chars().count() <= 20);
        assert!((1..=5).contains(&ticker.len()) && ticker.chars().all(|c| c.is_ascii_uppercase()));
        assert_eq!(id.chars().count(), 12);
        assert!((1..=5).contains(&basket.len()));
    });
    for_all((watchlists(), holdings(), trades_by_name(), any_trades())).check(
        |(watchlist, holding, by_name, by_type)| {
            assert!(watchlist.len() <= 3 && holding.len() <= 3);
            assert!(by_name.quantity >= 1 && by_type.quantity >= 1 && by_type.price_in_cents > 0);
        },
    );
}

#[test]
fn the_failures_are_the_domains_pages() {
    let failing = |name, test| Failing {
        name,
        test,
        seed: "0x5eed",
        under: &[],
    };
    support::failures(
        "domains",
        &[
            failing(
                "health-round-lots",
                "health::a_round_lot_is_a_whole_number_of_hundreds",
            ),
            failing("health-large", "health::a_document_survives_a_round_trip"),
            failing(
                "assume-too-much",
                "clamping_into_one_value_gives_that_value",
            ),
            failing(
                "trade-value",
                "a_trade_s_value_is_its_quantity_times_its_price",
            ),
        ],
    );
}
