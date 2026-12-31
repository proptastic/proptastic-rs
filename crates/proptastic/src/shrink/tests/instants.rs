//! How far an instant shrinks across midnight (decision 227): the contract's own shrinks, which
//! every edition's test holds to.

use std::time::{Duration, SystemTime};

use proptastic_files::choices::Choices;

use super::amounts::{Ended, shrunk};
use crate::domains::Instants;
use crate::{Domain, Source, instants};

/// The first second past what a signed 32-bit number of them since 1970 holds:
/// 2038-01-19T03:14:08Z.
const PAST: u64 = 1 << 31;

/// The instant `seconds` after 1970.
fn at(seconds: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(seconds)
}

fn on_seconds() -> Instants<SystemTime> {
    instants().every(Duration::from_secs(1))
}

fn late(instant: &SystemTime) -> bool {
    *instant >= at(PAST)
}

/// The contract's scenario `name`, shrunk from `from`.
fn scenario(name: &str, from: &str) -> Ended {
    // 1901-12-13T20:45:52Z, the first a signed 32-bit number holds.
    let first = SystemTime::UNIX_EPOCH - Duration::from_secs(PAST);
    match name {
        "one side" => shrunk(on_seconds(), late, from),
        "either side" => shrunk(on_seconds(), |at| late(at) || *at < first, from),
        // 2030-01-01T00:00:00Z.
        "past the shorter side" => shrunk(on_seconds().at_least(at(1_893_456_000)), late, from),
        "any time" => shrunk(instants::<SystemTime>(), late, from),
        // 2038-01-20T00:00:00Z.
        "a bound's own day" => shrunk(on_seconds().at_most(at(2_147_558_400)), late, from),
        "two instants" => shrunk(
            (on_seconds(), on_seconds()),
            |(one, two)| late(one) && late(two),
            from,
        ),
        // 2001-01-01T23:59:59Z.
        "the anchor's own day" => shrunk(on_seconds(), |day| *day >= at(978_393_599), from),
        "before 2001" => shrunk(on_seconds(), |at| *at < first, from),
        _ => panic!("no scenario {name}"),
    }
}

#[test]
fn an_instant_shrinks_as_every_edition_s_does() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../contract/v1.json");
    let contract: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let shrinks = contract["shrinks"]["instants"]["shrinks"]
        .as_array()
        .unwrap();
    assert_eq!(shrinks.len(), 8);
    for each in shrinks {
        let said = |key: &str| each[key].as_str().unwrap();
        let count = |key: &str| each[key].as_u64().unwrap();
        let name = said("name");
        assert_eq!(
            scenario(name, said("from")),
            (said("found").to_owned(), count("runs"), count("steps")),
            "{name}"
        );
    }
}

/// An edge's member says nothing of the day before, and a random try keeps no days.
#[test]
fn only_a_day_drawn_from_its_place_is_said() {
    let days = |mut source: Source| {
        instants::<SystemTime>().draw(&mut source);
        source.drawn().days
    };
    let choices = |text: &str| Choices::parse(text).unwrap();
    let plain = choices("0/0 5/73413 7/86399 0/1");
    let edge = choices("1/1 0/6 0/1 7/86399 0/1");
    assert_eq!(days(Source::spanned(plain.choices())), [1]);
    assert!(days(Source::spanned(edge.choices())).is_empty());
    assert!(days(Source::replay(&plain)).is_empty());
}
