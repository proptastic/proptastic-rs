//! Which two numbers trade an amount, though they start at different minimums (decision 216): the
//! contract's own shrinks, which every edition's test holds to.

use proptastic_files::choices::Choices;

use crate::checker::now;
use crate::shrink::{Ran, Replaying};
use crate::shrinking::shrunk_related;
use crate::spans::Label;
use crate::{IntoDomain, Source, integers};

/// What a shrink ended at, in how many runs and steps.
pub(super) type Ended = (String, u64, u64);

/// What `from` shrinks to, as a run shrinks it.
pub(super) fn shrunk<T>(
    pairs: impl IntoDomain<T>,
    fails: impl Fn(&T) -> bool,
    from: &str,
) -> Ended {
    let pairs = pairs.into_domain();
    let run = |mut source: Source| {
        let value = source.draw_in(Label::Draw, &pairs);
        Ran {
            drawn: Some(source.drawn()),
            failed: fails(&value),
        }
    };
    let from = Choices::parse(from).unwrap();
    let start = run(Source::spanned(from.choices()));
    assert!(start.failed);
    let mut test = Replaying(async |replay: &dyn Fn() -> Source| run(replay()));
    let ended = now(shrunk_related(start.drawn.unwrap(), &mut test));
    let text = ended.choices.kept().to_string();
    (text, ended.runs.into(), ended.steps.into())
}

fn sum_to_1000(&(left, right): &(i64, i64)) -> bool {
    left + right == 1_000
}

/// The contract's scenario `name`, shrunk from `from`.
fn scenario(name: &str, from: &str) -> Ended {
    let up_from = |least| integers::<i64>().at_least(least);
    match name {
        "a pair that overflows" => shrunk(
            (up_from(1), up_from(0)),
            |&(left, right)| left.checked_add(right).is_none(),
            from,
        ),
        "from 1 and from 0" => shrunk((1..=1_000, 0..=1_000), sum_to_1000, from),
        "one below 0" => shrunk((-1_000..=1_000, 0..=1_000), sum_to_1000, from),
        "unlike mosts" => shrunk((1..=999, 1..=1_000), sum_to_1000, from),
        "unlike types" => shrunk(
            (1..=1_000_i64, 0..=1_000_i32),
            |&(left, right)| left + i64::from(right) == 1_000,
            from,
        ),
        _ => panic!("no scenario {name}"),
    }
}

#[test]
fn a_shrink_is_every_edition_s_shrink() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../contract/v1.json");
    let contract: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let shrinks = contract["shrinks"]["amounts"]["shrinks"]
        .as_array()
        .unwrap();
    assert_eq!(shrinks.len(), 5);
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
