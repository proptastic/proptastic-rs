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

#[test]
fn the_edges_are_java_s_fifty_each_at_its_place() {
    let all = CodePoints::all();
    assert_eq!(all.edges.len(), 50);
    let edges: Vec<char> = all.edges.iter().map(|&place| char_at(place)).collect();
    assert_eq!(edges, EDGES);
    assert_eq!(&edges[..3], ['\\', '|', '"']);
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
