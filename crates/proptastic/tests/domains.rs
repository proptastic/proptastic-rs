//! The domains held to the contract: the golden ids' choices draw the values they say, the wide
//! choices' examples draw their 128-bit values, and a property draws from words and ranges alike.

use std::collections::HashSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;

use proptastic::{
    Choices, Domain, Source, SourceForm, alphabets, at_least, at_most, booleans, bytes, doubles,
    for_all, integers, lists, one_of, sets, strings,
};
use serde_json::Value;

// `cfg(test)` marks a helper as a test's, where clippy lets `unwrap` stand as its assertion.
#[cfg(test)]
fn counterexamples() -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contract/v1.json");
    let contract: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    contract["counterexamples"].clone()
}

/// The golden id's choices for `property`.
#[cfg(test)]
fn golden(property: &str) -> String {
    let golden = counterexamples()["ids"]["golden"]
        .as_array()
        .unwrap()
        .clone();
    let entry = golden.iter().find(|entry| entry["property"] == property);
    entry.unwrap()["choices"].as_str().unwrap().to_string()
}

/// A source replaying `text`.
#[cfg(test)]
fn replay(text: &str) -> Source {
    Source::replay(&Choices::parse(text).unwrap())
}

#[test]
fn a_list_of_integers_draws_the_golden_list() {
    let text = golden("com.example.SortTest#sortKeepsSize()");
    let mut source = replay(&text);
    assert_eq!(source.draw(lists(integers::<i32>())), vec![0, 0]);
    assert_eq!(source.choices().text(), text);
}

#[test]
fn two_integers_draw_the_golden_negatives() {
    let text = golden("com.example.MathTest#subtractionUndoesAddition()");
    let mut source = replay(&text);
    let pair = source.draw((integers::<i32>(), integers::<i32>()));
    assert_eq!(pair, (-1, i32::MIN));
    assert_eq!(source.choices().text(), text);
}

#[test]
fn a_string_draws_the_golden_string_with_characters_to_escape() {
    let text = golden("com.example.NameTest#namesRoundTrip()");
    let mut source = replay(&text);
    assert_eq!(source.draw(strings()), "é\n\"😀");
    assert_eq!(source.choices().text(), text);
}

#[test]
fn a_property_draws_strings_by_their_words() {
    for_all((
        strings().of_length(1..=8).single_line(),
        strings()
            .from([alphabets::UPPERCASE, alphabets::DIGITS])
            .non_blank(),
    ))
    .id("strings_by_words")
    .tries(200)
    .check(|(line, code)| {
        assert!((1..=8).contains(&line.chars().count()));
        assert!(!line.contains(['\n', '\r']));
        assert!(!code.is_empty());
        assert!(
            code.chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        );
    });
}

#[test]
fn every_wide_example_draws_its_128_bit_value() {
    let examples = counterexamples()["choices"]["examples"]
        .as_array()
        .unwrap()
        .clone();
    let wide: Vec<&Value> = examples
        .iter()
        .filter(|e| e.get("wide").is_some())
        .collect();
    assert!(wide.len() >= 6, "{}", wide.len());
    for example in wide {
        let text = example["text"].as_str().unwrap();
        let number = |key: &str| example["wide"][key].as_str().unwrap().to_string();
        let mut source = replay(text);
        let drawn = if number("atLeast").starts_with('-') {
            let at_least: i128 = number("atLeast").parse().unwrap();
            let at_most: i128 = number("atMost").parse().unwrap();
            let domain = integers::<i128>().at_least(at_least).at_most(at_most);
            source.draw(domain).to_string()
        } else {
            let at_least: u128 = number("atLeast").parse().unwrap();
            let at_most: u128 = number("atMost").parse().unwrap();
            let domain = integers::<u128>().at_least(at_least).at_most(at_most);
            source.draw(domain).to_string()
        };
        assert_eq!(drawn, number("value"), "{text}");
        assert_eq!(source.choices().text(), text);
    }
}

#[test]
fn a_property_draws_from_ranges_and_words_alike() {
    let mut seen = HashSet::new();
    for_all((1..=6, lists(booleans()).of_size((at_least(1), at_most(3)))))
        .id("ranges_and_words")
        .tries(200)
        .check(|(die, flags)| {
            assert!((1..=6).contains(&die));
            assert!((1..=3).contains(&flags.len()));
            seen.insert(die);
        });
    assert_eq!(seen.len(), 6);
}

#[test]
fn a_property_s_values_are_owned_and_need_no_clone() {
    #[derive(Debug, SourceForm)]
    struct Opaque(u8);
    for_all(integers::<u8>().map(Opaque))
        .id("no_clone")
        .tries(20)
        .check(|Opaque(n)| assert!(u16::from(n) < 256));
}

#[test]
fn a_filter_that_rejects_nearly_everything_gives_up() {
    let property = for_all(doubles::<f64>().filter(|_| false))
        .id("rejects")
        .tries(3);
    let failure = catch_unwind(AssertUnwindSafe(|| property.check(|_| ()))).unwrap_err();
    let message = failure.downcast_ref::<String>().unwrap();
    assert!(message.contains(" gave up after 31 tries"), "{message}");
}

#[test]
fn a_set_or_a_pick_draws_inside_a_property() {
    for_all((sets(0..10_u8).of_size(3), one_of((0..=1_i64, 100..=101))))
        .id("sets_and_picks")
        .tries(50)
        .check(|(digits, pick)| {
            assert_eq!(digits.len(), 3);
            assert!([0, 1, 100, 101].contains(&pick));
        });
}

#[test]
fn a_property_draws_byte_strings_and_their_text_and_takes_their_pins() {
    for_all((
        bytes().of_size(at_most(8)),
        bytes().in_base64().url_safe().unpadded(),
        bytes().in_hex().non_canonical(),
    ))
    .id("bytes_and_text")
    .tries(100)
    // A failure's pin line, `b"…".to_vec()`, compiles where it's pasted (decision 93).
    .example((b"\xca\xfe".to_vec(), "-_8".to_string(), "cafe0".to_string()))
    .check(|(data, base64, hex)| {
        assert!(data.len() <= 8);
        assert!(!base64.contains(['=', '+', '/']));
        assert_eq!(hex.len() % 2, 1);
    });
}

/// A domain made of others can be cloned, as each of proptastic's own can, so one helper's
/// domain serves several draws: the `semver` corpus's versions, built by `domain(…)` and
/// `.written_as(…)`, are drawn three at a time for an ordering law.
#[test]
fn a_domain_made_of_others_clones_and_draws_as_the_original() {
    #[derive(Debug, Clone, PartialEq)]
    struct Version(u64, u64);

    impl proptastic::SourceForm for Version {}

    fn assert_clone<T: Clone>(_: &T) {}
    let versions =
        proptastic::domain(|source| Version(source.draw(0..10_u64), source.draw(0..10_u64)))
            .written_as(|v| format!("Version({}, {})", v.0, v.1));
    let mapped = proptastic::integers::<u8>().map(|n| vec![n; 2]);
    let kept = proptastic::integers::<u8>()
        .filter(|n| n % 2 == 0)
        .edges([0, 2]);
    let picked = proptastic::integers::<usize>()
        .at_most(3)
        .flat_map(|n| proptastic::lists(0..9_u8).of_size(n));
    let several = (
        versions.clone(),
        mapped.clone(),
        kept.clone(),
        picked.clone(),
    );
    assert_clone(&proptastic::IntoDomain::into_domain(several));
    let text = "1/9 2/9";
    assert_eq!(
        replay(text).draw(versions.clone()),
        replay(text).draw(&versions)
    );
}

/// What a property over `big_integers()` failing where `fails` says shrinks to, and its pin.
#[cfg(test)]
#[cfg(feature = "num-bigint")]
fn big_counterexample(id: &str, fails: fn(&num_bigint::BigInt) -> bool) -> (String, String) {
    let property = for_all(proptastic::big_integers()).id(id).tries(500);
    let failure = catch_unwind(AssertUnwindSafe(|| {
        property.check(|n| assert!(!fails(&n), "fails on {n}"));
    }))
    .unwrap_err();
    // CI forces colour (`CARGO_TERM_COLOR=always`): the lines are read without it.
    let message = plain(failure.downcast_ref::<String>().unwrap());
    let line = |label: &str| {
        let found = message
            .lines()
            .find_map(|line| Some(line.split_once(label)?.1));
        found
            .unwrap_or_else(|| panic!("no {label} in {message}"))
            .to_string()
    };
    (line("counterexample: "), line("pin it: "))
}

/// `text` without its colours' escape sequences, `\x1b[…m`.
#[cfg(test)]
#[cfg(feature = "num-bigint")]
fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut escaped = false;
    for c in text.chars() {
        match (escaped, c) {
            (false, '\x1b') => escaped = true,
            (false, _) => out.push(c),
            (true, 'm') => escaped = false,
            (true, _) => {}
        }
    }
    out
}

/// Shrinking lowers a run of 64-bit choices as one number, so a failure past 2^100 ends exactly
/// there, and one on any negative at -1 (decision 87).
#[cfg(feature = "num-bigint")]
#[test]
fn a_big_integer_shrinks_to_the_edge_of_what_fails() {
    let past = big_counterexample("big_past_2_to_the_100", |n| n.bits() > 100);
    assert_eq!(
        past,
        (
            "1267650600228229401496703205376".to_string(),
            ".example(BigInt::from(1267650600228229401496703205376_i128))".to_string()
        )
    );
    let negative = big_counterexample("big_negative", |n| n.sign() == num_bigint::Sign::Minus);
    assert_eq!(
        negative,
        ("-1".to_string(), ".example(BigInt::from(-1))".to_string())
    );
}
