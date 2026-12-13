//! The pattern pages: each property finds its page's bug.

mod support;

use std::time::Duration;

use docs::patterns::tasks::{Identifier, by_priority};
use docs::patterns::{
    Basket, LIMIT, Playlist, PlaylistChange, combine, contains, cost_in_cents, money, split,
    stamps, tidy,
};
use jiff::civil::{Date, Time};
use proptastic::{
    Domain, alphabets, at_most, dates, elements, for_all, integers, lists, maps, one_of, strings,
    times,
};
use support::Failing;

#[ignore = "fails on purpose: its page shows the failure"]
// snippet: round-trip
#[test]
#[proptastic::property]
fn parsing_undoes_formatting() {
    for_all(integers::<u32>().at_most(1_000_000)).check(|cents| {
        assert_eq!(money::parse(&money::format(cents)), Some(cents));
    });
}
// end snippet

#[ignore = "fails on purpose: its page shows the failure"]
// snippet: time-round-trip
#[test]
#[proptastic::property]
fn a_time_reads_back_as_it_was_written() {
    let minutes = times::<Time>().every(Duration::from_secs(60));
    for_all(minutes).check(|time| {
        assert_eq!(stamps::read_time(&stamps::time(time)), Some(time));
    });
}
// end snippet

#[ignore = "fails on purpose: its page shows the failure"]
// snippet: date-round-trip
#[test]
#[proptastic::property]
fn a_date_reads_back_as_it_was_written() {
    for_all(dates::<Date>()).check(|date| {
        let text = stamps::date(date);
        assert_eq!(stamps::read_date(&text), Some(date));
    });
}
// end snippet

#[ignore = "fails on purpose: its page shows the failure"]
// snippet: order-laws
#[test]
fn by_priority_is_an_order() {
    for_all(integers::<i32>()).check_ord_by(by_priority);
}
// end snippet

#[ignore = "fails on purpose: its page shows the failure"]
// snippet: equality-laws
#[test]
fn identifiers_are_equal_as_they_hash() {
    let characters = [alphabets::LETTERS, alphabets::DIGITS, "_-"];
    let identifiers = strings().from(characters).map(Identifier);
    for_all(identifiers).check_eq();
}
// end snippet

#[ignore = "fails on purpose: its page shows the failure"]
// snippet: idempotence
#[test]
#[proptastic::property]
fn tidying_twice_is_tidying_once() {
    for_all(names()).check(|name| {
        let once = tidy(&name);
        let twice = tidy(&once);
        assert_eq!(once, twice);
    });
}
// end snippet

// snippet: names
/// Names as people type them: words, with any number of spaces around them.
fn names() -> impl Domain<String> {
    lists(elements(["Ada", " ", "Lovelace"]))
        .of_size(at_most(12))
        .map(|parts| parts.concat())
}
// end snippet

#[ignore = "fails on purpose: its page shows the failure"]
// snippet: invariant
#[test]
#[proptastic::property]
fn a_playlist_never_holds_more_than_five_songs() {
    for_all(lists(changes()).of_size(at_most(20))).check(|changes| {
        let mut playlist = Playlist::new();
        for change in &changes {
            change.apply_to(&mut playlist);
            let size = playlist.len();
            assert!(size <= LIMIT, "the playlist holds {size}");
        }
    });
}
// end snippet

// snippet: changes
fn changes() -> impl Domain<PlaylistChange> {
    one_of((
        songs().map(PlaylistChange::Add),
        songs().map(PlaylistChange::Remove),
    ))
}

fn songs() -> impl Domain<String> {
    elements(["Blackbird", "Yesterday"]).map(String::from)
}
// end snippet

#[ignore = "fails on purpose: its page shows the failure"]
// snippet: commutativity
#[test]
#[proptastic::property]
fn combining_baskets_in_either_order_agrees() {
    for_all((baskets(), baskets())).check(|(mine, yours)| {
        let one_way = combine(&mine, &yours);
        let other_way = combine(&yours, &mine);
        assert_eq!(one_way, other_way);
    });
}

fn baskets() -> impl Domain<Basket> {
    let fruit = elements(["apple", "pear"]).map(String::from);
    maps(fruit, integers::<u32>().at_least(1).at_most(9))
}
// end snippet

#[ignore = "fails on purpose: its page shows the failure"]
// snippet: conservation
#[test]
#[proptastic::property]
fn splitting_a_bill_keeps_every_cent() {
    let totals = integers::<u64>().at_most(100_000);
    let people = integers::<usize>().at_least(1).at_most(12);
    for_all((totals, people)).check(|(total_in_cents, people)| {
        let paid: u64 = split(total_in_cents, people).iter().sum();
        assert_eq!(paid, total_in_cents);
    });
}
// end snippet

#[ignore = "fails on purpose: its page shows the failure"]
// snippet: reference
#[test]
#[proptastic::property]
fn binary_search_agrees_with_a_scan() {
    for_all((sorted_lists(), digits())).check(|(sorted, target)| {
        let expected = sorted.contains(&target);
        assert_eq!(contains(&sorted, target), expected);
    });
}

fn sorted_lists() -> impl Domain<Vec<u32>> {
    lists(digits()).map(|mut values| {
        values.sort();
        values
    })
}

fn digits() -> impl Domain<u32> {
    integers::<u32>().at_most(9)
}
// end snippet

#[ignore = "fails on purpose: its page shows the failure"]
// snippet: metamorphic
#[test]
#[proptastic::property]
fn a_heavier_parcel_never_costs_less() {
    let weights = integers::<u32>().at_least(1).at_most(10_000);
    for_all((weights.clone(), weights)).check(|(weight_in_grams, extra_grams)| {
        let lighter = cost_in_cents(weight_in_grams);
        let heavier = cost_in_cents(weight_in_grams + extra_grams);
        assert!(heavier >= lighter, "the heavier parcel costs {heavier}");
    });
}
// end snippet

#[test]
fn the_failures_are_the_patterns() {
    let failing = |name, test| Failing {
        name,
        test,
        seed: "0x5eed",
        under: &[],
    };
    support::failures(
        "patterns",
        &[
            failing("round-trip", "parsing_undoes_formatting"),
            // Decisions 146 and 164: noon, a time edge, reads back as midnight.
            failing("time-round-trip", "a_time_reads_back_as_it_was_written"),
            failing("date-round-trip", "a_date_reads_back_as_it_was_written"),
            failing("order-laws", "by_priority_is_an_order"),
            failing("equality-laws", "identifiers_are_equal_as_they_hash"),
            failing("idempotence", "tidying_twice_is_tidying_once"),
            failing("invariant", "a_playlist_never_holds_more_than_five_songs"),
            failing("commutativity", "combining_baskets_in_either_order_agrees"),
            failing("conservation", "splitting_a_bill_keeps_every_cent"),
            failing("reference", "binary_search_agrees_with_a_scan"),
            // The page's own seed, as Java's page has one: a run that finds a parcel over 1 kg and
            // extra weight that tips it past 5 kg, and shrinks to the least of each, 1,001 and
            // 4,000 grams.
            Failing {
                name: "metamorphic",
                test: "a_heavier_parcel_never_costs_less",
                seed: "0x1",
                under: &[],
            },
        ],
    );
}
