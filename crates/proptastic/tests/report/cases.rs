//! The cases `report.rs` runs in child processes, each a property that fails: kept in a file of
//! their own, so the lines their failures name move only when a case does.

use proptastic::{
    Domain, SourceForm, booleans, domain, doubles, elements, for_all, integers, lists, maps,
};

/// This file, as the failures name it.
pub const FILE: &str = file!();

/// A point, written as a tuple struct, whose source doesn't name its fields.
#[derive(Debug, Clone, SourceForm)]
struct Point(i64, i64);

#[derive(Debug, Clone, SourceForm)]
enum Side {
    Buy,
    Sell,
}

/// An order, a struct literal whose source names its fields.
#[derive(Debug, SourceForm)]
struct Order {
    at: Point,
    side: Side,
}

/// A value with no source form, shown by its `Debug`.
#[derive(Debug)]
struct Opaque(u8);

impl SourceForm for Opaque {}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn one_draw() {
    for_all(integers::<i32>())
        .seed(0x5eed)
        .check(|n| assert!(n.unsigned_abs() < 1_000, "{n} is too big"));
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn several_draws() {
    for_all((lists(integers::<u8>()), booleans()))
        .seed(0x5eed)
        .check(|(bytes, set)| assert!(bytes.len() < 2 || !set, "long and set"));
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn a_struct_and_a_tuple_struct() {
    let orders = domain(|source| Order {
        at: Point(source.draw(integers()), source.draw(integers())),
        side: source.draw(elements([Side::Buy, Side::Sell])),
    });
    for_all(orders)
        .seed(0x5eed)
        .check(|order| assert!(matches!(order.side, Side::Sell), "{order:?}"));
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn no_source_form() {
    for_all(integers::<u8>().map(Opaque))
        .seed(0x5eed)
        .check(|Opaque(n)| assert!(n > 200, "small"));
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn too_wide() {
    for_all(lists(integers::<i64>()))
        .seed(0x5eed)
        .check(|longs| assert!(longs.len() < 4, "{} longs", longs.len()));
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn narrow() {
    for_all((integers::<u32>(), integers::<u32>()))
        .seed(0x5eed)
        .check(|(a, b)| assert!(a.checked_add(b).is_some(), "overflow"));
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn pinned_example() {
    for_all(integers::<u8>())
        .example(3)
        .example(4)
        .via("issue 12")
        .tries(0)
        .check(|n| assert_ne!(n, 4, "four"));
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn returned_err() {
    for_all(integers::<u8>())
        .seed(0x5eed)
        .check(|n| if n < 10 { Ok(()) } else { Err(n) });
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn escaped() {
    for_all(elements(["right-to-left \u{202e} mark".to_string()]))
        .seed(0x5eed)
        .check(|text| assert!(text.is_ascii(), "not ascii"));
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn map_in_order() {
    for_all(maps(integers::<u8>(), booleans()))
        .seed(0x5eed)
        .check(|map| assert!(map.len() < 3, "{} entries", map.len()));
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn thousands() {
    let mut calls = 0;
    for_all(integers::<u8>())
        .seed(0x5eed)
        .tries(2_000)
        .check(|_| {
            calls += 1;
            assert!(calls < 1_234, "call {calls}");
        });
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn infinite_double() {
    for_all(doubles::<f64>())
        .seed(0x5eed)
        .check(|x| assert!(!x.is_infinite(), "the double is infinite"));
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn special_double() {
    for_all(doubles::<f64>())
        .seed(0x5eed)
        .check(|x| assert!(x.is_finite(), "{x} isn't finite"));
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn bytes_long() {
    // Named in full, so an import doesn't move the lines the cases above name.
    for_all(proptastic::strings())
        .seed(0x5eed)
        .check(|text| assert!(text.len() <= 5, "{} bytes", text.len()));
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn written_as() {
    // A value with no source form, written as its domain says: pinned as that, shown as before.
    let opaque = integers::<u8>()
        .map(Opaque)
        .written_as(|opaque| format!("Opaque::parse(\"{}\")", opaque.0));
    for_all(opaque)
        .seed(0x5eed)
        .check(|Opaque(n)| assert!(n > 200, "small"));
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn byte_string() {
    // Named in full, so an import doesn't move the lines the cases above name.
    for_all(proptastic::bytes())
        .seed(0x5eed)
        .check(|data| assert!(data.len() < 3, "{} bytes", data.len()));
}
