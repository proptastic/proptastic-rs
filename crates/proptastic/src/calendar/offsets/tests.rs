use super::*;
use crate::domains::{replayed, sampled};

/// An offset as `java.time` writes it, `Z`, `+05:30`.
fn written(seconds: i32) -> String {
    if seconds == 0 {
        return "Z".to_string();
    }
    let sign = if seconds < 0 { '-' } else { '+' };
    let minutes = seconds.abs() / 60;
    format!("{sign}{:02}:{:02}", minutes / 60, minutes % 60)
}

/// What Java's `OffsetDomain` draws from each text's choices, printed by Java's edition.
#[test]
fn an_offset_draws_from_its_choices_as_java_s_edition_does() {
    let far = format!("0 {}", u64::MAX);
    let goldens = [
        ("", "Z"),
        ("0 1", "+00:01"),
        ("0 2", "-00:01"),
        ("0 1080", "-09:00"),
        ("0 2160", "-18:00"),
        ("1 0", "Z"),
        ("1 1", "-03:30"),
        ("1 2", "+05:30"),
        ("1 9", "-18:00"),
        (&far, "-18:00"),
    ];
    for (choices, wanted) in goldens {
        assert_eq!(
            written(replayed(Offsets::new(), choices).0),
            wanted,
            "{choices}"
        );
    }
    assert_eq!(replayed(Offsets::new(), "").1, "0/0 0/2160");
}

#[test]
fn an_offset_s_plain_choices_are_its_minutes_from_utc() {
    let offsets = Offsets::new();
    assert_eq!(
        offsets.plain_choices(&(5 * 3_600 + 30 * 60)),
        Some(vec![0, 659])
    );
    assert_eq!(offsets.plain_choices(&-60), Some(vec![0, 2]));
    assert_eq!(offsets.plain_choices(&30), None);
    assert_eq!(offsets.plain_choices(&(19 * 3_600)), None);
    let parsed = proptastic_files::choices::Choices::parse("1 2").unwrap();
    let mut source = Source::replay(&parsed);
    source.draw(&offsets);
    let plain = proptastic_files::choices::Choices::from(source.drawn().plain.unwrap());
    assert_eq!(plain.text(), "0/0 659/2160");
}

/// Each offset is whole minutes within 18 hours, and an edge about one try in five.
#[test]
fn utc_and_the_edges_come_up_about_one_try_in_five() {
    let drawn = sampled(Offsets::new(), 0x5eed, 40_000);
    assert!(
        drawn
            .iter()
            .all(|seconds| seconds % 60 == 0 && seconds.abs() <= 18 * 3_600)
    );
    let edges = drawn
        .iter()
        .filter(|seconds| EDGES.contains(seconds))
        .count();
    let share = 100.0 * edges as f64 / drawn.len() as f64;
    assert!((share - 20.0).abs() < 1.0, "{share}");
}

/// The domains catalogue's shares for `offsets()`.
#[test]
fn the_shares_are_the_catalogue_s() {
    let drawn = sampled(Offsets::new(), 0x5eed, 40_000);
    crate::domains::shares_held(
        &drawn,
        &[
            (&|seconds: &i32| *seconds == 0, 2.1),
            (
                &|seconds: &i32| !(-12 * 3_600..=14 * 3_600).contains(seconds),
                25.9,
            ),
            (&|seconds: &i32| seconds % 3_600 == 0, 4.9),
            (&|_: &i32| true, 67.1),
        ],
    );
}
