use std::collections::HashMap;

use super::*;
use crate::domains::{replayed, sampled};
use crate::settings::Settings;
use crate::{any, for_all};

/// What a property over `domain` that fails on every value says once shrunk from `seed`.
fn failure(domain: impl Writes<Uuid>, id: &str, seed: u64) -> String {
    let dir = std::env::temp_dir().join(format!(
        "proptastic-uuids-{}-{id}-{seed:x}",
        std::process::id()
    ));
    let variables = HashMap::from([
        ("PROPTASTIC_DIR", dir.display().to_string()),
        ("PROPTASTIC_CORPUS", "off".to_string()),
        ("PROPTASTIC_REPLAY", "false".to_string()),
    ]);
    let settings = Settings::read(&|name| variables.get(name).cloned());
    let ended = for_all(domain).id(id).seed(seed).run(settings, |id: Uuid| {
        assert_eq!(id.to_string(), "", "fails for any UUID")
    });
    let _ = std::fs::remove_dir_all(dir);
    ended.unwrap_err()
}

/// What Java's `UuidDomain` draws from each text's choices, printed by Java's edition.
#[test]
fn a_uuid_draws_from_its_choices_as_java_s_edition_does() {
    let goldens = [
        ("", "00000000-0000-4000-8000-000000000000"),
        ("1", "00000000-0000-7000-8000-000000000000"),
        ("0 5 9", "00000000-0000-4005-8000-000000000009"),
        ("0 0 0 1 1", "ffffffff-ffff-ffff-ffff-ffffffffffff"),
        (
            "1 18446744073709551615 18446744073709551615",
            "ffffffff-ffff-7fff-bfff-ffffffffffff",
        ),
    ];
    for (choices, wanted) in goldens {
        assert_eq!(
            replayed(uuids(), choices).0.to_string(),
            wanted,
            "{choices}"
        );
    }
    assert_eq!(
        replayed(uuids(), "").1,
        "0/1 0/1152921504606846975 0/4611686018427387903 0/0"
    );
    assert_eq!(
        replayed(uuids(), "0 0 0 1").1,
        "0/1 0/1152921504606846975 0/4611686018427387903 1/1 0/1"
    );
}

#[test]
fn every_uuid_but_the_nil_and_the_max_is_version_4_or_7_with_its_variant() {
    let drawn = sampled(uuids(), 0x5eed, 3_000);
    let plain: Vec<&Uuid> = drawn
        .iter()
        .filter(|id| !id.is_nil() && !id.is_max())
        .collect();
    assert!(plain.iter().all(|id| {
        matches!(id.get_version_num(), 4 | 7) && id.get_variant() == uuid::Variant::RFC4122
    }));
    assert!(plain.iter().any(|id| id.get_version_num() == 7));
    assert!(drawn.contains(&Uuid::nil()));
    assert!(drawn.contains(&Uuid::max()));
}

/// The domains catalogue's shares, as Java's edition measures them over 40,000 draws from
/// `0x5eed` (its `docs/src/data/drawing.json`): 40.1%, 39.7%, 10.0% and 10.2%. Rust's draws are
/// held to them within a point, the noise of 40,000 draws being under a quarter of one.
#[test]
fn the_shares_are_the_catalogue_s() {
    let drawn = sampled(uuids(), 0x5eed, 40_000);
    let share = |holds: fn(&Uuid) -> bool| {
        100.0 * drawn.iter().filter(|id| holds(id)).count() as f64 / drawn.len() as f64
    };
    let measured = [
        share(|id| !id.is_nil() && !id.is_max() && id.get_version_num() == 4),
        share(|id| !id.is_max() && id.get_version_num() == 7),
        share(Uuid::is_nil),
        share(Uuid::is_max),
    ];
    for (measured, java) in measured.into_iter().zip([40.1, 39.7, 10.0, 10.2]) {
        assert!((measured - java).abs() < 1.0, "{measured} against {java}");
    }
}

/// Whatever the seed, a failure shrinks to the anchor, never to the nil UUID, an edge of fewer
/// choices, and pins it as its text parsed.
#[test]
fn a_failure_shrinks_to_the_anchor_not_the_nil_uuid() {
    for seed in 1..=100 {
        let said = failure(uuids(), "any_uuid_fails", seed);
        assert!(
            said.contains("counterexample: 00000000-0000-4000-8000-000000000000\n"),
            "seed {seed}: {said}"
        );
        assert!(
            said.contains(
                ".example(\"00000000-0000-4000-8000-000000000000\".parse::<Uuid>().unwrap())"
            ),
            "seed {seed}: {said}"
        );
    }
}

#[test]
fn a_uuid_by_type_is_drawn_as_uuids_draws_it() {
    for choices in ["", "1 7 9", "0 0 0 1 1"] {
        assert_eq!(replayed(any::<Uuid>(), choices), replayed(uuids(), choices));
    }
    let said = failure(any::<Uuid>(), "any_uuid_by_type_fails", 0x5eed);
    assert!(said.contains("counterexample: 00000000-0000-4000-8000-000000000000\n"));
}

#[test]
fn a_uuid_is_shown_as_its_text_and_written_as_it_parsed() {
    let id = Uuid::from_u128(0x67e5_5044_10b1_426f_9247_bb68_0e5f_e0c8);
    assert_eq!(id.shown().flat(), "67e55044-10b1-426f-9247-bb680e5fe0c8");
    assert_eq!(
        id.source_form().unwrap().flat(),
        "\"67e55044-10b1-426f-9247-bb680e5fe0c8\".parse::<Uuid>().unwrap()"
    );
    assert_eq!(uuids().shown(&id).flat(), id.to_string());
    assert_eq!(uuids().source(&id), id.source_form());
}
