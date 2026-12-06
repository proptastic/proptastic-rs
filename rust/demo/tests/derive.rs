//! The derive on every shape it takes: named, tuple and unit structs,
//! enums of each variant kind, and more than six fields.

use proptastic::*;

#[derive(Debug, Clone, PartialEq, Arbitrary)]
struct Wide {
    a: u8,
    b: u8,
    c: u8,
    d: u8,
    e: u8,
    f: u8,
    g: bool,
}

#[derive(Debug, Clone, PartialEq, Arbitrary)]
struct Pair(u8, String);

#[derive(Debug, Clone, PartialEq, Arbitrary)]
struct Nothing;

#[derive(Debug, Clone, PartialEq, Arbitrary)]
enum Shape {
    Dot,
    Circle(u8),
    Rect { w: u8, h: u8 },
}

#[test]
fn every_shape_draws_and_round_trips_through_its_source_form() {
    for_all((
        any::<Wide>(),
        any::<Pair>(),
        any::<Nothing>(),
        any::<Shape>(),
    ))
    .check(|(wide, pair, nothing, shape)| {
        assert!(wide.source_form().unwrap().starts_with("Wide { a: "));
        assert!(pair.source_form().unwrap().starts_with("Pair("));
        assert_eq!(nothing.source_form().unwrap(), "Nothing");
        let form = shape.source_form().unwrap();
        assert!(form.starts_with("Shape::"), "{form}");
    });
}

#[test]
#[should_panic(expected = ".example(Shape::Rect { w: 0, h: 0 })")]
fn the_simplest_variant_comes_first_and_fields_shrink() {
    for_all(any::<Shape>()).check(|shape| assert!(!matches!(shape, Shape::Rect { .. })));
}

#[test]
#[should_panic(expected = ".example(Wide { a: 0, b: 0, c: 0, d: 0, e: 0, f: 0, g: true })")]
fn the_seventh_field_shrinks_through_the_nested_tuple() {
    for_all(any::<Wide>()).check(|wide| assert!(!wide.g));
}
