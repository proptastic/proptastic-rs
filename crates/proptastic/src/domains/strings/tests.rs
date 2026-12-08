use std::panic::{AssertUnwindSafe, catch_unwind};

use serde_json::Value;

use super::*;
use crate::domains::{MORE, alphabets, replayed, sampled};
use crate::{at_least, at_most};

/// The contract's `section`.
fn contract(section: &str) -> Value {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contract/v1.json");
    let contract: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    contract[section].clone()
}

/// What `build` panics with.
fn refusal<T>(build: impl FnOnce() -> T) -> String {
    let panic = catch_unwind(AssertUnwindSafe(build)).err().unwrap();
    match panic.downcast_ref::<&str>() {
        Some(message) => message.to_string(),
        None => panic.downcast_ref::<String>().unwrap().clone(),
    }
}

/// The code points the contract lists under `strings.<key>`, as characters.
fn listed(key: &str) -> Vec<char> {
    contract("strings")[key]
        .as_array()
        .unwrap()
        .iter()
        .map(|point| u32::from_str_radix(point.as_str().unwrap(), 16).unwrap())
        .map(|point| char::from_u32(point).unwrap())
        .collect()
}

#[test]
fn the_golden_choices_draw_the_golden_string() {
    let text = "1/1 233/1112063 1/1 105/1112063 1/1 64/1112063 1/1 126464/1112063 0/1";
    assert_eq!(replayed(strings(), text), ("é\n\"😀".into(), text.into()));
    assert_eq!(replayed(strings(), ""), (String::new(), "0/1".into()));
}

#[test]
fn a_string_s_characters_are_its_elements() {
    let choices =
        proptastic_files::choices::Choices::parse("1/1 0/1112063 1/1 1/1112063 0/1").unwrap();
    let mut source = Source::spanned(choices.choices());
    let text = source.draw_in(Label::Draw, &strings());
    assert_eq!(text, "ab");
    let spans = source.drawn().spans.text();
    assert_eq!(spans, "draw[0,5){string[0,5){element[0,2) element[2,4)}}");
}

#[test]
fn a_length_counts_characters_and_its_least_takes_no_flags() {
    let exact = strings().of_length(2);
    assert_eq!(
        replayed(exact, "126464 1 1"),
        ("😀b".into(), "126464/1112063 1/1112063".into())
    );
    let between = strings().of_length((at_least(1), at_most(2)));
    assert_eq!(
        replayed(between.clone(), "3"),
        ("d".into(), "3/1112063 0/1".into())
    );
    assert_eq!(
        replayed(between, "3 1 4 1"),
        ("de".into(), "3/1112063 1/1 4/1112063".into())
    );
    let ranged = strings().of_length(..=1);
    assert_eq!(
        replayed(ranged, "1 0 1"),
        ("a".into(), "1/1 0/1112063".into())
    );
    let (long, _) = replayed(strings(), &vec!["1 0"; 300].join(" "));
    assert_eq!(long.chars().count(), 100);
}

#[test]
#[expect(
    clippy::reversed_empty_ranges,
    reason = "an empty range is what's refused"
)]
fn a_length_with_nothing_between_its_bounds_is_refused_as_written() {
    assert_eq!(
        refusal(|| strings().of_length((at_least(9), at_most(3)))),
        "proptastic: of_length((at_least(9), at_most(3))) has no lengths, because 9 is above \
         3.\nSwap the bounds, or drop one:\n  of_length((at_least(3), at_most(9)))"
    );
    assert_eq!(
        refusal(|| strings().of_length(..0)),
        "proptastic: of_length(..0) has no lengths, because no length is below 0.\nTake its end \
         in:\n  of_length(..=0)"
    );
    assert!(refusal(|| strings().of_length(3..1)).ends_with("\n  of_length(1..3)"));
}

#[test]
fn non_empty_is_one_character_or_more() {
    let one = strings().non_empty();
    assert_eq!(replayed(one, ""), ("a".into(), "0/1112063 0/1".into()));
    let still = strings().of_length(0).non_empty();
    assert_eq!(replayed(still, "5"), ("f".into(), "5/1112063".into()));
}

#[test]
fn a_string_is_its_least_and_about_7_more_unless_its_average_is_said() {
    assert_eq!(strings().more(), MORE);
    assert_eq!(strings().average_length(3.0).more(), 0.75);
    let longer = strings().of_length(at_least(2)).average_length(5.0);
    assert_eq!(longer.more(), 0.75);
    let shorter = strings().of_length(at_least(4)).average_length(2.0);
    assert_eq!(shorter.more(), 0.0);
    assert_eq!(strings().non_blank().average_length(1.0).more(), 0.0);
    let averaged = strings().average_length(20.0).of_length(..=1000);
    let lengths = sampled(averaged, 7, 2000);
    let characters: usize = lengths.iter().map(|text| text.chars().count()).sum();
    let average = characters as f64 / 2000.0;
    assert!((18.0..22.0).contains(&average), "{average}");
}

#[test]
fn an_average_length_must_be_a_length() {
    for n in [-1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(
            refusal(|| strings().average_length(n)),
            format!("proptastic: average_length() needs a length of 0 or more, not {n}.")
        );
    }
    assert_eq!(strings().average_length(0.0).more(), 0.0);
}

#[test]
fn an_alphabet_s_characters_are_drawn_evenly_the_first_the_simplest() {
    let dna = strings().from("ACGT").of_length(4);
    assert_eq!(
        replayed(dna, "0 3 2 9"),
        ("ATGT".into(), "0/3 3/3 2/3 3/3".into())
    );
    let several = strings().from([alphabets::DIGITS, "x"]).of_length(1);
    assert_eq!(replayed(several, "10"), ("x".into(), "10/10".into()));
    let owned = strings().from(String::from("ab")).of_length(1);
    assert_eq!(replayed(owned, "1"), ("b".into(), "1/1".into()));
    let slice: &[&str] = &["a", "bc"];
    let sliced = strings().from(slice).of_length(1);
    assert_eq!(replayed(sliced, "2"), ("c".into(), "2/2".into()));
    assert_eq!(
        refusal(|| strings().from("")),
        "proptastic: from() needs at least one character."
    );
    assert_eq!(
        refusal(|| strings().from([] as [&str; 0])),
        "proptastic: from() needs at least one character."
    );
}

#[test]
fn the_named_alphabets_are_the_contract_s() {
    let named = contract("strings")["alphabets"].clone();
    let ours = [
        ("DIGITS", alphabets::DIGITS),
        ("HEX_DIGITS", alphabets::HEX_DIGITS),
        ("LOWERCASE", alphabets::LOWERCASE),
        ("UPPERCASE", alphabets::UPPERCASE),
        ("LETTERS", alphabets::LETTERS),
        ("ALPHANUMERIC", alphabets::ALPHANUMERIC),
        ("PRINTABLE_ASCII", alphabets::PRINTABLE_ASCII),
        ("WHITESPACE", alphabets::WHITESPACE),
    ];
    assert_eq!(named.as_object().unwrap().len(), ours.len());
    for (name, alphabet) in ours {
        assert_eq!(named[name], alphabet, "{name}");
    }
}

#[test]
fn whitespace_and_line_breaks_are_the_contract_s() {
    assert_eq!(listed("whitespace"), WHITESPACE);
    assert_eq!(listed("lineBreaks"), LINE_BREAKS);
    // So a string with a character outside them isn't blank to `trim()` either.
    let trimmed = (0..=u32::from(char::MAX)).filter_map(char::from_u32);
    for c in trimmed.filter(|c| c.is_whitespace()) {
        assert!(WHITESPACE.contains(&c), "{c:?}");
    }
}

#[test]
fn a_blank_string_has_one_place_drawn_again_from_the_rest() {
    let spaced = strings().from(" a\t").non_blank();
    assert_eq!(
        replayed(spaced.clone(), "0 1 1 0"),
        (" a".into(), "0/2 1/1 1/2 0/1".into())
    );
    // " \t", all whitespace: its second place drawn again from "a".
    assert_eq!(
        replayed(spaced, "0 1 2 0 1"),
        (" a".into(), "0/2 1/1 2/2 0/1 1/1 0/0".into())
    );
    let unicode = strings().non_blank().of_length(1);
    assert_eq!(
        replayed(unicode, "105 0 0"),
        ("a".into(), "105/1112063 0/0 0/1112034".into())
    );
    for text in sampled(strings().non_blank(), 9, 500) {
        assert!(!text.trim().is_empty(), "{text:?}");
    }
}

#[test]
fn a_string_that_can_t_help_being_blank_is_refused() {
    assert_eq!(
        refusal(|| strings().of_length(0).non_blank()),
        "proptastic: non_blank() needs room for a character: a longest length of 1 or more."
    );
    assert_eq!(
        refusal(|| strings().from(alphabets::WHITESPACE).non_blank()),
        "proptastic: non_blank() needs a character that isn't whitespace in the alphabet."
    );
    assert_eq!(strings().of_length(1).non_blank().least, 1);
    assert_eq!(strings().of_length(at_most(4)).non_blank().least, 1);
    assert_eq!(strings().of_length(3).non_blank().least, 3);
    assert_eq!(strings().of_length(at_most(4)).least, 0);
}

#[test]
fn a_single_line_leaves_line_breaks_out_by_their_place() {
    let one = strings().single_line().of_length(1);
    assert_eq!(replayed(one, "105"), ("\u{e}".into(), "105/1112056".into()));
    let alphabet = strings().from("\na\r").single_line().of_length(2);
    assert_eq!(replayed(alphabet, "0 9"), ("aa".into(), "0/0 0/0".into()));
    for text in sampled(strings().single_line(), 4, 300) {
        assert!(!text.contains(LINE_BREAKS), "{text:?}");
    }
    assert_eq!(
        refusal(|| strings().from("\n\r").single_line()),
        "proptastic: single_line() leaves no characters: the alphabet is only line breaks."
    );
}

#[test]
fn a_blank_single_line_mends_from_neither() {
    let domain = strings()
        .from("\n a")
        .single_line()
        .non_blank()
        .of_length(1);
    assert_eq!(
        replayed(domain, "0 0 0"),
        ("a".into(), "0/1 0/0 0/0".into())
    );
}

#[test]
fn at_random_strings_are_mostly_short_and_lean_to_awkward_characters() {
    let drawn = sampled(strings(), 1, 1000);
    let empty = drawn.iter().filter(|text| text.is_empty()).count();
    assert!((80..180).contains(&empty), "{empty}");
    let characters: usize = drawn.iter().map(|text| text.chars().count()).sum();
    assert!((6000..8000).contains(&characters), "{characters}");
    let past_ascii = drawn.iter().filter(|text| !text.is_ascii()).count();
    assert!(past_ascii > 500, "{past_ascii}");
}

/// The case pairs are the contract's `strings.casePairs`: its Unicode version, its count, and the
/// SHA-256 of its lines, each letter and its other case in upper case hex of at least 4 digits.
#[test]
fn the_case_pairs_are_the_contracts() {
    use sha2::{Digest, Sha256};

    let pairs = contract("strings")["casePairs"].clone();
    let lines: String = case_pairs::CASE_PAIRS
        .iter()
        .map(|&(letter, other)| format!("{:04X} {:04X}\n", u32::from(letter), u32::from(other)))
        .collect();
    let digest: String = Sha256::digest(lines.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert_eq!(pairs["unicode"], case_pairs::VERSION);
    assert_eq!(pairs["count"], case_pairs::CASE_PAIRS.len());
    assert_eq!(pairs["sha256"], digest);
}

/// A near draw swaps the case of the letter at the hint, counting only letters whose other case
/// the domain draws; a hint of 0 swaps the first. ß, ǅ, Ⅰ, ẞ and ς never swap, as none is one of
/// a pair whose cases map to each other, nor `a` where only lower case is drawn.
#[test]
fn a_near_draw_swaps_one_letters_case() {
    let swapped = |domain: &Strings, text: &str, hint: u64| -> Option<String> {
        let text: Vec<char> = text.chars().collect();
        let swapped = domain.case_swapped(&text, hint)?;
        Some(swapped.into_iter().collect())
    };
    let letters = strings().from(alphabets::LETTERS);
    assert_eq!(swapped(&letters, "a1B", 0).as_deref(), Some("A1B"));
    assert_eq!(swapped(&letters, "a1B", 1).as_deref(), Some("a1b"));
    assert_eq!(swapped(&letters, "a1B", 2).as_deref(), Some("A1B"));
    assert_eq!(swapped(&letters, "123", 0), None);
    let lower = strings().from(alphabets::LOWERCASE);
    assert_eq!(swapped(&lower, "ab", 0), None);
    let mixed = strings().from("aAb");
    assert_eq!(swapped(&mixed, "ba", 0).as_deref(), Some("bA"));
    let all = strings();
    assert_eq!(swapped(&all, "ßǅⅠẞx", 0).as_deref(), Some("ßǅⅠẞX"));
    assert_eq!(swapped(&all, "ßǅⅠẞς", 0), None);
    assert_eq!(swapped(&all, "Σσς", 1).as_deref(), Some("ΣΣς"));
}

/// A string domain's draw takes the hint only where it swaps a letter, so a later leaf can.
#[test]
fn a_string_takes_a_hint_only_where_it_swaps() {
    let letters = strings().from(alphabets::LETTERS);
    let mut source = Source::random(7);
    let drawn = letters.draw(&mut source);
    let mut near = Source::replaying(&source.drawn_since(0), vec![0]);
    let swapped = letters.draw(&mut near);
    assert_eq!(
        near.took_every_hint(),
        drawn.chars().any(char::is_alphabetic)
    );
    assert_eq!(swapped.to_lowercase(), drawn.to_lowercase());
    let digits = strings().from(alphabets::DIGITS);
    let mut near = Source::replaying(&[], vec![0]);
    digits.draw(&mut near);
    assert!(!near.took_every_hint());
}

/// Decision 152: a first character drawn as an edge is a formula trigger one time in 8, each as
/// likely; later characters lean to none of them more than to any edge.
#[test]
fn a_first_character_leans_to_the_formula_triggers() {
    let firsts = sampled(strings().of_length(1..=3), 9, 16_000);
    let starting = |c: char| firsts.iter().filter(|text| text.starts_with(c)).count();
    // One in four is an edge, one in 8 of those `＝`'s and the triggers', one in 99 of the rest:
    // about 0.68%, which no plain draw reaches.
    assert!((70..150).contains(&starting('＝')), "{}", starting('＝'));
    let later = |c: char| {
        firsts
            .iter()
            .filter(|text| text.chars().skip(1).any(|d| d == c))
            .count()
    };
    assert!(
        later('＝') < starting('＝'),
        "{} {}",
        later('＝'),
        starting('＝')
    );
    let alphabet = sampled(strings().from("ab=").of_length(1), 9, 2_000);
    let equals = alphabet.iter().filter(|text| text.as_str() == "=").count();
    assert!((550..800).contains(&equals), "{equals}");
}

/// Decision 155: a cluster is written whole where the string has room for it, as the plain
/// choices of its characters with the length's flags between them, so its choices draw it again;
/// with no room, an edge character is drawn in its place.
#[test]
fn a_cluster_is_written_whole_where_there_s_room() {
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";
    let mut source = Source::random(0x5eed);
    let found = std::iter::repeat_with(|| {
        let mark = source.mark();
        let text = source.draw(strings());
        let choices: Vec<u64> = source.choices().choices()[mark..]
            .iter()
            .map(|choice| choice.value)
            .collect();
        (text, choices)
    })
    .take(20_000)
    .find(|(text, _)| text.contains(family))
    .unwrap();
    let replay = proptastic_files::choices::Choices::from(
        found
            .1
            .iter()
            .map(|&value| proptastic_files::choices::Choice {
                value,
                bound: u64::MAX,
            })
            .collect::<Vec<_>>(),
    );
    assert_eq!(Source::replay(&replay).draw(strings()), found.0);
    let flagged = sampled(strings().of_length(at_least(1)), 0x5eed, 20_000);
    let keycaps = flagged
        .iter()
        .filter(|text| text.contains("1\u{fe0f}\u{20e3}"))
        .count();
    // One in four is an edge, one in 99 of those a keycap: about 1 in 400 characters.
    assert!(keycaps > 50, "{keycaps}");
    let short = sampled(strings().of_length(..=2), 0x5eed, 20_000);
    assert!(short.iter().all(|text| !text.contains(family)));
    assert!(short.iter().any(|text| text.contains("\u{1f1fa}\u{1f1f8}")));
    // What a cluster writes ahead is all taken by the string it's in, its characters whole.
    let mut source = Source::random(7);
    for length in [1, 2, 3, 5] {
        for _ in 0..5_000 {
            let text = source.draw(strings().of_length(1..=length));
            if let Some(at) = text.find('\u{20e3}') {
                assert!(text[..at].ends_with("1\u{fe0f}"), "{text:?}");
            }
            assert!(!source.flag(0.0), "{text:?}");
        }
    }
    // A cluster first in a string that may end after it has the length's flags between its
    // characters, and is whole.
    let open = sampled(strings().of_length(1..=5), 0x5eed, 20_000);
    assert!(
        open.iter()
            .any(|text| text.starts_with("1\u{fe0f}\u{20e3}"))
    );
    let exact = sampled(strings().of_length(3), 0x5eed, 20_000);
    assert!(exact.iter().any(|text| text.contains("1\u{fe0f}\u{20e3}")));
    assert!(exact.iter().all(|text| text.chars().count() == 3));
}

/// A letter's other case counts only where the domain draws it: every character but those left
/// out, or the alphabet's.
#[test]
fn the_letters_hold_what_the_domain_draws() {
    let all = Letters::All(CodePoints::all().without(&['A']));
    assert!(!all.holds('A'));
    assert!(all.holds('a'));
    let alphabet = Letters::Alphabet(vec!['a']);
    assert!(alphabet.holds('a'));
    assert!(!alphabet.holds('A'));
}
