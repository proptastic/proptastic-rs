use super::*;
use crate::{Source, integers, lists, maps, sets, strings};

/// A row of one value of each size in `sizes`.
fn row(sizes: impl IntoIterator<Item = usize>) -> BTreeMap<usize, u64> {
    let mut row = BTreeMap::new();
    for size in sizes {
        *row.entry(size).or_default() += 1;
    }
    row
}

fn drawn(draw: usize, itself: bool, kind: Kind, size: usize) -> Drawn {
    Drawn {
        draw,
        itself,
        kind,
        size,
    }
}

#[test]
fn a_percentile_is_the_least_size_with_that_share_at_or_below() {
    let one_to_ten = row(1..=10);
    assert_eq!(at(&one_to_ten, 50), 5);
    assert_eq!(at(&one_to_ten, 90), 9);
    assert_eq!(at(&one_to_ten, 99), 10);
    assert_eq!(at(&row([0, 0, 0]), 99), 0);
    assert_eq!(at(&row([7]), 1), 7);
    assert_eq!(at(&row([2, 4]), 50), 2);
    assert_eq!(at(&row([2, 4]), 51), 4);
    assert_eq!(at(&BTreeMap::new(), 50), 0);
}

#[test]
fn each_sized_draw_and_the_sized_values_inside_it_have_a_row() {
    let mut sizes = Sizes::default();
    assert!(sizes.is_empty());
    sizes.add(
        &[
            drawn(0, false, Kind::String, 4),
            drawn(0, false, Kind::String, 6),
            drawn(0, true, Kind::List, 2),
            drawn(1, true, Kind::String, 1),
        ],
        2,
    );
    sizes.add(&[drawn(0, false, Kind::Set, 3)], 2);
    assert!(!sizes.is_empty());
    let rows = sizes.rows();
    let labels: Vec<&str> = rows.iter().map(|(label, _)| label.as_str()).collect();
    assert_eq!(
        labels,
        [
            "value 1 of 2",
            "strings in value 1 of 2",
            "sets in value 1 of 2",
            "value 2 of 2"
        ]
    );
    let percentiles = |p50, p90, p99| Percentiles { p50, p90, p99 };
    assert_eq!(rows[0].1, percentiles(2, 2, 2));
    assert_eq!(rows[1].1, percentiles(4, 6, 6));
}

#[test]
fn one_draw_is_the_value() {
    let mut sizes = Sizes::default();
    sizes.add(&[drawn(0, true, Kind::Map, 1)], 1);
    sizes.add(&[drawn(0, false, Kind::List, 0)], 1);
    sizes.add(&[drawn(0, false, Kind::Map, 2)], 1);
    sizes.add(&[drawn(0, false, Kind::Bytes, 2)], 1);
    let labels: Vec<String> = sizes.rows().into_iter().map(|(label, _)| label).collect();
    assert_eq!(
        labels,
        [
            "the value",
            "lists in the value",
            "maps in the value",
            "byte strings in the value"
        ]
    );
}

#[test]
fn the_table_lines_up_under_the_classify_one() {
    let mut sizes = Sizes::default();
    let strings = (0..100).map(|size| drawn(0, false, Kind::String, size));
    let mut values: Vec<Drawn> = strings.collect();
    values.push(drawn(0, true, Kind::List, 1_500));
    sizes.add(&values, 1);
    assert_eq!(
        sizes.table(),
        "  sizes                     p50   p90   p99\n  \
         the value               1,500 1,500 1,500\n  \
         strings in the value       49    89    98"
    );
    let mut short = Sizes::default();
    short.add(&[drawn(0, true, Kind::List, 3)], 2);
    assert_eq!(
        short.table(),
        "  sizes             p50   p90   p99\n  value 1 of 2        3     3     3"
    );
}

#[test]
fn an_event_records_each_row_and_none_without_sizes() {
    assert_eq!(Sizes::default().recorded(), None);
    let mut sizes = Sizes::default();
    sizes.add(&[drawn(0, true, Kind::List, 4)], 1);
    let recorded = sizes.recorded().unwrap();
    let row = events::Sizes {
        p50: 4,
        p90: 4,
        p99: 4,
    };
    assert_eq!(recorded, BTreeMap::from([("the value".to_string(), row)]));
}

#[test]
fn a_sized_value_s_depth_says_whether_it_is_the_draw_itself() {
    let mut drawing = Drawing::default();
    let outer = drawing.sizing();
    let inner = drawing.sizing();
    drawing.sized(inner, Kind::String, 3);
    let next = drawing.sizing();
    drawing.sized(next, Kind::String, 5);
    drawing.sized(outer, Kind::List, 2);
    drawing.drawing(1);
    let other = drawing.sizing();
    drawing.sized(other, Kind::Set, 0);
    assert_eq!(
        drawing.drawn(),
        [
            drawn(0, false, Kind::String, 3),
            drawn(0, false, Kind::String, 5),
            drawn(0, true, Kind::List, 2),
            drawn(1, true, Kind::Set, 0),
        ]
    );
}

#[test]
fn a_new_draw_starts_outside_every_sized_value() {
    let mut drawing = Drawing::default();
    let _rejected = drawing.sizing();
    drawing.drawing(2);
    let depth = drawing.sizing();
    drawing.sized(depth, Kind::List, 1);
    assert_eq!(drawing.drawn(), [drawn(2, true, Kind::List, 1)]);
}

#[test]
fn only_the_first_tuple_after_several_is_the_draws() {
    let mut drawing = Drawing::default();
    assert!(!drawing.parts_are_draws());
    drawing.several(true);
    assert!(drawing.parts_are_draws());
    assert!(!drawing.parts_are_draws());
    drawing.several(false);
    assert!(!drawing.parts_are_draws());
}

/// The sizes `source` drew of `domain`, as the property's draws when it's `several`.
fn sized<T>(domain: impl crate::IntoDomain<T>, several: bool) -> Vec<Drawn> {
    let mut source = Source::random(3);
    source.several(several);
    let _ = source.draw(domain);
    source.sizes().to_vec()
}

#[test]
fn each_sized_domain_says_its_size() {
    let list = sized(lists(integers::<u8>()).of_size(3), false);
    assert_eq!(list, [drawn(0, true, Kind::List, 3)]);
    let set = sized(sets(integers::<u8>()).of_size(2), false);
    assert_eq!(set, [drawn(0, true, Kind::Set, 2)]);
    let map = sized(maps(integers::<u8>(), integers::<u8>()).of_size(1), false);
    assert_eq!(map, [drawn(0, true, Kind::Map, 1)]);
    let string = sized(strings().from("é").of_length(4), false);
    assert_eq!(string, [drawn(0, true, Kind::String, 4)]);
}

#[test]
fn a_tuple_of_the_property_s_draws_counts_each_part_under_its_own() {
    let pair = (
        lists(strings().of_length(1)).of_size(1),
        strings().of_length(2),
    );
    assert_eq!(
        sized(pair.clone(), true),
        [
            drawn(0, false, Kind::String, 1),
            drawn(0, true, Kind::List, 1),
            drawn(1, true, Kind::String, 2),
        ]
    );
    let inside = sized(pair, false);
    assert!(inside.iter().all(|value| value.draw == 0), "{inside:?}");
}

#[test]
fn a_type_s_collections_say_their_sizes() {
    use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
    for (sizes, kind) in [
        (drawn_by::<HashSet<u8>>(), Kind::Set),
        (drawn_by::<BTreeSet<u8>>(), Kind::Set),
        (drawn_by::<HashMap<u8, u8>>(), Kind::Map),
        (drawn_by::<BTreeMap<u8, u8>>(), Kind::Map),
        (drawn_by::<Vec<u8>>(), Kind::List),
    ] {
        assert_eq!(sizes.len(), 1);
        assert_eq!(sizes[0].kind, kind);
        assert!(sizes[0].itself);
    }
}

/// The sizes `any::<T>()` drew.
fn drawn_by<T: crate::Arbitrary>() -> Vec<Drawn> {
    sized(crate::any::<T>(), false)
}
