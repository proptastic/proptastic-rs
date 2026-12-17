//! How values are drawn: the domains its page shows, a SKU that doesn't read back, and a
//! requirement the drawn baskets don't meet.

mod support;

use proptastic::{
    Domain, at_least, at_most, elements, for_all, integers, lists, one_of, require, strings,
    weighted,
};
use support::Failing;

// snippet: quantities
fn quantities() -> impl Domain<u32> {
    integers::<u32>().at_least(1).at_most(10_000)
}
// end snippet

// snippet: a-nan-bug
fn largest(numbers: &[f64]) -> f64 {
    let mut largest = f64::NEG_INFINITY;
    for &number in numbers {
        if number > largest {
            largest = number;
        }
    }
    largest
}
// end snippet

// snippet: mostly-buying
fn sides_mostly_buying() -> impl Domain<&'static str> {
    elements(["BUY", "BUY", "BUY", "SELL"])
}
// end snippet

// snippet: weighted-sides
fn sides_weighted() -> impl Domain<&'static str> {
    one_of((weighted(3, elements(["BUY"])), elements(["SELL"])))
}
// end snippet

// snippet: century-edges
fn years() -> impl Domain<u32> {
    let years = integers::<u32>().at_least(1).at_most(3000);
    years.edges([1600, 1700, 1800, 1900, 2000, 2100])
}
// end snippet

// snippet: near-the-break
fn quantities_near_the_break() -> impl Domain<u32> {
    one_of((quantities(), elements([999, 1_000, 1_001])))
}
// end snippet

// snippet: sequences
fn sequences() -> impl Domain<String> {
    strings().from("ACGT").of_length((at_least(1), at_most(12)))
}
// end snippet

/// A stock-keeping unit, `ABC-0042`: its letters, and its number.
struct Sku {
    letters: String,
    number: u32,
}

impl Sku {
    /// The SKU `text` writes. Its bug: the number's leading zeros are lost.
    fn parse(text: &str) -> Option<Sku> {
        let (letters, number) = text.split_once('-')?;
        let number = number.parse().ok()?;
        Some(Sku {
            letters: letters.to_string(),
            number,
        })
    }

    fn text(&self) -> String {
        format!("{}-{}", self.letters, self.number)
    }
}

// snippet: skus
fn skus() -> impl Domain<String> {
    strings().matching("[A-Z]{3}-[0-9]{4}")
}
// end snippet

#[ignore = "fails on purpose: its page shows the failure"]
// snippet: sku-round-trip
#[test]
#[proptastic::property]
fn a_sku_reads_back_as_written() {
    for_all(skus()).check(|sku| {
        assert_eq!(Sku::parse(&sku).map(|parsed| parsed.text()), Some(sku));
    });
}
// end snippet

// snippet: longer-baskets
fn longer_baskets() -> impl Domain<Vec<u32>> {
    lists(integers::<u32>().at_least(1).at_most(99)).average_size(20.0)
}
// end snippet

#[ignore = "fails on purpose: its page shows the failure"]
// snippet: half-the-baskets
#[test]
#[proptastic::property]
fn half_the_longer_baskets_hold_twenty() {
    let prices = integers::<u32>().at_least(1).at_most(99);
    for_all(lists(prices).average_size(20.0)).check(|basket| {
        require(50, basket.len() >= 20, "twenty items or more");
    });
}
// end snippet

/// The domains above draw what their pages say they draw.
#[test]
#[proptastic::property]
fn the_domains_draw_what_the_page_says() {
    let sides = (sides_mostly_buying(), sides_weighted());
    for_all((quantities(), sides, years(), quantities_near_the_break())).check(
        |(quantity, (side, weighted), year, near)| {
            assert!((1..=10_000).contains(&quantity) && (1..=10_000).contains(&near));
            assert!(["BUY", "SELL"].contains(&side) && ["BUY", "SELL"].contains(&weighted));
            assert!((1..=3000).contains(&year));
        },
    );
    for_all((sequences(), longer_baskets())).check(|(sequence, basket)| {
        assert!((1..=12).contains(&sequence.chars().count()));
        assert!(sequence.chars().all(|base| "ACGT".contains(base)));
        assert!(basket.iter().all(|price| (1..=99).contains(price)));
    });
    assert_eq!(largest(&[1.0, f64::NAN, 2.0]), 2.0);
}

#[test]
fn the_failures_are_the_drawing_pages() {
    let failing = |name, test| Failing {
        name,
        test,
        seed: "0x5eed",
        under: &[],
    };
    support::failures(
        "drawing",
        &[
            failing("sku", "a_sku_reads_back_as_written"),
            failing("half-the-baskets", "half_the_longer_baskets_hold_twenty"),
        ],
    );
}

/// The drawing page's Rust tab: the range `1..=10_000_u32` draws exactly what `quantities()`
/// draws, value for value from the same seed, as a range is its bounds.
#[test]
fn a_range_draws_value_for_value_what_quantities_draws() {
    let drawn = |domain: &dyn Fn(&mut proptastic::Source) -> u32| {
        let mut source = proptastic::Source::random(0x5eed);
        (0..2_000)
            .map(|_| domain(&mut source))
            .collect::<Vec<u32>>()
    };
    let by_range = drawn(&|source| source.draw(1..=10_000_u32));
    let by_word = drawn(&|source| source.draw(quantities()));
    assert_eq!(by_range, by_word);
}
