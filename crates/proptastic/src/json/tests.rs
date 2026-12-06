use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::*;

/// `value` written, then as a protocol line.
fn line<T: Serialize + ?Sized>(value: &T) -> String {
    written(value).unwrap().line()
}

fn whole(digits: &str) -> Json {
    Json::Whole(digits.to_string())
}

fn text(text: &str) -> Json {
    Json::Text(text.to_string())
}

#[derive(Serialize)]
struct Order {
    held: i64,
    quantity: u32,
    limit: u128,
}

#[derive(Serialize)]
enum Step {
    Close,
    Deposit { amount: i64 },
    Withdraw(u8),
    Move(u8, u8),
}

#[derive(Serialize)]
struct Unit;

#[derive(Serialize)]
struct Wrapped(i8);

#[derive(Serialize)]
struct Pair(i16, bool);

#[derive(Serialize, Deserialize, Debug, PartialEq)]
struct Desk {
    #[serde(with = "crate::json::set")]
    traders: BTreeSet<String>,
}

/// Bytes as serde's `serialize_bytes` writes them.
struct Bytes(&'static [u8]);

impl Serialize for Bytes {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_bytes(self.0)
    }
}

#[test]
fn every_integer_is_an_exact_whole_number() {
    assert_eq!(line(&-5_i8), "-5");
    assert_eq!(line(&-300_i16), "-300");
    assert_eq!(line(&-70_000_i32), "-70000");
    assert_eq!(line(&i64::MIN), "-9223372036854775808");
    assert_eq!(line(&i128::MIN), "-170141183460469231731687303715884105728");
    assert_eq!(line(&200_u8), "200");
    assert_eq!(line(&60_000_u16), "60000");
    assert_eq!(line(&4_000_000_000_u32), "4000000000");
    assert_eq!(line(&u64::MAX), "18446744073709551615");
    assert_eq!(line(&u128::MAX), "340282366920938463463374607431768211455");
}

#[test]
fn floating_point_is_written_so_it_reads_back_as_floating_point() {
    assert_eq!(line(&1.5_f64), "1.5");
    assert_eq!(line(&1.0_f64), "1.0");
    assert_eq!(line(&0.5_f32), "0.5");
    assert_eq!(line(&1e300_f64), "1e300");
    assert_eq!(line(&f64::NAN), "NaN");
    assert_eq!(line(&f64::INFINITY), "Infinity");
    assert_eq!(line(&f64::NEG_INFINITY), "-Infinity");
    assert_eq!(written(&0.5_f32).unwrap(), Json::Float(0.5));
}

#[test]
fn scalars_are_written_as_json_writes_them() {
    assert_eq!(line(&true), "true");
    assert_eq!(line(&false), "false");
    assert_eq!(line(&'x'), "\"x\"");
    assert_eq!(line("tea"), "\"tea\"");
    assert_eq!(line(&()), "null");
    assert_eq!(line(&Unit), "null");
    assert_eq!(line(&None::<u8>), "null");
    assert_eq!(line(&Some(3_u8)), "3");
}

#[test]
fn a_struct_is_an_object_of_its_fields_in_order() {
    let order = Order {
        held: 0,
        quantity: 1,
        limit: 1,
    };
    assert_eq!(line(&order), r#"{"held":0,"quantity":1,"limit":1}"#);
    assert_eq!(line(&Wrapped(-1)), "-1");
    assert_eq!(line(&Pair(2, true)), "[2,true]");
}

#[test]
fn a_variant_is_its_name_or_tagged_with_it() {
    assert_eq!(line(&Step::Close), r#""Close""#);
    assert_eq!(
        line(&Step::Deposit { amount: 5 }),
        r#"{"Deposit":{"amount":5}}"#
    );
    assert_eq!(line(&Step::Withdraw(3)), r#"{"Withdraw":3}"#);
    assert_eq!(line(&Step::Move(1, 2)), r#"{"Move":[1,2]}"#);
}

#[test]
fn lists_tuples_and_bytes_are_arrays_in_order() {
    assert_eq!(line(&vec![3, 1, 2]), "[3,1,2]");
    assert_eq!(line(&(1_u8, "a", false)), r#"[1,"a",false]"#);
    assert_eq!(line(&[0_u8; 0]), "[]");
    assert_eq!(
        written(&Bytes(b"hi")).unwrap(),
        Json::Array(vec![whole("104"), whole("105")])
    );
}

#[derive(Serialize, PartialEq, Eq, PartialOrd, Ord)]
enum Side {
    Buy,
}

#[test]
fn a_map_is_an_object_its_keys_as_strings() {
    let map: BTreeMap<i32, &str> = [(10, "ten"), (-2, "minus two")].into();
    assert_eq!(line(&map), r#"{"-2":"minus two","10":"ten"}"#);
    let named: BTreeMap<&str, bool> = [("open", true)].into();
    assert_eq!(line(&named), r#"{"open":true}"#);
    let sides: BTreeMap<Side, u8> = [(Side::Buy, 1)].into();
    assert_eq!(line(&sides), r#"{"Buy":1}"#);
}

#[derive(Serialize, PartialEq, Eq, PartialOrd, Ord)]
struct Id(u8);

/// A map of one entry, `key` to 0, as a protocol line.
fn keyed<K: Serialize + Ord>(key: K) -> String {
    line(&BTreeMap::from([(key, 0)]))
}

#[test]
fn every_whole_key_and_a_char_or_a_boolean_is_written_as_its_text() {
    assert_eq!(keyed(-1_i8), r#"{"-1":0}"#);
    assert_eq!(keyed(-2_i16), r#"{"-2":0}"#);
    assert_eq!(keyed(-3_i64), r#"{"-3":0}"#);
    assert_eq!(
        keyed(i128::MIN),
        r#"{"-170141183460469231731687303715884105728":0}"#
    );
    assert_eq!(keyed(4_u8), r#"{"4":0}"#);
    assert_eq!(keyed(5_u16), r#"{"5":0}"#);
    assert_eq!(keyed(6_u32), r#"{"6":0}"#);
    assert_eq!(keyed(7_u64), r#"{"7":0}"#);
    assert_eq!(
        keyed(u128::MAX),
        r#"{"340282366920938463463374607431768211455":0}"#
    );
    assert_eq!(keyed('k'), r#"{"k":0}"#);
    assert_eq!(keyed(true), r#"{"true":0}"#);
    assert_eq!(keyed(String::from("s")), r#"{"s":0}"#);
    assert_eq!(keyed(Id(9)), r#"{"9":0}"#);
}

#[derive(Serialize)]
struct Point {
    x: u8,
}

#[derive(Serialize)]
struct Marker;

#[derive(Serialize)]
struct Two(u8, u8);

#[derive(Serialize)]
enum Shape {
    Square(u8),
    Pair(u8, u8),
    Box { side: u8 },
}

/// A map of one entry with `key`, which serde's own maps can't hold.
struct One<K>(K);

impl<K: Serialize> Serialize for One<K> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut map = serializer.serialize_map(Some(1))?;
        map.serialize_entry(&self.0, &0)?;
        map.end()
    }
}

fn refused<K: Serialize>(key: K) -> String {
    written(&One(key)).unwrap_err()
}

fn not_a_key(what: &str) -> String {
    format!("a map's key is written as a string, a number or an enum's name, not {what}")
}

#[test]
fn a_key_no_edition_writes_the_same_way_is_refused() {
    assert_eq!(refused(1.5_f64), not_a_key("a floating point number"));
    assert_eq!(refused(1.5_f32), not_a_key("a floating point number"));
    assert_eq!(refused(Bytes(b"k")), not_a_key("bytes"));
    assert_eq!(refused(None::<u8>), not_a_key("None"));
    assert_eq!(refused(Some(1)), not_a_key("an Option"));
    assert_eq!(refused(()), not_a_key("()"));
    assert_eq!(refused(Marker), not_a_key("Marker"));
    assert_eq!(refused(Shape::Square(1)), not_a_key("Square"));
    assert_eq!(refused(vec![1]), not_a_key("a list"));
    assert_eq!(refused((1, 2)), not_a_key("a tuple"));
    assert_eq!(refused(Two(1, 2)), not_a_key("Two"));
    assert_eq!(refused(Shape::Pair(1, 2)), not_a_key("Pair"));
    assert_eq!(refused(BTreeMap::from([(1, 2)])), not_a_key("a map"));
    assert_eq!(refused(Point { x: 1 }), not_a_key("Point"));
    assert_eq!(refused(Shape::Box { side: 1 }), not_a_key("Box"));
}

/// A value whose `Serialize` fails.
struct Broken;

impl Serialize for Broken {
    fn serialize<S: Serializer>(&self, _: S) -> Result<S::Ok, S::Error> {
        Err(serde::ser::Error::custom("no JSON for this"))
    }
}

/// A variant that holds a value, one way or another.
#[derive(Serialize)]
enum Holding<T> {
    Some(T),
    Field { inside: T },
}

#[test]
fn what_a_value_s_serialize_says_is_why_it_isn_t_written() {
    assert_eq!(written(&Broken).unwrap_err(), "no JSON for this");
    assert_eq!(written(&vec![Broken]).unwrap_err(), "no JSON for this");
    assert_eq!(written(&Some(Broken)).unwrap_err(), "no JSON for this");
    assert_eq!(written(&Set(Broken)).unwrap_err(), "no JSON for this");
    assert_eq!(written(&One(Broken)).unwrap_err(), "no JSON for this");
    let valued = BTreeMap::from([("key", Broken)]);
    assert_eq!(written(&valued).unwrap_err(), "no JSON for this");
    assert_eq!(
        written(&Holding::Some(Broken)).unwrap_err(),
        "no JSON for this"
    );
    let fielded = Holding::Field { inside: Broken };
    assert_eq!(written(&fielded).unwrap_err(), "no JSON for this");
    let refused: write::Refused = serde::ser::Error::custom("why");
    assert_eq!(refused.to_string(), "why");
}

#[test]
fn a_marked_set_is_a_set_and_any_other_collection_an_array() {
    let traders: BTreeSet<String> = ["bob".into(), "alice".into()].into();
    let desk = Desk {
        traders: traders.clone(),
    };
    let set = Json::Set(vec![text("alice"), text("bob")]);
    assert_eq!(
        written(&desk).unwrap(),
        Json::Object(vec![("traders".into(), set.clone())])
    );
    assert_eq!(written(&Set(traders.clone())).unwrap(), set);
    assert_eq!(
        written(&traders).unwrap(),
        Json::Array(vec![text("alice"), text("bob")])
    );
    assert_eq!(line(&desk), r#"{"traders":["alice","bob"]}"#);
}

#[test]
fn a_newtype_that_isn_t_the_set_marker_is_what_it_holds() {
    #[derive(Serialize)]
    struct Holders(Vec<u8>);
    assert_eq!(
        written(&Holders(vec![1])).unwrap(),
        Json::Array(vec![whole("1")])
    );
    assert_eq!(written(&Set(7_u8)).unwrap(), whole("7"));
}

#[test]
fn another_serializer_writes_a_marked_set_as_it_writes_it_unmarked() {
    let desk = Desk {
        traders: ["alice".to_string()].into(),
    };
    assert_eq!(
        serde_json::to_string(&desk).unwrap(),
        r#"{"traders":["alice"]}"#
    );
    assert_eq!(serde_json::to_string(&Set(vec![1, 2])).unwrap(), "[1,2]");
    let read: Desk = serde_json::from_str(r#"{"traders":["bob"]}"#).unwrap();
    let bob = Desk {
        traders: ["bob".to_string()].into(),
    };
    assert_eq!(read, bob);
    let set: Set<Vec<u8>> = serde_json::from_str("[3]").unwrap();
    assert_eq!(set, Set(vec![3]));
}

#[test]
fn a_line_reads_whole_numbers_exactly_at_any_size() {
    let huge = "123456789012345678901234567890123456789012345678901234567890";
    assert_eq!(read(huge).unwrap(), whole(huge));
    assert_eq!(read("-0").unwrap(), whole("0"));
    assert_eq!(read("007").unwrap(), whole("7"));
    assert_eq!(read("-007").unwrap(), whole("-7"));
    assert_eq!(read("000").unwrap(), whole("0"));
    assert_eq!(read("1.5").unwrap(), Json::Float(1.5));
    assert_eq!(read("-2e3").unwrap(), Json::Float(-2000.0));
    assert_eq!(read("+4").unwrap(), Json::Float(4.0));
}

#[test]
fn a_line_reads_every_kind_of_value() {
    let line = r#" {"a": [1, true, false, null, "x"], "b": {}, "c": [], "d": -1.25} "#;
    let read = read(line).unwrap();
    let a = Json::Array(vec![
        whole("1"),
        Json::Bool(true),
        Json::Bool(false),
        Json::Null,
        text("x"),
    ]);
    let expected = Json::Object(vec![
        ("a".into(), a),
        ("b".into(), Json::Object(Vec::new())),
        ("c".into(), Json::Array(Vec::new())),
        ("d".into(), Json::Float(-1.25)),
    ]);
    assert_eq!(read, expected);
    assert_eq!(super::read("{ }").unwrap(), Json::Object(Vec::new()));
    let spaced = super::read(r#"{ "a" : 1 , "b" : [ 2 , 3 ] }"#).unwrap();
    assert_eq!(spaced, super::read(r#"{"a":1,"b":[2,3]}"#).unwrap());
    assert_eq!(super::read("[ ]").unwrap(), Json::Array(Vec::new()));
}

#[test]
fn a_line_reads_escapes_and_any_character() {
    assert_eq!(
        read(r#""a\"b\\c\/d\ne\tf\rg\bh\fi""#).unwrap(),
        text("a\"b\\c/d\ne\tf\rg\u{8}h\u{c}i")
    );
    assert_eq!(read(r#""\u00e9t\u00E9""#).unwrap(), text("été"));
    assert_eq!(read(r#""\ud83d\ude00!""#).unwrap(), text("😀!"));
    assert_eq!(read(r#""\ud83d""#).unwrap(), text("\u{fffd}"));
    assert_eq!(read(r#""\ud83dx""#).unwrap(), text("\u{fffd}x"));
    assert_eq!(read(r#""\ud83d\n""#).unwrap(), text("\u{fffd}\n"));
    assert_eq!(read("\"日本\"").unwrap(), text("日本"));
}

#[test]
fn a_line_that_isn_t_json_says_where() {
    let wrong = |line: &str| read(line).unwrap_err();
    assert_eq!(wrong(""), "not JSON: expected a value at 0 of ");
    assert_eq!(wrong("[1,"), "not JSON: expected a value at 3 of [1,");
    assert_eq!(wrong("[1 2]"), "not JSON: expected ']' at 3 of [1 2]");
    assert_eq!(
        wrong("{\"a\" 1}"),
        "not JSON: expected ':' at 5 of {\"a\" 1}"
    );
    assert_eq!(wrong("{\"a\":1"), "not JSON: expected '}' at 6 of {\"a\":1");
    assert_eq!(
        wrong("{\"a\":}"),
        "not JSON: expected a value at 5 of {\"a\":}"
    );
    assert_eq!(wrong("{1:2}"), "not JSON: expected '\"' at 1 of {1:2}");
    assert_eq!(wrong("\"open"), "not JSON: expected '\"' at 5 of \"open");
    assert_eq!(wrong("\"a\\"), "not JSON: expected an escape at 3 of \"a\\");
    assert_eq!(
        wrong(r#""\u12""#),
        r#"not JSON: expected four hex digits at 3 of "\u12""#
    );
    assert_eq!(wrong("tru"), "not JSON: expected true at 0 of tru");
    assert_eq!(wrong("fals"), "not JSON: expected false at 0 of fals");
    assert_eq!(wrong("nul"), "not JSON: expected null at 0 of nul");
    assert_eq!(
        wrong("1 2"),
        "not JSON: expected the end of the line at 2 of 1 2"
    );
    assert_eq!(wrong("-"), "not JSON: expected a value at 1 of -");
}

#[test]
fn a_value_is_written_compactly_on_the_line_and_spaced_for_people() {
    let value = Json::Object(vec![
        ("a".into(), Json::Set(vec![whole("1"), whole("2")])),
        ("b".into(), text("x")),
    ]);
    assert_eq!(value.line(), r#"{"a":[1,2],"b":"x"}"#);
    assert_eq!(value.shown(), r#"{"a": [1, 2], "b": "x"}"#);
    assert_eq!(Json::Array(Vec::new()).shown(), "[]");
    assert_eq!(Json::Object(Vec::new()).shown(), "{}");
}

#[test]
fn a_string_escapes_what_a_reader_couldn_t_see() {
    assert_eq!(text("a\"b\\c\nd\re\tf").line(), r#""a\"b\\c\nd\re\tf""#);
    assert_eq!(text("\u{0}\u{202e}é").line(), "\"\\u0000\\u202eé\"");
    assert_eq!(text("\u{e0001}").line(), r#""\udb40\udc01""#);
    let round = "tab\there \u{202e} \"quoted\" 😀";
    assert_eq!(read(&text(round).line()).unwrap(), text(round));
}

#[test]
fn a_member_and_a_value_s_text_and_items() {
    let object = read(r#"{"a":1,"b":"two","a":3}"#).unwrap();
    assert_eq!(object.get("a"), Some(&whole("3")));
    assert_eq!(object.get("b").map(Json::text), Some("two".to_string()));
    assert_eq!(object.get("c"), None);
    assert_eq!(whole("1").get("a"), None);
    assert_eq!(whole("1").text(), "1");
    assert_eq!(read("[1,2]").unwrap().items(), &[whole("1"), whole("2")]);
    assert_eq!(Json::Set(vec![Json::Null]).items(), &[Json::Null]);
    assert!(text("x").items().is_empty());
}

fn same_line(model: &str, code: &Json) -> bool {
    same(&read(model).unwrap(), code)
}

#[test]
fn an_answer_is_the_same_when_its_json_is() {
    let one_two = Json::Array(vec![whole("1"), whole("2")]);
    assert!(same_line("5", &whole("5")));
    assert!(!same_line("5", &whole("6")));
    assert!(!same_line("5", &Json::Float(5.0)));
    assert!(same_line("5.0", &Json::Float(5.0)));
    assert!(!same_line("5.5", &Json::Float(5.0)));
    assert!(same_line("true", &Json::Bool(true)));
    assert!(same_line("null", &Json::Null));
    assert!(!same_line("null", &Json::Bool(false)));
    assert!(same_line("[1,2]", &one_two));
    assert!(!same_line("[2,1]", &one_two));
    assert!(!same_line("[1]", &one_two));
    assert!(!same_line("[1,2,3]", &one_two));
    assert!(!same_line("{}", &one_two));
}

#[test]
fn floating_point_answers_are_the_same_as_java_s_doubles_are() {
    assert!(same(&Json::Float(f64::NAN), &Json::Float(f64::NAN)));
    let other_nan = f64::from_bits(f64::NAN.to_bits() | 1);
    assert!(same(&Json::Float(other_nan), &Json::Float(f64::NAN)));
    assert!(!same(&Json::Float(f64::NAN), &Json::Float(1.0)));
    assert!(!same(&Json::Float(1.0), &Json::Float(f64::NAN)));
    assert!(!same(&Json::Float(0.0), &Json::Float(-0.0)));
    assert!(same(&Json::Float(-0.0), &Json::Float(-0.0)));
}

#[test]
fn a_set_is_the_same_members_in_any_order_each_once() {
    let code = Json::Set(vec![whole("1"), whole("2")]);
    assert!(same_line("[2,1]", &code));
    assert!(same_line("[1,2,1]", &code));
    assert!(!same_line("[1]", &code));
    assert!(!same_line("[1,2,3]", &code));
    assert!(!same_line("{}", &code));
    assert!(same(&Json::Set(vec![whole("2"), whole("1")]), &code));
    let nested = Json::Object(vec![("s".into(), code)]);
    assert!(same_line(r#"{"s":[2,1]}"#, &nested));
}

#[test]
fn an_object_is_the_same_members_in_any_order() {
    let code = Json::Object(vec![("a".into(), whole("1")), ("b".into(), whole("2"))]);
    assert!(same_line(r#"{"b":2,"a":1}"#, &code));
    assert!(same_line(r#"{"a":1,"b":2,"a":1}"#, &code));
    assert!(!same_line(r#"{"a":1}"#, &code));
    assert!(!same_line(r#"{"a":1,"b":3}"#, &code));
    assert!(!same_line(r#"{"a":1,"b":2,"c":3}"#, &code));
    assert!(!same_line(r#"{"a":1,"c":2}"#, &code));
    assert!(!same_line("[1,2]", &code));
}

#[test]
fn leaving_tags_out_ends_with_the_value_it_was_written_for() {
    #[derive(Serialize)]
    enum Held {
        Some(u8),
    }
    assert_eq!(untagged(&Held::Some(1)).unwrap(), Json::Whole("1".into()));
    assert_eq!(
        written(&Held::Some(1)).unwrap(),
        Json::Object(vec![("Some".into(), Json::Whole("1".into()))])
    );
}
