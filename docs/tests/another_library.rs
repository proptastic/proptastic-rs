//! "A type from another library": jiff's dates and rusty-money's amounts, drawn as proptastic's
//! own integers and mapped to theirs, each domain saying how its values are written.

use docs::settlement::settle;
use jiff::ToSpan;
use jiff::civil::{Date, Weekday, date};
use proptastic::{Domain, Writes, domain, elements, for_all, integers};
use rust_decimal::Decimal;
use rusty_money::iso::{BHD, Currency, GBP, JPY, KWD, USD};
use rusty_money::{FormattableCurrency, Money, Round};

// snippet: foreign-dates
/// A weekday of the 52 weeks from Monday 5 January 2026, by construction.
fn weekdays() -> impl Writes<Date> {
    let monday = date(2026, 1, 5);
    integers::<i64>()
        .at_least(0)
        .at_most(52 * 5 - 1)
        .map(move |n| monday + (n / 5 * 7 + n % 5).days())
        .written_as(|day| {
            let (year, month, day) = (day.year(), day.month(), day.day());
            format!("date({year}, {month}, {day})")
        })
}
// end snippet

#[ignore = "fails on purpose: its page shows the failure"]
// snippet: foreign-settles-on-a-weekday
#[test]
#[proptastic::property]
fn a_trade_settles_on_a_weekday() {
    for_all(weekdays()).check(|trade| {
        let day = settle(trade).weekday();
        assert!(
            day != Weekday::Saturday && day != Weekday::Sunday,
            "{day:?}"
        );
    });
}
// end snippet

// snippet: foreign-money
type Amount = Money<'static, Currency>;

const CURRENCIES: [&Currency; 5] = [USD, JPY, GBP, BHD, KWD];

/// An amount drawn as minor units: always valid for its currency.
fn money() -> impl Writes<Amount> {
    domain(|source| {
        let currency = source.draw(elements(CURRENCIES));
        let minor = source.draw(minor_units(1_000_000_000));
        Money::from_minor(minor, currency)
    })
    .written_as(|amount| {
        let code = amount.currency().code();
        let minor = amount.to_minor_units();
        format!("Money::from_minor({minor}, {code})")
    })
}

/// Beside an amount in a tuple, so it says how it writes too.
fn minor_units(most: i64) -> impl Writes<i64> {
    integers::<i64>().at_least(-most).at_most(most)
}
// end snippet

// snippet: foreign-money-properties
#[test]
#[proptastic::property]
fn adding_then_taking_away_gives_the_amount_back() {
    for_all((money(), minor_units(1_000_000))).check(|(amount, minor)| {
        let other = Money::from_minor(minor, amount.currency());

        let back = amount.add(other).unwrap().sub(other).unwrap();
        assert_eq!(back, amount);
    });
}

#[test]
#[proptastic::property]
fn a_split_sums_back_to_the_whole() {
    for_all((money(), 1_u32..=12)).check(|(amount, parts)| {
        let shares = amount.split(parts).unwrap();

        let mut total = Money::from_minor(0, amount.currency());
        for share in &shares {
            total = total.add(*share).unwrap();
        }
        assert_eq!(total, amount);
        let minor = shares.iter().map(Money::to_minor_units);
        let (least, most) = (minor.clone().min(), minor.max());
        assert!(most.unwrap() - least.unwrap() <= 1);
    });
}

#[test]
#[proptastic::property]
fn rounding_a_fee_keeps_the_currencys_places() {
    // a rate from 0 to 1, in four places
    let rates = integers::<i64>()
        .at_most(10_000)
        .map(|n| Decimal::new(n, 4))
        .written_as(|rate| format!("Decimal::new({}, 4)", rate.mantissa()));
    for_all((money(), rates)).check(|(amount, rate)| {
        let places = amount.currency().exponent();
        let fee = amount.mul(rate).unwrap().round(places, Round::HalfEven);

        // a fee on nothing is 0, with no places
        assert!(fee.amount().scale() <= places);
        let exact = amount.amount() * rate;
        let off = (fee.amount() - exact).abs();
        assert!(off <= Decimal::new(5, places + 1));
    });
}
// end snippet

#[ignore = "fails on purpose: its page shows the failure"]
// snippet: foreign-money-fee
#[test]
#[proptastic::property]
fn a_fee_is_never_zero() {
    let one_percent = Decimal::new(1, 2);
    for_all(money().filter(|amount| !amount.is_zero())).check(|amount| {
        let places = amount.currency().exponent();
        let fee = amount.mul(one_percent).unwrap();
        assert!(!fee.round(places, Round::HalfEven).is_zero());
    });
}
// end snippet

mod support;

#[test]
fn the_failures_are_the_pages() {
    let failing = |name, test| support::Failing {
        name,
        test,
        seed: "0x5eed",
        under: &[],
    };
    support::failures(
        "another-library",
        &[
            failing("settles", "a_trade_settles_on_a_weekday"),
            failing("fee", "a_fee_is_never_zero"),
        ],
    );
}
