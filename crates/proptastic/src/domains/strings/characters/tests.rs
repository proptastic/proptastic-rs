use super::*;
use crate::domains::{replayed, sampled};

#[test]
fn the_order_is_printable_ascii_then_the_controls_then_the_rest() {
    let first: String = (0..EVERYDAY).map(char_at).collect();
    assert_eq!(
        first,
        "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789 \
         !\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~"
    );
    let controls: Vec<u32> = (EVERYDAY..EVERYDAY + 34)
        .map(|index| u32::from(char_at(index)))
        .collect();
    let mut expected: Vec<u32> = (0..32).collect();
    expected.extend([0x7F, 0x80]);
    assert_eq!(controls, expected);
}

#[test]
fn the_golden_characters_are_at_their_places() {
    // The golden id's `"é\n\"😀"`, from 233, 105, 64 and 126464.
    assert_eq!(index_of('é'), 233);
    assert_eq!(index_of('\n'), 105);
    assert_eq!(index_of('"'), 64);
    assert_eq!(index_of('😀'), 126_464);
    for (index, c) in [(233, 'é'), (105, '\n'), (64, '"'), (126_464, '😀')] {
        assert_eq!(char_at(index), c);
    }
}

#[test]
fn the_order_skips_the_surrogates_and_ends_at_the_last_character() {
    let before = index_of('\u{d7ff}');
    assert_eq!(index_of('\u{e000}'), before + 1);
    assert_eq!(char_at(before), '\u{d7ff}');
    assert_eq!(char_at(before + 1), '\u{e000}');
    assert_eq!(index_of(char::MAX), BOUND);
    assert_eq!(char_at(BOUND), char::MAX);
    assert_eq!(BOUND, 1_112_063);
    assert_eq!(index_of('\u{7f}'), 127);
    assert_eq!(index_of('\u{1f}'), 126);
    assert_eq!(index_of('\u{80}'), 128);
    assert_eq!(index_of('\u{ff}'), 255);
}

#[test]
fn each_place_draws_the_character_whose_place_it_is() {
    let places = (0..300).chain((0..=BOUND).step_by(997)).chain([BOUND]);
    for index in places {
        assert_eq!(index_of(char_at(index)), index, "{index}");
    }
}

#[test]
fn a_character_is_one_choice_its_place() {
    let all = CodePoints::all();
    assert_eq!(replayed(&all, "0"), ('a', "0/1112063".into()));
    assert_eq!(replayed(&all, "233"), ('é', "233/1112063".into()));
    assert_eq!(
        replayed(&all, "9999999"),
        (char::MAX, "1112063/1112063".into())
    );
}

/// Java's fifty, then the contract's later edges after them, so the fifty keep their places
/// (decisions 143, 144, 147, 152 and 156).
#[test]
fn the_edges_are_java_s_fifty_then_the_survey_s_each_at_its_place() {
    let all = CodePoints::all();
    assert_eq!(all.edges.len(), 95);
    let edges: Vec<char> = all.edges.iter().map(|&place| char_at(place)).collect();
    assert_eq!(edges, EDGES);
    assert_eq!(&edges[..3], ['\\', '|', '"']);
    assert_eq!(&edges[48..50], ['\u{5d0}', '\u{627}']);
    let later: String = edges[50..].iter().collect();
    assert_eq!(
        later,
        "ßİıΣς\u{212a}ſﬁǅ$\u{7b}\u{7d}()[].*+?^`٠١٢٣٤٥٦٧٨٩०０１²=-@＝ᴮＡℌаΑ"
    );
    assert_eq!(edges[55], '\u{212a}');
    assert!(edges[50..].iter().all(|&c| u32::from(c) <= 0xFFFF));
}

/// Decision 147: each of the digits is numeric to Rust and none parses as a number.
#[test]
fn the_digits_are_numeric_and_none_parses() {
    for &digit in &EDGES[72..86] {
        assert!(digit.is_numeric(), "{digit}");
        assert!(digit.to_string().parse::<u32>().is_err(), "{digit}");
    }
}

/// Decision 143: each letter changes its length, or crosses into ASCII, when its case changes, or
/// has no one case.
#[test]
fn the_letters_break_what_case_mapping_keeps() {
    assert_eq!('ß'.to_uppercase().to_string(), "SS");
    assert_eq!('İ'.to_lowercase().count(), 2);
    assert_eq!('ı'.to_uppercase().to_string(), "I");
    assert_eq!('Σ'.to_lowercase().to_string(), "σ");
    assert_eq!('ς'.to_uppercase().to_string(), "Σ");
    assert_eq!('\u{212a}'.to_lowercase().to_string(), "k");
    assert_eq!('ſ'.to_uppercase().to_string(), "S");
    assert_eq!('ﬁ'.to_uppercase().to_string(), "FI");
    assert!(!'ǅ'.is_uppercase() && !'ǅ'.is_lowercase());
}

/// Decision 152: a string's first character drawn as an edge is one of the seven triggers one
/// time in 8, each as likely, and every other character leans as before.
#[test]
fn a_first_character_drawn_as_an_edge_leans_to_the_formula_triggers() {
    let all = CodePoints::all();
    let triggers: Vec<char> = all.triggers.iter().map(|&place| char_at(place)).collect();
    assert_eq!(triggers, ['=', '+', '-', '@', '＝', '\t', '\r']);
    let mut source = crate::Source::random(9);
    let firsts: Vec<char> = (0..16_000).map(|_| all.first(&mut source)).collect();
    let count = |set: &[char]| firsts.iter().filter(|c| set.contains(c)).count();
    // One in four is an edge: one in 8 of those a trigger, each of the rest one of 95.
    // So `＝`, which no plain draw reaches, about 0.7%, and `@` about 0.8%.
    let fullwidth = count(&['＝']);
    assert!((70..150).contains(&fullwidth), "{fullwidth}");
    let at = count(&['@']);
    assert!((80..200).contains(&at), "{at}");
    let without = all.without(&['\r']);
    assert_eq!(without.triggers.len(), 6);
    assert_eq!(
        replayed(&First(&Letters::All(all)), "5"),
        ('f', "5/1112063".into())
    );
}

#[test]
fn at_random_about_one_character_in_four_is_an_edge() {
    let drawn = sampled(CodePoints::all(), 3, 4000);
    let edges = drawn.iter().filter(|c| EDGES.contains(c)).count();
    // A quarter as edges, and more where the rest draws one of the edges in printable ASCII.
    assert!((1000..1500).contains(&edges), "{edges}");
    let everyday = drawn
        .iter()
        .filter(|&&c| index_of(c) < EVERYDAY && !EDGES.contains(&c))
        .count();
    assert!(everyday > 1000, "{everyday}");
}

/// The line breaks left out in the tests: all but next line and the paragraph separator.
const LEFT_OUT: [char; 5] = ['\n', '\u{b}', '\u{c}', '\r', '\u{2028}'];

#[test]
fn characters_left_out_are_never_drawn_and_the_rest_keep_their_order() {
    let breaks = CodePoints::all().without(&LEFT_OUT);
    // '\t' is 104, '\n' to '\r' 105 to 108, so 105 draws what was 109.
    assert_eq!(replayed(&breaks, "104"), ('\t', "104/1112058".into()));
    assert_eq!(replayed(&breaks, "105"), ('\u{e}', "105/1112058".into()));
    assert_eq!(
        replayed(&breaks, "99999999"),
        (char::MAX, "1112058/1112058".into())
    );
    let around = index_of('\u{2027}') - 4;
    assert_eq!(replayed(&breaks, &around.to_string()).0, '\u{2027}');
    let after = (around + 1).to_string();
    assert_eq!(replayed(&breaks, &after).0, '\u{2029}');
    assert_eq!(breaks.without(&['\n']), breaks, "leaving one out twice");
    for c in sampled(&breaks, 5, 2000) {
        assert!(!LEFT_OUT.contains(&c), "{c:?}");
    }
}

#[test]
fn the_edges_left_in_keep_their_characters() {
    let breaks = CodePoints::all().without(&LEFT_OUT);
    let left: Vec<char> = breaks
        .edges
        .iter()
        .map(|&index| char_at(breaks.place_at(index)))
        .collect();
    let kept: Vec<char> = EDGES
        .iter()
        .copied()
        .filter(|c| !LEFT_OUT.contains(c))
        .collect();
    assert_eq!(left, kept);
}

#[test]
fn an_alphabet_draws_each_character_evenly_the_first_the_simplest() {
    let letters = Letters::Alphabet(vec!['x', 'y', 'x']);
    assert_eq!(replayed(&letters, "0"), ('x', "0/2".into()));
    assert_eq!(replayed(&letters, "1"), ('y', "1/2".into()));
    assert_eq!(replayed(&letters, "7"), ('x', "2/2".into()));
    let drawn = sampled(&letters, 11, 3000);
    let xs = drawn.iter().filter(|&&c| c == 'x').count();
    assert!((1850..2150).contains(&xs), "{xs}");
}

#[test]
fn an_alphabet_leaves_characters_out_by_value() {
    let letters = Letters::Alphabet(vec!['a', '\n', 'b']);
    assert_eq!(letters.without(&['\n']), Letters::Alphabet(vec!['a', 'b']));
    assert!(!letters.none());
    assert!(letters.without(&['a', '\n', 'b']).none());
    let all = Letters::All(CodePoints::all());
    assert!(!all.without(&['a']).none());
    assert_eq!(
        all.without(&['a']),
        Letters::All(CodePoints::all().without(&['a']))
    );
    assert_eq!(replayed(&all, "1"), ('b', "1/1112063".into()));
}
