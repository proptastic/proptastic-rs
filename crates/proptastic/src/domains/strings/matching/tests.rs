use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};

use super::class::Class;
use super::*;
use crate::domains::{replayed, sampled};
use crate::settings::Settings;
use crate::{at_most, for_all, strings};

/// What `build` panics with.
fn refusal<T>(build: impl FnOnce() -> T) -> String {
    let panic = catch_unwind(AssertUnwindSafe(build)).err().unwrap();
    match panic.downcast_ref::<&str>() {
        Some(message) => message.to_string(),
        None => panic.downcast_ref::<String>().unwrap().clone(),
    }
}

/// 500 strings `pattern` draws from `seed`.
fn drawn(pattern: &str, seed: u64) -> Vec<String> {
    sampled(strings().matching(pattern), seed, 500)
}

/// How a property over `pattern` that fails on every string ends: its failure's message, the
/// counterexample shrunk, its files in a directory of its own.
fn shrunk(pattern: &str, id: &str) -> String {
    let dir =
        std::env::temp_dir().join(format!("proptastic-matching-{}-{}", std::process::id(), id));
    let variables = HashMap::from([
        ("PROPTASTIC_DIR", dir.display().to_string()),
        ("PROPTASTIC_CORPUS", "off".to_string()),
        ("PROPTASTIC_REPLAY", "false".to_string()),
    ]);
    let settings = Settings::read(&|name| variables.get(name).cloned());
    let ended = for_all(strings().matching(pattern))
        .id(id)
        .run(settings, |code: String| {
            assert!(code.is_empty(), "fails for {code}")
        });
    let _ = std::fs::remove_dir_all(dir);
    ended.unwrap_err()
}

#[test]
fn every_draw_matches_in_full() {
    let patterns = [
        r"[A-Z]{3}-\d{4}",
        r"^(cat|dog|bird)s?$",
        r"a+b*c?",
        r".*",
        r#"[^"\\]*"#,
        r"\w+@\w+\.(com|org)",
        r"(?:ab|cd){2,4}",
        r"(?<year>\d{4})-(?P<month>0[1-9]|1[0-2])",
        r"[\s\S]{0,3}",
        r"\x41é\x{1F600}\t",
        r"[a-c-]+",
        r"a{2}b{1,}c{0,2}?",
        r"[\D&]{1,2}",
        r"\.\[\]\(\)",
        r"[^a-z]",
        r"x|",
        r"[]a]",
        r"[a][\x{1F600}]",
        r"(|a)b",
        r"\W\S[[:alpha:]][a[bc]]",
        r"\Aab\z",
        r"[\x{D000}-\x{E000}]",
    ];
    for pattern in patterns {
        let whole = Regex::new(&format!("^(?:{pattern})$")).unwrap();
        for text in drawn(pattern, 7) {
            assert!(whole.is_match(&text), "{pattern} drew {text:?}");
        }
    }
}

#[test]
fn a_counterexample_shrinks_to_the_first_alternative_the_fewest_repeats_and_plain_characters() {
    assert!(shrunk(r"[A-Z]{3}-\d{4}", "code").contains("counterexample: \"AAA-0000\"\n"));
    assert!(shrunk(r"(cat|dog)s?", "animal").contains("counterexample: \"cat\"\n"));
    assert!(shrunk(r"[a-z]+\d*", "word").contains("counterexample: \"a\"\n"));
    assert!(shrunk(r"[^a]", "not_a").contains("counterexample: \"b\"\n"));
}

#[test]
fn a_match_s_choices_are_its_alternatives_repeats_and_characters() {
    // Each character of a small class is one even choice among them, a literal's among one.
    let (code, choices) = replayed(strings().matching(r"[A-Z]{2}-\d"), "25 1 0 3");
    assert_eq!(code, "ZB-3");
    // `\d` is Unicode's 760 decimal digits.
    assert_eq!(choices, "25/25 1/25 0/0 3/759");
    // An alternative is one choice; a repeat with no most draws a flag before each past its least.
    let animals = strings().matching(r"(cat|dog)s*");
    assert_eq!(
        replayed(&animals, "1 0 0 0 1 0 1 0 0"),
        ("dogss".into(), "1/1 0/0 0/0 0/0 1/1 0/0 1/1 0/0 0/1".into())
    );
    assert_eq!(
        replayed(&animals, ""),
        ("cat".into(), "0/1 0/0 0/0 0/0 0/1".into())
    );
}

#[test]
fn a_repeat_draws_its_least_and_with_no_most_at_most_100_more() {
    let (text, _) = replayed(strings().matching("a{3,5}"), &["1"; 9].join(" "));
    assert_eq!(text, "aaaaa");
    let (text, choices) = replayed(strings().matching("a{2,}"), "");
    assert_eq!((text.as_str(), choices.as_str()), ("aa", "0/0 0/0 0/1"));
    let (text, _) = replayed(strings().matching("a{2,}"), &vec!["1 0"; 300].join(" "));
    assert_eq!(text.len(), 102);
    let (text, _) = replayed(strings().matching("a+"), &vec!["0 1"; 300].join(" "));
    assert_eq!(text.len(), 101);
}

#[test]
fn a_large_class_leans_as_strings_do_and_a_middling_one_draws_by_code_point() {
    // `.` and `[^a]` hold most of Unicode: the character strings' order draws, or the next held.
    let place_of_newline = 95 + 10;
    let dot = strings().matching(".");
    assert_eq!(replayed(&dot, "0").0, "a");
    assert_eq!(replayed(&dot, &place_of_newline.to_string()).0, "\u{b}");
    assert_eq!(replayed(strings().matching("[^a]"), "0").0, "b");
    assert_eq!(
        replayed(strings().matching(r"[^\x{10FFFF}]"), "1112063").0,
        "a"
    );
    // At random they lean to the edges, as strings do: one character in four.
    let edges = drawn(".", 3)
        .iter()
        .filter(|text| text.chars().any(|c| !c.is_ascii_alphanumeric()))
        .count();
    assert!(edges > 125, "{edges}");
    // `\w` holds too few for that and too many to list: it draws by code point, `0` first.
    let word = strings().matching(r"\w");
    assert_eq!(replayed(&word, "0").0, "0");
    assert_eq!(replayed(&word, "10").0, "A");
}

#[test]
fn a_class_of_up_to_4096_is_listed_simplest_first_and_one_of_most_of_unicode_leans() {
    // In strings' order, `a` comes before `0`, though not by code point.
    assert_eq!(replayed(strings().matching("[0a]"), "0").0, "a");
    let listed = strings().matching(r"[\x{0}-\x{FFF}]");
    assert_eq!(replayed(listed, "0"), ("a".into(), "0/4095".into()));
    let by_code_point = strings().matching(r"[\x{0}-\x{1000}]");
    assert_eq!(replayed(by_code_point, "0"), ("\0".into(), "0/4096".into()));
    // Half of the code points below U+10FFFF, the surrogates aside, is most of Unicode.
    let leaning = strings().matching(r"[\x{0}-\x{887FE}]");
    assert_eq!(replayed(leaning, "0").0, "a");
    let by_code_point = strings().matching(r"[\x{0}-\x{887FD}]");
    assert_eq!(replayed(by_code_point, "0").0, "\0");
    // A character at the end of one of its ranges is held.
    assert_eq!(replayed(strings().matching("[^b]"), "0").0, "a");
}

#[test]
fn a_class_s_size_leaves_out_the_surrogates() {
    let every = Class::of([('\0', char::MAX)]);
    assert_eq!(
        every,
        Class::of([('\0', '\u{d7ff}'), ('\u{e000}', char::MAX)])
    );
    assert!(!every.is_empty());
    assert!(Class::of([]).is_empty());
    let (text, choices) = replayed(strings().matching(r"[\x{D7FF}-\x{E000}]"), "1");
    assert_eq!((text.as_str(), choices.as_str()), ("\u{e000}", "1/1"));
}

#[test]
fn each_alternative_is_as_likely_as_another() {
    let animals = drawn("cat|dog|bird|fish", 0x5eed);
    for animal in ["cat", "dog", "bird", "fish"] {
        let count = animals.iter().filter(|drawn| *drawn == animal).count();
        assert!((90..160).contains(&count), "{animal}: {count}");
    }
}

#[test]
fn a_repeat_with_no_most_is_about_seven_more() {
    let lengths: usize = drawn("a*", 0x5eed).iter().map(String::len).sum();
    let average = lengths as f64 / 500.0;
    assert!((5.5..8.5).contains(&average), "{average}");
}

#[test]
fn what_doesn_t_draw_a_character_is_refused_by_name() {
    let refused = [
        ("(?=a)a", "a lookaround, (?=, at 0"),
        ("a(?<!a)b", "a lookaround, (?<!, at 1"),
        (r"(a)\1", r"a back reference, \1, at 3"),
        (r"\bword", r"a boundary, \b, at 0"),
        (r"a\B", r"a boundary, \B, at 1"),
        ("(?i)abc", "a flag, (?i), at 0"),
        ("(?i:a)", "a flag, i, at 2"),
        (r"\p{L}", r"a Unicode property, \p{L}, at 0"),
        (r"[a\pL]", r"a Unicode property, \pL, at 2"),
        (r"[[a-z]\p{Greek}]", r"a Unicode property, \p{Greek}, at 6"),
        (r"[a[b\p{Greek}]]", r"a Unicode property, \p{Greek}, at 4"),
        (r"a|\b", r"a boundary, \b, at 2"),
        (r"(\b)*", r"a boundary, \b, at 1"),
        ("[a-z&&[^b]]", "a class intersection, a-z&&[^b], at 1"),
        ("[a-z--b]", "a class difference, a-z--b, at 1"),
        ("[a-z~~b]", "a class symmetric difference, a-z~~b, at 1"),
        ("a^b", "an anchor inside the expression, ^, at 1"),
        ("(a$)", "an anchor inside the expression, $, at 2"),
        ("é$b", "an anchor inside the expression, $, at 1"),
        ("a{2}{3}", "a quantifier on a quantifier, {3}, at 4"),
        ("a+*", "a quantifier on a quantifier, *, at 2"),
        (
            r"[^\s\S]",
            r"a class that holds no character, [^\s\S], at 0",
        ),
    ];
    for (pattern, what) in refused {
        let message = refusal(|| strings().matching(pattern));
        let expected = format!("proptastic: matching() can't draw {what} in {pattern}");
        assert_eq!(message, expected);
    }
}

#[test]
fn an_expression_the_crate_can_t_compile_is_refused_with_its_reason() {
    let message = refusal(|| strings().matching("[a-"));
    assert_eq!(
        message,
        "proptastic: matching() needs a regular expression: regex parse error:\n    [a-\n    \
         ^\nerror: unclosed character class"
    );
    let too_large = refusal(|| strings().matching(r"\w{100}{100}"));
    assert!(too_large.starts_with("proptastic: matching() can't draw a quantifier"));
    let too_large = refusal(|| strings().matching(r"(?:\w{500}){500}"));
    assert!(
        too_large.starts_with("proptastic: matching() needs a regular expression: "),
        "{too_large}"
    );
}

#[test]
fn a_string_s_bounds_or_alphabet_can_t_be_mixed_with_a_regex() {
    let refused = "proptastic: matching() sets a string's length and characters itself: call it \
                   on strings() alone.";
    assert_eq!(
        refusal(|| strings().of_length(at_most(3)).matching("a+")),
        refused
    );
    assert_eq!(refusal(|| strings().from("ab").matching("a+")), refused);
}

#[test]
fn a_draw_the_regex_doesn_t_match_is_a_bug_that_stops_the_run() {
    let matching = strings().matching("a");
    assert_eq!(matching.checked("a".into()), "a");
    assert_eq!(
        refusal(|| matching.checked("b\n".into())),
        "proptastic: matching() drew \"b\\n\", which a doesn't match: a bug in proptastic."
    );
}
