use std::collections::{BTreeSet, HashMap};
use std::path::Path;

use super::checks::{IBAN_COUNTRIES, ISIN_COUNTRIES};
use super::*;
use crate::attempt::{Outcome, caught};
use crate::domains::{replayed, sampled};
use crate::for_all;
use crate::settings::Settings;

const ALL: [Identifier; 4] = [
    Identifier::Luhn,
    Identifier::Iban,
    Identifier::Isin,
    Identifier::Isbn,
];

/// 1000 identifiers `domain` draws at random.
fn drawn(domain: Identifiers) -> Vec<String> {
    sampled(domain, 0x5eed, 1_000)
}

/// What a property over `domain` that fails on every value shrinks to from `seed`: its failure's
/// message. Shrinking lowers and deletes choices and never raises one, so where it ends depends on
/// where it starts: Java's test starts from `0x5eed`, and so does each claim made here.
fn smallest(domain: Identifiers, id: &str, seed: u64) -> String {
    let dir = std::env::temp_dir().join(format!(
        "proptastic-identifiers-{}-{id}-{seed:x}",
        std::process::id()
    ));
    let variables = HashMap::from([
        ("PROPTASTIC_DIR", dir.display().to_string()),
        ("PROPTASTIC_CORPUS", "off".to_string()),
        ("PROPTASTIC_REPLAY", "false".to_string()),
    ]);
    let settings = Settings::read(&|name| variables.get(name).cloned());
    let property = for_all(domain).id(id).seed(seed);
    let ended = property.run(settings, |value: String| {
        assert!(value.is_empty(), "fails for {value}")
    });
    let _ = std::fs::remove_dir_all(dir);
    ended.unwrap_err()
}

/// The Luhn check, written apart from the module's: the sum's last digit is 0.
fn luhn_passes(digits: &str) -> bool {
    let mut sum = 0;
    for (place, each) in digits.chars().rev().enumerate() {
        let digit = each.to_digit(10).unwrap();
        sum += match (place % 2, digit * 2) {
            (1, twice) if twice > 9 => twice - 9,
            (1, twice) => twice,
            _ => digit,
        };
    }
    sum % 10 == 0
}

/// `text` with each letter as its number, base 36's digits.
fn in_digits(text: &str) -> String {
    let numbers = text.chars().map(|each| each.to_digit(36).unwrap());
    numbers.map(|number| number.to_string()).collect()
}

/// ISO 13616's check, written apart: the rearranged IBAN, letters as numbers, mod 97 is 1.
fn iban_passes(iban: &str) -> bool {
    let moved = in_digits(&format!("{}{}", &iban[4..], &iban[..4]));
    let digits = moved
        .chars()
        .map(|each| u64::from(each.to_digit(10).unwrap()));
    digits.fold(0, |remainder, digit| (remainder * 10 + digit) % 97) == 1
}

fn isin_passes(isin: &str) -> bool {
    luhn_passes(&in_digits(isin))
}

fn isbn_passes(isbn: &str) -> bool {
    let digits = isbn.chars().map(|each| each.to_digit(10).unwrap());
    let weights = [1, 3].into_iter().cycle();
    digits
        .zip(weights)
        .map(|(digit, weight)| digit * weight)
        .sum::<u32>()
        % 10
        == 0
}

/// Whether one character of `typed`, put right, makes it pass `identifier`'s check.
fn one_off(identifier: Identifier, typed: &str) -> bool {
    let alphabet = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ";
    (0..typed.len()).any(|at| {
        alphabet.chars().any(|each| {
            let fixed = format!("{}{each}{}", &typed[..at], &typed[at + 1..]);
            fixed != typed && identifier.valid(&fixed)
        })
    })
}

/// Choices as their text, each value given as many times as it says.
fn runs(values: &[(u64, usize)]) -> String {
    let each = values
        .iter()
        .flat_map(|&(value, count)| std::iter::repeat_n(value.to_string(), count));
    each.collect::<Vec<_>>().join(" ")
}

fn contract() -> serde_json::Value {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contract/v1.json");
    serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap()
}

/// The countries are the contract's, and each golden identifier is its body with the check that
/// body makes (decision 98).
#[test]
fn each_golden_identifier_is_its_body_and_its_check() {
    let identifiers = &contract()["identifiers"];
    let countries = |list: &str| -> Vec<String> {
        let listed = identifiers[list].as_array().unwrap();
        listed
            .iter()
            .map(|each| each.as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(countries("ibanCountries"), IBAN_COUNTRIES);
    assert_eq!(countries("isinCountries"), ISIN_COUNTRIES);
    let golden = identifiers["golden"].as_array().unwrap();
    for kind in ["luhn", "iban", "isin", "isbn"] {
        assert!(golden.iter().any(|each| each["kind"] == kind), "{kind}");
    }
    for each in golden {
        let identifier = match each["kind"].as_str().unwrap() {
            "luhn" => Identifier::Luhn,
            "iban" => Identifier::Iban,
            "isin" => Identifier::Isin,
            _ => Identifier::Isbn,
        };
        let value = each["value"].as_str().unwrap();
        let body = each["body"].as_str().unwrap();
        assert_eq!(identifier.with_check(body), value, "{each}");
        assert!(identifier.valid(value), "{each}");
    }
}

#[test]
fn luhn_numbers_pass_their_check_and_are_a_payment_card_s_length() {
    let drawn = drawn(luhn_numbers());
    assert!(drawn.iter().all(|number| luhn_passes(number)));
    let lengths: BTreeSet<usize> = drawn.iter().map(String::len).collect();
    assert_eq!(lengths, (12..=19).collect());
    assert!(
        smallest(luhn_numbers(), "luhn", 0x5eed).contains("counterexample: \"000000000000\"\n")
    );
}

#[test]
fn ibans_pass_their_check_each_country_at_its_own_length() {
    let drawn = drawn(ibans());
    assert!(drawn.iter().all(|iban| iban_passes(iban)));
    let lengths: BTreeSet<(&str, usize)> =
        drawn.iter().map(|iban| (&iban[..2], iban.len())).collect();
    let expected = [
        ("AT", 20),
        ("CH", 21),
        ("DE", 22),
        ("DK", 18),
        ("GB", 22),
        ("IE", 22),
        ("LU", 20),
        ("NL", 18),
    ];
    assert_eq!(lengths, expected.into_iter().collect());
    // the country with the fewest characters to draw, Dutch, and its bank code of As
    let dutch = smallest(ibans(), "iban", 0x5eed);
    assert!(dutch.contains("counterexample: \"NL54AAAA0000000000\"\n"));
    // From seed 26, as from about one seed in fourteen, it lowers to German first, country 0 and
    // every digit 0, as low as its choices go: the Dutch one has fewer, but only a raised country
    // reaches it, and a choice is raised only as one before it drops.
    let german = smallest(ibans(), "iban", 26);
    assert!(
        german.contains("counterexample: \"DE36000000000000000000\"\n"),
        "{german}"
    );
}

#[test]
fn a_bban_draws_each_part_in_its_own_alphabet() {
    // GB 4a6n8n: four letters, then fourteen digits, each the last of its alphabet.
    let gb = runs(&[(1, 1), (25, 4), (9, 14)]);
    let (iban, choices) = replayed(ibans(), &gb);
    assert_eq!(iban, "GB10ZZZZ99999999999999");
    assert!(choices.starts_with("1/7 25/25 "), "{choices}");
    // CH 5n12c: five digits, then twelve letters or digits.
    let ch = runs(&[(5, 1), (1, 5), (35, 12)]);
    assert_eq!(replayed(ibans(), &ch).0, "CH4511111ZZZZZZZZZZZZ");
    assert!(iban_passes("CH4511111ZZZZZZZZZZZZ"));
}

#[test]
fn isins_and_isbns_pass_their_checks() {
    let drawn_isins = drawn(isins());
    assert!(
        drawn_isins
            .iter()
            .all(|isin| isin_passes(isin) && isin.len() == 12)
    );
    let countries: BTreeSet<&str> = drawn_isins.iter().map(|isin| &isin[..2]).collect();
    assert_eq!(countries, ISIN_COUNTRIES.into_iter().collect());
    assert_eq!(replayed(isins(), "6 35").0, "XSZ000000008");
    let drawn_isbns = drawn(isbns());
    assert!(
        drawn_isbns
            .iter()
            .all(|isbn| isbn_passes(isbn) && isbn.len() == 13)
    );
    let prefixes: BTreeSet<&str> = drawn_isbns.iter().map(|isbn| &isbn[..3]).collect();
    assert_eq!(prefixes, BTreeSet::from(["978", "979"]));
    assert!(smallest(isbns(), "isbn", 0x5eed).contains("counterexample: \"9780000000002\"\n"));
}

#[test]
fn an_identifier_draws_its_body_as_java_s_edition_does() {
    let (number, choices) = replayed(luhn_numbers(), "");
    assert_eq!(number, "000000000000");
    assert_eq!(choices, format!("0/7{}", " 0/9".repeat(11)));
    assert_eq!(replayed(luhn_numbers(), "7").0.len(), 19);
    assert_eq!(
        replayed(luhn_numbers(), "0 7 9 9 2 7 3 9 8 7 1 0").0,
        "799273987104"
    );
    assert_eq!(replayed(isbns(), "1").0, "9790000000001");
}

#[test]
fn a_mistyped_identifier_is_one_character_off_and_fails_its_check() {
    for identifier in ALL {
        for typed in drawn(Identifiers::of(identifier).mistyped()) {
            assert!(!identifier.valid(&typed), "{typed}");
            assert!(one_off(identifier, &typed), "{typed} is one character off");
        }
    }
    assert!(
        !drawn(luhn_numbers().mistyped())
            .iter()
            .any(|number| luhn_passes(number))
    );
    assert!(
        !drawn(ibans().mistyped())
            .iter()
            .any(|iban| iban_passes(iban))
    );
    assert!(
        !drawn(isins().mistyped())
            .iter()
            .any(|isin| isin_passes(isin))
    );
    assert!(
        !drawn(isbns().mistyped())
            .iter()
            .any(|isbn| isbn_passes(isbn))
    );
}

#[test]
fn a_mistyped_character_is_another_of_its_kind_as_far_along_as_drawn() {
    // The first digit, one along.
    let (typed, choices) = replayed(luhn_numbers().mistyped(), "");
    assert_eq!(typed, "100000000000");
    assert!(choices.ends_with(" 0/11 0/8"), "{choices}");
    // The last digit, the check, nine along: from 0 round to 9.
    let last = runs(&[(0, 12), (11, 1), (8, 1)]);
    assert_eq!(replayed(luhn_numbers().mistyped(), &last).0, "000000000009");
    // A letter of a Dutch bank code, from A three along to D.
    let dutch = runs(&[(2, 1), (0, 14), (4, 1), (2, 1)]);
    let (iban, choices) = replayed(ibans().mistyped(), &dutch);
    assert_eq!(iban, "NL54DAAA0000000000");
    assert!(choices.ends_with(" 4/17 2/24"), "{choices}");
}

#[test]
fn a_change_its_check_misses_is_passed_over_for_the_next() {
    let choices = proptastic_files::choices::Choices::parse("1 0").unwrap();
    let mut source = Source::replay(&choices);
    let missed = |typed: &str| typed == "A1" || typed == "A2";
    assert_eq!(mistype(&mut source, "A0", missed), "A3");
    // One that no change at its place makes fail is discarded, as a filter discards one.
    let mut source = Source::replay(&choices);
    let refused = caught(|| mistype(&mut source, "A0", |_| true));
    assert_eq!(refused, Err(Outcome::Discarded("`.mistyped()`")));
    // Each other digit is tried, but never the one drawn, even where the check would refuse it.
    let mut source = Source::replay(&choices);
    let all_but_itself = |typed: &str| typed != "A0";
    let refused = caught(|| mistype(&mut source, "A0", all_but_itself));
    assert_eq!(refused, Err(Outcome::Discarded("`.mistyped()`")));
}
