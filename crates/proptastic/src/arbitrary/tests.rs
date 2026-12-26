use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt::Debug;
use std::num::{NonZeroI8, NonZeroI64, NonZeroU8, NonZeroU128};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::sync::Arc;

use proptastic_files::choices::Choices;

use super::collections::UNPAIRED_UNITS;
use super::*;
use crate::domains::{replayed, sampled};
use crate::{
    Arbitrary, IntoDomain, SourceForm, booleans, doubles, integers, lists, maps, optionals, sets,
    strings,
};

mod nesting;

#[derive(Debug, PartialEq, Arbitrary, SourceForm)]
enum Side {
    Buy,
    #[proptastic(weighted = 3)]
    Sell,
}

#[derive(Debug, PartialEq, Arbitrary, SourceForm)]
struct Line {
    side: Side,
    quantity: u32,
}

#[derive(Debug, PartialEq, Arbitrary, SourceForm)]
struct Order {
    lines: Vec<Line>,
    first: Option<Box<Line>>,
}

#[derive(Debug, PartialEq, Arbitrary, SourceForm)]
struct Pair(u8, i16);

#[derive(Debug, PartialEq, Arbitrary, SourceForm)]
struct Marker;

#[derive(Debug, PartialEq, Arbitrary, SourceForm)]
enum Shape {
    Dot,
    Circle(u8),
    Rect { w: u8, h: u8 },
}

/// A list that holds itself through a variant.
#[derive(Debug, PartialEq, Arbitrary, SourceForm)]
enum Chain {
    End,
    Next(Box<Chain>),
}

/// A list that holds itself through an `Option`.
#[derive(Debug, PartialEq, Arbitrary, SourceForm)]
struct Node {
    next: Option<Box<Node>>,
}

/// A tree that holds itself through a `Vec`.
#[derive(Debug, PartialEq, Arbitrary, SourceForm)]
struct Tree {
    children: Vec<Tree>,
}

/// An enum with no way to end a draw.
#[derive(Debug, Arbitrary, SourceForm)]
enum Endless {
    More(Box<Endless>),
    Many(Vec<Endless>),
}

/// What `domain` draws from the choices `text`, and the spans it drew them in.
fn spanned<T>(domain: impl IntoDomain<T>, text: &str) -> (T, String) {
    let choices = Choices::parse(text).unwrap();
    let mut source = Source::spanned(choices.choices());
    let value = source.draw(domain);
    (value, source.drawn().spans.text())
}

/// Whether `any::<T>()` draws what `word` draws, value for value and choice for choice.
fn draws_as<T: Arbitrary + Debug>(word: impl IntoDomain<T> + Clone) {
    for seed in 0..20 {
        let mut by_type = Source::random(seed);
        let mut by_word = Source::random(seed);
        for _ in 0..10 {
            let drawn = format!("{:?}", by_type.draw(any::<T>()));
            assert_eq!(drawn, format!("{:?}", by_word.draw(word.clone())));
        }
        assert_eq!(by_type.choices().text(), by_word.choices().text());
    }
}

#[test]
fn each_number_and_bool_draws_as_its_word() {
    draws_as::<i8>(integers::<i8>());
    draws_as::<i16>(integers::<i16>());
    draws_as::<i32>(integers::<i32>());
    draws_as::<i64>(integers::<i64>());
    draws_as::<i128>(integers::<i128>());
    draws_as::<isize>(integers::<isize>());
    draws_as::<u8>(integers::<u8>());
    draws_as::<u16>(integers::<u16>());
    draws_as::<u32>(integers::<u32>());
    draws_as::<u64>(integers::<u64>());
    draws_as::<u128>(integers::<u128>());
    draws_as::<usize>(integers::<usize>());
    draws_as::<f32>(doubles::<f32>());
    draws_as::<f64>(doubles::<f64>());
    draws_as::<bool>(booleans());
    draws_as::<String>(strings());
    draws_as::<Vec<String>>(lists(strings()));
}

#[test]
fn collections_and_options_draw_as_their_words() {
    draws_as::<Vec<u8>>(lists(integers::<u8>()));
    draws_as::<Option<i32>>(optionals(integers::<i32>()));
    draws_as::<(u8, bool)>((integers::<u8>(), booleans()));
    for seed in 0..20 {
        let set: HashSet<u8> = sampled(any::<HashSet<u8>>(), seed, 5)
            .into_iter()
            .flatten()
            .collect();
        let word: HashSet<u8> = sampled(sets(integers::<u8>()), seed, 5)
            .into_iter()
            .flatten()
            .collect();
        assert_eq!(set, word);
        let tree: BTreeSet<u8> = sampled(any::<BTreeSet<u8>>(), seed, 5)
            .into_iter()
            .flatten()
            .collect();
        assert_eq!(tree, word.into_iter().collect());
        let map = sampled(any::<HashMap<u8, bool>>(), seed, 5);
        let word = sampled(maps(integers::<u8>(), booleans()), seed, 5);
        assert_eq!(map, word);
        let tree = sampled(any::<BTreeMap<u8, bool>>(), seed, 5);
        let sorted: Vec<BTreeMap<u8, bool>> =
            word.into_iter().map(|m| m.into_iter().collect()).collect();
        assert_eq!(tree, sorted);
    }
}

/// R35: `Arbitrary` for `Vec<T>` covers every `T`, so a `Vec<u8>` drawn by type is a list of
/// `u8`s, in a list's span, never `bytes()`'s, and still written as a byte string.
#[test]
fn a_vec_of_u8_by_type_draws_as_a_list_and_pins_as_a_byte_string() {
    let choices = "1/1 7/255 1/1 9/255 0/1";
    let (by_type, span) = spanned(any::<Vec<u8>>(), choices);
    assert_eq!(
        (by_type.clone(), span.clone()),
        spanned(lists(integers::<u8>()), choices)
    );
    assert!(span.starts_with("list["), "{span}");
    let (_, by_word) = spanned(crate::bytes(), "0/1 7/255 1/1 9/255 0/1");
    assert!(by_word.starts_with("bytes["), "{by_word}");
    assert_eq!(
        by_type.source_form().unwrap().flat(),
        r#"b"\x07\x09".to_vec()"#
    );
}

/// R53: a `Vec<u16>` drawn by type leans, one list in 8, to UTF-16 with a surrogate unpaired,
/// written as the plain choices of its units, so `String::from_utf16` refuses it and a replay of
/// its choices draws it again; a list of any other type, and a set of `u16`s, never.
#[test]
fn a_vec_of_u16_by_type_leans_to_an_unpaired_surrogate() {
    let drawn = sampled(any::<Vec<u16>>(), 0x5eed, 8_000);
    let unpaired: Vec<&Vec<u16>> = drawn
        .iter()
        .filter(|units| UNPAIRED_UNITS.contains(&units.as_slice()))
        .collect();
    assert!((850..1_150).contains(&unpaired.len()), "{}", unpaired.len());
    assert!(
        unpaired
            .iter()
            .all(|units| String::from_utf16(units).is_err())
    );
    for units in UNPAIRED_UNITS {
        assert!(
            unpaired.iter().any(|drawn| drawn.as_slice() == units),
            "{units:?}"
        );
    }
    let mut source = Source::random(0x5eed);
    let found = std::iter::repeat_with(|| {
        let mark = source.mark();
        let units = source.draw(any::<Vec<u16>>());
        let values: Vec<u64> = source.choices().choices()[mark..]
            .iter()
            .map(|choice| choice.value)
            .collect();
        (units, values)
    })
    .find(|(units, _)| units.as_slice() == [0x61, 0xD83D])
    .unwrap();
    assert_eq!(found.1, [1, 0x61, 1, 0xD83D, 0]);
    let text = "1/1 97/65535 1/1 55357/65535 0/1";
    assert_eq!(
        replayed(any::<Vec<u16>>(), text),
        (vec![0x61, 0xD83D], text.into())
    );
    let words = sampled(any::<Vec<u32>>(), 0x5eed, 2_000);
    assert!(!words.iter().any(|units| units.as_slice() == [0xD800]));
    let sets = sampled(any::<BTreeSet<u16>>(), 0x5eed, 2_000);
    assert!(!sets.iter().any(|units| units.iter().eq([&0xD800])));
}

#[test]
fn a_collection_draws_in_its_span_each_element_in_its_own() {
    assert_eq!(
        spanned(any::<Vec<u8>>(), "1/1 7/255 1/1 9/255 0/1"),
        (
            vec![7, 9],
            "list[0,5){element[0,2) element[2,4)}".to_string()
        )
    );
    assert_eq!(
        spanned(any::<BTreeSet<u8>>(), "1/1 7/255 1/1 7/255 0/1"),
        (
            BTreeSet::from([7]),
            "set[0,5){element[0,2) element[2,4)}".to_string()
        )
    );
    assert_eq!(
        spanned(any::<HashSet<u8>>(), "1/1 7/255 0/1"),
        (HashSet::from([7]), "set[0,3){element[0,2)}".to_string())
    );
    // A key drawn again keeps its first value.
    assert_eq!(
        spanned(
            any::<BTreeMap<u8, u8>>(),
            "1/1 7/255 1/255 1/1 7/255 2/255 0/1"
        ),
        (
            BTreeMap::from([(7, 1)]),
            "map[0,7){entry[0,3) entry[3,6)}".to_string()
        )
    );
    assert_eq!(
        spanned(any::<HashMap<u8, u8>>(), "1/1 7/255 1/255 0/1").0,
        HashMap::from([(7, 1)])
    );
}

#[test]
fn a_span_ends_where_its_draw_does() {
    let choices = Choices::parse("1/1 1/255 0/1 1/255 0/1 1/255 1/255").unwrap();
    let mut source = Source::spanned(choices.choices());
    source.draw(any::<Option<u8>>());
    let _ = source.draw(any::<Result<u8, u8>>());
    source.draw(any::<Vec<u8>>());
    source.draw(any::<(u8,)>());
    source.draw(any::<u8>());
    assert_eq!(
        source.drawn().spans.text(),
        "optional[0,2) variant[2,4) list[4,5) record[5,6){field[5,6)}"
    );
}

#[test]
fn a_type_drawn_beside_itself_starts_at_the_top_again() {
    let ones = ["1/1"; 30].join(" ");
    let next = |inner| Chain::Next(Box::new(inner));
    let deepest = next(next(next(next(Chain::End))));
    let (chains, _) = replayed(any::<[Chain; 2]>(), &ones);
    assert_eq!(chains, [deepest, next(next(next(next(Chain::End))))]);
    let (nodes, _) = replayed(any::<[Node; 2]>(), &ones);
    let depth = |node: &Node| {
        let mut depth = 0;
        let mut at = node;
        while let Some(next) = &at.next {
            depth += 1;
            at = next;
        }
        depth
    };
    assert_eq!((depth(&nodes[0]), depth(&nodes[1])), (4, 4));
}

#[test]
fn a_collection_stops_at_a_hundred_elements() {
    let distinct: Vec<String> = (0..150).map(|n| format!("1/1 {n}/255")).collect();
    let distinct = distinct.join(" ");
    assert_eq!(replayed(any::<HashSet<u8>>(), &distinct).0.len(), 100);
    assert_eq!(replayed(any::<BTreeSet<u8>>(), &distinct).0.len(), 100);
    let entries: Vec<String> = (0..150).map(|n| format!("1/1 {n}/255 0/1")).collect();
    let entries = entries.join(" ");
    assert_eq!(replayed(any::<HashMap<u8, bool>>(), &entries).0.len(), 100);
    assert_eq!(replayed(any::<BTreeMap<u8, bool>>(), &entries).0.len(), 100);
    let ones = ["1/1 1/1"; 150].join(" ");
    let (list, _) = replayed(any::<Vec<bool>>(), &ones);
    assert_eq!(list.len(), 100);
    let (set, _) = replayed(any::<HashSet<u8>>(), &["1/1 1/255"; 150].join(" "));
    assert_eq!(set.len(), 1);
}

#[test]
fn an_option_is_none_first_then_some() {
    assert_eq!(replayed(any::<Option<u8>>(), "0/1"), (None, "0/1".into()));
    assert_eq!(
        spanned(any::<Option<u8>>(), "1/1 4/255"),
        (Some(4), "optional[0,2)".to_string())
    );
}

#[test]
fn a_result_is_ok_first_then_err() {
    let ok: (Result<u8, bool>, String) = spanned(any(), "0/1 5/255");
    assert_eq!(ok, (Ok(5), "variant[0,2)".to_string()));
    assert_eq!(replayed(any::<Result<u8, bool>>(), "1/1 1/1").0, Err(true));
}

#[test]
fn a_char_is_one_character_in_strings_order_a_the_simplest() {
    let bound = crate::domains::CHARACTER_BOUND;
    for (choice, expected) in [
        (0, 'a'),
        (26, 'A'),
        (52, '0'),
        (62, ' '),
        (95, '\0'),
        (127, '\u{7f}'),
        (128, '\u{80}'),
        (bound, '\u{10ffff}'),
    ] {
        let text = format!("{choice}/{bound}");
        assert_eq!(replayed(any::<char>(), &text), (expected, text.clone()));
    }
}

#[test]
fn a_char_draws_as_a_string_draws_each_of_its_own() {
    let bound = crate::domains::CHARACTER_BOUND;
    for (c, text) in sampled_with_choices::<char>(0..200) {
        let (choice, drawn_under) = text.split_once('/').unwrap();
        assert_eq!(drawn_under, bound.to_string());
        let (string, _) = replayed(strings(), &format!("1/1 {choice}/{bound} 0/1"));
        assert_eq!(string, c.to_string(), "{text}");
    }
}

/// One value of `T` by type from each seed, with the choices it took.
fn sampled_with_choices<T: Arbitrary>(seeds: std::ops::Range<u64>) -> Vec<(T, String)> {
    seeds
        .map(|seed| {
            let mut source = Source::random(seed);
            let value = source.draw(any::<T>());
            (value, source.choices().text().to_string())
        })
        .collect()
}

#[test]
fn a_pointer_draws_as_what_it_points_to() {
    assert_eq!(
        replayed(any::<Box<u8>>(), "3/255"),
        (Box::new(3), "3/255".into())
    );
    assert_eq!(replayed(any::<Rc<u8>>(), "3/255").0, Rc::new(3));
    assert_eq!(replayed(any::<Arc<u8>>(), "3/255").0, Arc::new(3));
    assert_eq!(replayed(any::<()>(), "3/255"), ((), String::new()));
}

#[test]
fn a_tuple_and_an_array_draw_each_part_in_a_field() {
    assert_eq!(
        spanned(any::<(u8, bool)>(), "3/255 1/1"),
        ((3, true), "record[0,2){field[0,1) field[1,2)}".to_string())
    );
    assert_eq!(
        spanned(any::<[u8; 3]>(), "1/255 2/255 3/255"),
        (
            [1, 2, 3],
            "record[0,3){field[0,1) field[1,2) field[2,3)}".to_string()
        )
    );
    assert_eq!(replayed(any::<(u8,)>(), "3/255").0, (3,));
    assert_eq!(
        replayed(any::<(u8, u8, u8)>(), "1/255 2/255 3/255").0,
        (1, 2, 3)
    );
    let four = replayed(any::<(u8, u8, u8, u8)>(), "1/255 2/255 3/255 4/255").0;
    assert_eq!(four, (1, 2, 3, 4));
    let five = replayed(
        any::<(u8, u8, u8, u8, u8)>(),
        "1/255 2/255 3/255 4/255 5/255",
    )
    .0;
    assert_eq!(five, (1, 2, 3, 4, 5));
    let six = replayed(
        any::<(u8, u8, u8, u8, u8, u8)>(),
        "1/255 2/255 3/255 4/255 5/255 6/255",
    );
    assert_eq!(six.0, (1, 2, 3, 4, 5, 6));
}

#[test]
fn a_non_zero_integer_shrinks_toward_one_and_reaches_both_ends() {
    let signed = |index: u64| {
        replayed(any::<NonZeroI8>(), &format!("{index}/254"))
            .0
            .get()
    };
    assert_eq!((0..5).map(signed).collect::<Vec<_>>(), [1, 2, -1, 3, -2]);
    assert_eq!(signed(254), i8::MIN);
    assert_eq!(signed(251), i8::MAX);
    let wide = replayed(any::<NonZeroI64>(), "0/18446744073709551614").0;
    assert_eq!(wide.get(), 1);
    let unsigned = |index: u64| {
        replayed(any::<NonZeroU8>(), &format!("{index}/254"))
            .0
            .get()
    };
    assert_eq!((unsigned(0), unsigned(1), unsigned(254)), (1, 2, u8::MAX));
    let widest = replayed(
        any::<NonZeroU128>(),
        "0/18446744073709551615 0/18446744073709551614",
    );
    assert_eq!(widest.0.get(), 1);
    for seed in 0..50 {
        let drawn = sampled(any::<NonZeroI8>(), seed, 20);
        assert!(drawn.iter().all(|n| n.get() != 0));
    }
}

#[test]
fn a_struct_draws_its_fields_in_order_in_a_record() {
    assert_eq!(
        spanned(any::<Line>(), "1/3 9/4294967295"),
        (
            Line {
                side: Side::Sell,
                quantity: 9
            },
            "record[0,2){field[0,1){variant[0,1)} field[1,2)}".to_string()
        )
    );
    assert_eq!(
        spanned(any::<Pair>(), "2/255 2/65535"),
        (
            Pair(2, -1),
            "record[0,2){field[0,1) field[1,2)}".to_string()
        )
    );
    assert_eq!(
        spanned(any::<Marker>(), ""),
        (Marker, "record[0,0)".to_string())
    );
}

#[test]
fn an_enum_s_variants_are_drawn_in_order_by_weight() {
    let side = |index: u64| replayed(any::<Side>(), &format!("{index}/3")).0;
    assert_eq!(
        (0..4).map(side).collect::<Vec<_>>(),
        [Side::Buy, Side::Sell, Side::Sell, Side::Sell]
    );
    assert_eq!(replayed(any::<Shape>(), "0/2"), (Shape::Dot, "0/2".into()));
    assert_eq!(
        spanned(any::<Shape>(), "1/2 7/255"),
        (
            Shape::Circle(7),
            "variant[0,2){record[1,2){field[1,2)}}".to_string()
        )
    );
    assert_eq!(
        replayed(any::<Shape>(), "2/2 1/255 2/255").0,
        Shape::Rect { w: 1, h: 2 }
    );
}

#[test]
fn a_type_that_holds_itself_ends_past_four_levels() {
    // Each level picks the variant that goes on, until only the one that ends is left.
    let ones = ["1/1"; 10].join(" ");
    let (chain, choices) = replayed(any::<Chain>(), &ones);
    let next = |inner| Chain::Next(Box::new(inner));
    assert_eq!(chain, next(next(next(next(Chain::End)))));
    assert_eq!(choices, "1/1 1/1 1/1 1/1 0/0");
    let (node, choices) = replayed(any::<Node>(), &ones);
    let mut depth = 0;
    let mut at = &node;
    while let Some(next) = &at.next {
        depth += 1;
        at = next;
    }
    assert_eq!((depth, choices.as_str()), (4, "1/1 1/1 1/1 1/1"));
}

#[test]
fn a_tree_drawn_at_random_stays_small() {
    fn size(tree: &Tree) -> usize {
        1 + tree.children.iter().map(size).sum::<usize>()
    }
    let sizes: Vec<usize> = sampled(any::<Tree>(), 3, 200).iter().map(size).collect();
    let mean = sizes.iter().sum::<usize>() as f64 / sizes.len() as f64;
    assert!(mean < 100.0, "{mean}");
    assert!(sizes.iter().any(|size| *size > 8), "{sizes:?}");
}

#[test]
fn an_enum_with_no_way_to_end_is_refused_once_too_deep() {
    let ones = ["0/1"; 10].join(" ");
    let refused = catch_unwind(AssertUnwindSafe(|| replayed(any::<Endless>(), &ones)));
    let message = *refused.unwrap_err().downcast::<String>().unwrap();
    assert_eq!(
        message,
        "proptastic: any::<Endless>() can't end a draw, because each variant of Endless holds a \
         type being drawn: add one that doesn't"
    );
}

#[test]
fn with_gives_a_field_its_own_domain_at_any_depth() {
    let orders = any::<Order>().with(Line::QUANTITY, 5..=6_u32);
    for order in sampled(orders, 11, 100) {
        let lines = order.lines.iter().chain(order.first.as_deref());
        assert!(lines.map(|line| line.quantity).all(|q| q == 5 || q == 6));
    }
    // Given twice, the last wins; a field of the type itself, by its place.
    let pairs = any::<Pair>()
        .with(Pair::_0, 1..=1_u8)
        .with(Pair::_0, 2..=2_u8);
    assert!(sampled(pairs.clone(), 1, 20).iter().all(|pair| pair.0 == 2));
    // Its domain draws in the field's span.
    assert_eq!(
        spanned(pairs, "0/0 0/65535"),
        (Pair(2, 0), "record[0,2){field[0,1) field[1,2)}".to_string())
    );
    // The other fields draw by their type.
    let lines = any::<Line>().with(Line::QUANTITY, 7..=7_u32);
    assert_eq!(
        replayed(lines, "1/3 0/0").0,
        Line {
            side: Side::Sell,
            quantity: 7
        }
    );
}

#[test]
fn with_refuses_a_field_the_type_never_holds() {
    let refused = catch_unwind(|| any::<Order>().with(Pair::_1, 1..=1_i16));
    let message = *refused.err().unwrap().downcast::<String>().unwrap();
    assert_eq!(
        message,
        "proptastic: Pair::_1 is never drawn, because Order holds no Pair"
    );
}

#[test]
fn a_field_token_says_its_name() {
    let token = Line::QUANTITY;
    let copied = token;
    assert_eq!(
        format!("{:?} {copied:?}", token.clone()),
        "Line::QUANTITY Line::QUANTITY"
    );
    assert_eq!((Pair::_0.index, Pair::_1.index), (0, 1));
    let made: Field<Line, u32> = Field::new(3, "Line::MADE");
    assert_eq!(
        (made.index, format!("{made:?}")),
        (3, "Line::MADE".to_string())
    );
}

#[test]
fn a_type_s_name_drops_its_paths() {
    assert_eq!(short("alloc::vec::Vec<shop::Line>"), "Vec<Line>");
    assert_eq!(
        short("std::collections::HashMap<u8, a::b::C>"),
        "HashMap<u8, C>"
    );
    assert_eq!(short("(u8, [x::Y; 2])"), "(u8, [Y; 2])");
    assert_eq!(short("a:b"), "a:b");
    assert_eq!(short("my_shop::Line_2"), "Line_2");
}

#[test]
fn a_hand_written_arbitrary_holds_nothing_unless_it_says() {
    struct Cents(u64);
    impl Arbitrary for Cents {
        fn arbitrary(source: &mut Source, _by_type: &ByType<'_>) -> Self {
            Cents(source.draw(0..=9_u64))
        }
    }
    let mut parts = Parts::default();
    parts.holds::<Option<Cents>>();
    assert!(parts.reached(TypeId::of::<Cents>()));
    let mut parts = Parts::default();
    parts.holds::<(Result<Pair, Marker>, [Side; 2])>();
    let reached = [
        TypeId::of::<Pair>(),
        TypeId::of::<Marker>(),
        TypeId::of::<Side>(),
    ];
    assert!(reached.iter().all(|id| parts.reached(*id)));
    assert!(!parts.reached(TypeId::of::<u64>()));
    assert_eq!(replayed(any::<Cents>(), "4/9").0.0, 4);
}

#[test]
fn a_derived_value_writes_itself_as_source() {
    let (order, _) = replayed(
        any::<Order>(),
        "1/1 0/3 3/4294967295 0/1 1/1 1/3 0/4294967295",
    );
    assert_eq!(
        order.source_form().unwrap().flat(),
        "Order { lines: vec![Line { side: Side::Buy, quantity: 3_u32 }], \
         first: Some(Box::new(Line { side: Side::Sell, quantity: 0_u32 })) }"
    );
}

#[cfg(feature = "num-bigint")]
#[test]
fn a_big_integer_draws_as_its_word() {
    draws_as::<num_bigint::BigInt>(crate::big_integers());
}
