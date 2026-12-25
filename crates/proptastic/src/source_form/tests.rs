use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use super::*;
use crate::SourceForm;

/// `value` as source, on one line.
fn source(value: impl SourceForm) -> String {
    value.source_form().unwrap().flat()
}

/// `value` as people read it, on one line.
fn shown(value: impl SourceForm) -> String {
    value.shown().flat()
}

#[test]
fn a_whole_number_is_typed_in_source_and_plain_for_people() {
    assert_eq!(source(50_i64), "50_i64");
    assert_eq!(source(-7_i8), "-7_i8");
    assert_eq!(source(i32::MIN), "i32::MIN");
    assert_eq!(source(i128::MIN), "i128::MIN");
    assert_eq!(source(isize::MIN), "isize::MIN");
    assert_eq!(source(i32::MAX), "i32::MAX");
    assert_eq!(source(255_u8), "255_u8");
    assert_eq!(source(0_usize), "0_usize");
    assert_eq!(source(u128::MAX), "u128::MAX");
    assert_eq!(shown(i32::MIN), "i32::MIN");
    assert_eq!(shown(50_u64), "50");
}

#[test]
fn a_float_s_specials_are_named_in_source() {
    assert_eq!(source(f64::NAN), "f64::NAN");
    assert_eq!(source(f64::INFINITY), "f64::INFINITY");
    assert_eq!(source(f64::NEG_INFINITY), "f64::NEG_INFINITY");
    assert_eq!(source(f32::NAN), "f32::NAN");
    assert_eq!(source(f32::NEG_INFINITY), "f32::NEG_INFINITY");
    assert_eq!(source(1.5_f64), "1.5_f64");
    assert_eq!(source(2.0_f64), "2.0_f64");
    assert_eq!(source(-0.0_f64), "-0.0_f64");
    assert_eq!(source(1e-7_f64), "1e-7_f64");
    assert_eq!(source(0.1_f32), "0.1_f32");
    assert_eq!(shown(f64::NAN), "NaN");
    assert_eq!(shown(2.0_f32), "2.0");
}

/// A value whose `Debug` is written by hand.
struct Worded(&'static str);

impl std::fmt::Debug for Worded {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

impl SourceForm for Worded {}

#[test]
fn a_value_s_own_words_hide_nothing() {
    assert_eq!(
        shown(Worded("top\nbottom\t\u{202e} \"C:\\\" it's\0")),
        "top\\nbottom\\t\\u{202e} \"C:\\\" it's\\u{0}"
    );
}

#[test]
fn an_infinity_is_shown_as_every_edition_shows_it() {
    assert_eq!(shown(f64::INFINITY), "Infinity");
    assert_eq!(shown(f64::NEG_INFINITY), "-Infinity");
    assert_eq!(shown(f32::INFINITY), "Infinity");
    assert_eq!(shown(f32::NEG_INFINITY), "-Infinity");
    assert_eq!(shown(-2.5_f64), "-2.5");
    assert_eq!(shown(f64::MAX), "1.7976931348623157E308");
}

#[test]
fn a_scalar_is_its_own_source() {
    assert_eq!(source(true), "true");
    assert_eq!(shown(false), "false");
    assert_eq!(source(()), "()");
    assert_eq!(shown(()), "()");
    assert_eq!(source('x'), "'x'");
    assert_eq!(source('\''), r"'\''");
    assert_eq!(shown('"'), "'\"'");
}

#[test]
fn a_string_is_quoted_and_owned_in_source() {
    assert_eq!(source("alice".to_string()), r#""alice".to_string()"#);
    assert_eq!(shown("alice".to_string()), r#""alice""#);
    assert_eq!(source("tea"), r#""tea""#);
    assert_eq!(shown("tea"), r#""tea""#);
}

#[test]
fn what_a_reader_can_t_see_is_escaped() {
    assert_eq!(quoted("a\"b\\c"), r#""a\"b\\c""#);
    assert_eq!(quoted("1\n2\t3\r"), r#""1\n2\t3\r""#);
    assert_eq!(quoted("'"), r#""'""#);
    assert_eq!(quoted("\u{0}\u{7f}\u{85}"), r#""\u{0}\u{7f}\u{85}""#);
    assert_eq!(quoted("a\u{202e}b"), r#""a\u{202e}b""#);
    // Format, separator, private-use and unassigned characters, as Unicode 16.0.0 assigns them.
    let hidden = [
        '\u{ad}',
        '\u{61c}',
        '\u{180e}',
        '\u{200b}',
        '\u{200f}',
        '\u{2028}',
        '\u{2060}',
        '\u{2064}',
        '\u{2065}',
        '\u{2066}',
        '\u{206f}',
        '\u{feff}',
        '\u{fff9}',
        '\u{fffb}',
        '\u{378}',
        '\u{e000}',
        '\u{fffe}',
        '\u{e0001}',
        '\u{10ffff}',
    ];
    for c in hidden {
        assert_eq!(
            quoted(&c.to_string()),
            format!("\"\\u{{{:x}}}\"", u32::from(c))
        );
    }
    // Assigned in Unicode 16.0, whatever the toolchain's own data says: Cyrillic Tje, a Kawi sign.
    let seen = [
        '\u{ac}',
        '\u{a0}',
        '\u{2027}',
        '\u{2070}',
        '\u{fffc}',
        'é',
        '中',
        '😀',
        '\u{1c89}',
        '\u{11f00}',
    ];
    for c in seen {
        assert_eq!(quoted(&c.to_string()), format!("\"{c}\""));
    }
}

/// The contract's `escaping.short`: each point and the escape it takes, `\n` for a line feed.
fn short_escapes() -> Vec<(char, String)> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contract/v1.json");
    let contract: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    contract["escaping"]["short"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| {
            let point = u32::from_str_radix(entry["point"].as_str().unwrap(), 16).unwrap();
            let escape = entry["escape"].as_str().unwrap().to_string();
            (char::from_u32(point).unwrap(), escape)
        })
        .collect()
}

#[test]
fn each_short_escape_is_the_contracts() {
    let short = short_escapes();
    assert_eq!(short.len(), 3);
    for (c, escape) in short {
        assert_eq!(shown(c.to_string()), format!("\"{escape}\""), "{c:?}");
    }
}

#[test]
fn a_collection_is_built_as_rust_builds_it() {
    assert_eq!(source(vec![0_i32, i32::MIN]), "vec![0_i32, i32::MIN]");
    assert_eq!(shown(vec![0_i32, i32::MIN]), "[0, i32::MIN]");
    assert_eq!(source(Vec::<i64>::new()), "vec![]");
    assert_eq!(source(Some(3_u8)), "Some(3_u8)");
    assert_eq!(shown(Some(3_u8)), "Some(3)");
    assert_eq!(source(None::<u8>), "None");
    assert_eq!(shown(None::<u8>), "None");
    assert_eq!(source(Box::new(1_u8)), "Box::new(1_u8)");
    assert_eq!(shown(Box::new(1_u8)), "1");
}

#[test]
fn a_tree_set_or_map_keeps_its_own_order() {
    assert_eq!(
        source(BTreeSet::from([2_u8, 1])),
        "BTreeSet::from([1_u8, 2_u8])"
    );
    assert_eq!(shown(BTreeSet::from([2_u8, 1])), "{1, 2}");
    assert_eq!(source(BTreeSet::<u8>::new()), "BTreeSet::new()");
    let map = BTreeMap::from([(2_u8, true), (1, false)]);
    assert_eq!(
        source(map.clone()),
        "BTreeMap::from([(1_u8, false), (2_u8, true)])"
    );
    assert_eq!(shown(map), "{1: false, 2: true}");
    assert_eq!(source(BTreeMap::<u8, u8>::new()), "BTreeMap::new()");
}

#[test]
fn a_hash_set_or_map_is_written_in_a_stable_order() {
    let set: HashSet<u32> = (0..40).rev().collect();
    let numbers: Vec<String> = (0..40).map(|n| format!("{n}_u32")).collect();
    assert_eq!(
        source(set.clone()),
        format!("HashSet::from([{}])", numbers.join(", "))
    );
    let plain: Vec<String> = (0..40).map(|n| n.to_string()).collect();
    assert_eq!(shown(set), format!("{{{}}}", plain.join(", ")));
    assert_eq!(source(HashSet::<u8>::new()), "HashSet::new()");
    let map = HashMap::from([(10_u8, "ten"), (9, "nine"), (100, "hundred")]);
    assert_eq!(
        source(map.clone()),
        r#"HashMap::from([(9_u8, "nine"), (10_u8, "ten"), (100_u8, "hundred")])"#
    );
    assert_eq!(shown(map), r#"{9: "nine", 10: "ten", 100: "hundred"}"#);
    // A map's own order is random: forty entries leave one chance in 40! that it's already sorted.
    let many: HashMap<u32, u32> = (0..40).rev().map(|n| (n, n * 2)).collect();
    let entries: Vec<String> = (0..40)
        .map(|n| format!("({n}_u32, {}_u32)", n * 2))
        .collect();
    assert_eq!(
        source(many),
        format!("HashMap::from([{}])", entries.join(", "))
    );
    assert_eq!(source(HashMap::<u8, u8>::new()), "HashMap::new()");
}

#[test]
fn people_order_numbers_by_their_value_and_the_rest_by_character() {
    let ordered = |words: &[&'static str]| -> Vec<&'static str> {
        let mut sorted = words.to_vec();
        sorted.sort_by(|a, b| natural(a, b));
        sorted
    };
    assert_eq!(ordered(&["10", "9", "100", "09"]), ["9", "09", "10", "100"]);
    assert_eq!(ordered(&["b", "a2", "a10", "a"]), ["a", "a2", "a10", "b"]);
    assert_eq!(ordered(&["x1y2", "x1y1", "x1"]), ["x1", "x1y1", "x1y2"]);
    assert_eq!(ordered(&["é", "e", "ea"]), ["e", "ea", "é"]);
    assert_eq!(natural("7", "7"), std::cmp::Ordering::Equal);
    assert_eq!(natural("7a", "7"), std::cmp::Ordering::Greater);
    assert_eq!(natural("a", "1"), std::cmp::Ordering::Greater);
    assert_eq!(natural("1", "a"), std::cmp::Ordering::Less);
    assert_eq!(digits("007x"), ("7", "x"));
    assert_eq!(digits("12"), ("12", ""));
}

#[test]
fn a_byte_string_is_a_literal_in_hex_on_both_lines() {
    let bytes = vec![0xca_u8, 0xfe, 0xba, 0xbe, 0x00, 0x0a];
    let literal = r#"b"\xca\xfe\xba\xbe\x00\x0a".to_vec()"#;
    assert_eq!(source(bytes.clone()), literal);
    assert_eq!(shown(bytes), literal);
    assert_eq!(source(Vec::<u8>::new()), r#"b"".to_vec()"#);
    assert_eq!(shown(Vec::<u8>::new()), r#"b"".to_vec()"#);
    assert_eq!(
        source((vec![255_u8], 255_u8)),
        r#"(b"\xff".to_vec(), 255_u8)"#
    );
    assert_eq!(source(Some(vec![1_u8])), r#"Some(b"\x01".to_vec())"#);
    assert_eq!(source(vec![vec![1_u8]]), r#"vec![b"\x01".to_vec()]"#);
}

#[test]
fn a_tuple_is_written_as_rust_writes_it_and_splits_into_its_draws() {
    assert_eq!(source((0_i8, true)), "(0_i8, true)");
    assert_eq!(shown((0_i8, true)), "(0, true)");
    assert_eq!(source((7_u8,)), "(7_u8,)");
    assert_eq!(shown((1, 2, 3, 4, 5, 6)), "(1, 2, 3, 4, 5, 6)");
    let pair = (1_u8, "x".to_string());
    let draws: Vec<String> = pair
        .draws()
        .iter()
        .map(|draw| draw.shown().flat())
        .collect();
    assert_eq!(draws, ["1", "\"x\""]);
    let one: Vec<String> = vec![1_i32]
        .draws()
        .iter()
        .map(|draw| draw.shown().flat())
        .collect();
    assert_eq!(one, ["[1]"]);
}

#[derive(Debug)]
struct Opaque;

impl SourceForm for Opaque {}

/// A value with no source form that a set can hold.
#[derive(Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct Unhashed;

impl SourceForm for Unhashed {}

#[test]
fn one_part_with_no_source_form_leaves_the_whole_without() {
    assert_eq!(Opaque.source_form(), None);
    assert_eq!(shown(Opaque), "Opaque");
    assert_eq!(vec![Opaque].source_form(), None);
    assert_eq!(Some(Opaque).source_form(), None);
    assert_eq!(Box::new(Opaque).source_form(), None);
    assert_eq!((1_u8, Opaque).source_form(), None);
    assert_eq!(HashMap::from([(1_u8, Opaque)]).source_form(), None);
    assert_eq!(HashMap::from([(Unhashed, 1_u8)]).source_form(), None);
    assert_eq!(HashSet::from([Unhashed]).source_form(), None);
    assert_eq!(BTreeSet::from([Unhashed]).source_form(), None);
    assert_eq!(BTreeMap::from([(Unhashed, 1_u8)]).source_form(), None);
    assert_eq!(BTreeMap::from([(1_u8, Unhashed)]).source_form(), None);
    assert_eq!(source(Vec::<Opaque>::new()), "vec![]");
}

/// A tuple struct, as the derive writes one.
#[derive(Debug, PartialEq, Eq, Hash, PartialOrd, Ord, SourceForm)]
struct Point(i64, i64);

/// A struct with named fields.
#[derive(Debug, SourceForm)]
struct Order {
    held: Vec<Point>,
    side: Side,
}

#[derive(Debug, PartialEq, Eq, Hash, PartialOrd, Ord, SourceForm)]
enum Side {
    Buy,
    Limit(u32),
    Stop { at: u32 },
}

#[test]
fn a_derived_type_is_written_as_its_literal() {
    assert_eq!(source(Point(1, -2)), "Point(1_i64, -2_i64)");
    assert_eq!(shown(Point(1, -2)), "Point(1, -2)");
    let order = Order {
        held: vec![Point(0, 0)],
        side: Side::Stop { at: 3 },
    };
    assert_eq!(
        source(order),
        "Order { held: vec![Point(0_i64, 0_i64)], side: Side::Stop { at: 3_u32 } }"
    );
    assert_eq!(source(Side::Buy), "Side::Buy");
    assert_eq!(shown(Side::Limit(5)), "Side::Limit(5)");
}

#[test]
fn the_types_whose_source_doesn_t_name_their_fields_are_listed_once_in_order() {
    let unnamed = |value: &dyn SourceForm| {
        let mut shapes = Vec::new();
        value.unnamed(&mut shapes);
        shapes
    };
    let order = Order {
        held: vec![Point(0, 0), Point(1, 1)],
        side: Side::Limit(2),
    };
    assert_eq!(unnamed(&order), ["Point(i64, i64)", "Side::Limit(u32)"]);
    assert_eq!(unnamed(&Side::Buy), Vec::<String>::new());
    assert_eq!(unnamed(&Some(Box::new(Point(0, 0)))), ["Point(i64, i64)"]);
    assert_eq!(
        unnamed(&(Side::Limit(1), Point(0, 0))),
        ["Side::Limit(u32)", "Point(i64, i64)"]
    );
    assert_eq!(unnamed(&BTreeSet::from([Point(0, 0)])), ["Point(i64, i64)"]);
    assert_eq!(unnamed(&HashSet::from([Point(0, 0)])), ["Point(i64, i64)"]);
    let tree = BTreeMap::from([(Point(0, 0), Side::Limit(1))]);
    assert_eq!(unnamed(&tree), ["Point(i64, i64)", "Side::Limit(u32)"]);
    let hashed = HashMap::from([(Side::Limit(1), Point(0, 0))]);
    assert_eq!(unnamed(&hashed), ["Side::Limit(u32)", "Point(i64, i64)"]);
    assert_eq!(unnamed(&None::<Point>), Vec::<String>::new());
    assert_eq!(unnamed(&1_u8), Vec::<String>::new());
}
