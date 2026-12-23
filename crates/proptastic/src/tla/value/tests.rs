use serde::Serialize;

use super::*;
use crate::json;

fn number(digits: &str) -> Value {
    Value::Number(digits.to_string())
}

fn text(text: &str) -> Value {
    Value::Text(text.to_string())
}

/// The code's value, as serde writes it without a sum type's tag.
fn code<T: Serialize>(value: &T) -> Value {
    Value::of(&json::untagged(value).unwrap())
}

fn state(variables: &[(&str, Value)]) -> State {
    variables
        .iter()
        .map(|(name, value)| ((*name).to_string(), value.clone()))
        .collect()
}

#[test]
fn tlc_s_values_are_read_as_data() {
    assert_eq!(read("-3").unwrap(), number("-3"));
    assert_eq!(read(" TRUE ").unwrap(), Value::Bool(true));
    assert_eq!(read("FALSE").unwrap(), Value::Bool(false));
    assert_eq!(read("A").unwrap(), text("A"));
    assert_eq!(read("a-b_1").unwrap(), text("a-b_1"));
    assert_eq!(read(r#""say \"hi\"""#).unwrap(), text("say \"hi\""));
    assert_eq!(
        read(r#"<<"Reserve", A>>"#).unwrap(),
        Value::Seq(vec![text("Reserve"), text("A")])
    );
    assert_eq!(read("<< >>").unwrap(), Value::Seq(Vec::new()));
    assert_eq!(read("{}").unwrap(), Value::Set(Vec::new()));
    assert_eq!(
        read("{1, 2}").unwrap(),
        Value::Set(vec![number("1"), number("2")])
    );
    assert_eq!(read("(3)").unwrap(), number("3"));
}

#[test]
fn a_function_and_a_record_are_their_keys_text_sorted() {
    let function = read(r#"(B :> "new" @@ A :> "done" @@ 2 :> TRUE)"#).unwrap();
    assert_eq!(
        function,
        Value::Map(vec![
            ("2".into(), Value::Bool(true)),
            ("A".into(), text("done")),
            ("B".into(), text("new")),
        ])
    );
    let record = read("[b |-> 1, a |-> <<>>]").unwrap();
    assert_eq!(
        record,
        Value::Map(vec![
            ("a".into(), Value::Seq(Vec::new())),
            ("b".into(), number("1")),
        ])
    );
    assert_eq!(read("[ ]").unwrap(), Value::Map(Vec::new()));
    let keyed = read("(<<1, 2>> :> 3)").unwrap();
    assert_eq!(keyed, Value::Map(vec![("[1, 2]".into(), number("3"))]));
    // A key given twice is the last.
    assert_eq!(
        Value::map([("a".into(), number("1")), ("a".into(), number("2"))]),
        Value::Map(vec![("a".into(), number("2"))])
    );
}

#[test]
fn what_isn_t_a_value_says_where() {
    assert_eq!(
        read("<<1 2>>").unwrap_err(),
        "not a TLA+ value: expected '>>' at 4 of <<1 2>>"
    );
    assert_eq!(
        read("1 2").unwrap_err(),
        "not a TLA+ value: expected the end at 2 of 1 2"
    );
    assert_eq!(
        read("").unwrap_err(),
        "not a TLA+ value: expected a value at 0 of "
    );
    assert_eq!(
        read("\"open").unwrap_err(),
        "not a TLA+ value: expected '\"' at 5 of \"open"
    );
    assert_eq!(
        read("[a = 1]").unwrap_err(),
        "not a TLA+ value: expected '|->' at 3 of [a = 1]"
    );
    assert_eq!(
        read("(a :> 1 b)").unwrap_err(),
        "not a TLA+ value: expected ')' at 8 of (a :> 1 b)"
    );
    assert_eq!(
        read("[a |-> 1 b]").unwrap_err(),
        "not a TLA+ value: expected ']' at 9 of [a |-> 1 b]"
    );
    assert!(read("{1").is_err());
    assert!(read("\"a\\").is_err());
}

#[test]
fn the_code_s_values_are_serde_s() {
    #[derive(Serialize)]
    enum Status {
        New,
        Held(u8),
    }
    assert_eq!(code(&7_u64), number("7"));
    assert_eq!(code(&"approved"), text("approved"));
    assert_eq!(code(&true), Value::Bool(true));
    assert_eq!(code(&Status::New), text("New"));
    // Without a sum type's tag.
    assert_eq!(code(&Status::Held(3)), number("3"));
    assert_eq!(code(&vec![1_u8]), Value::Seq(vec![number("1")]));
    assert_eq!(code(&json::Set(vec![1_u8])), Value::Set(vec![number("1")]));
    let map = std::collections::HashMap::from([("b", 2_u8), ("a", 1_u8)]);
    assert_eq!(
        code(&map),
        Value::Map(vec![("a".into(), number("1")), ("b".into(), number("2"))])
    );
    assert_eq!(code(&None::<u8>), Value::Other("null".into()));
    assert_eq!(code(&1.5_f64), Value::Other("1.5".into()));
}

#[test]
fn a_value_is_shown_plainly() {
    let shown = read(r#"[s |-> {1, 2}, t |-> <<"a", TRUE>>, u |-> (A :> B)]"#).unwrap();
    assert_eq!(shown.plainly(), "{s=[1, 2], t=[a, true], u={A=B}}");
    assert_eq!(Value::Other("null".into()).plainly(), "null");
    assert_eq!(
        variables(&state(&[("i", number("4")), ("s", text("x"))])),
        "i = 4, s = x"
    );
}

#[test]
fn a_spec_s_set_is_an_array_of_its_members_each_once_in_any_order() {
    let set = read("{1, 2}").unwrap();
    assert!(allows(&set, &code(&vec![2_u8, 1])));
    assert!(allows(&set, &code(&json::Set(vec![1_u8, 2]))));
    assert!(!allows(&set, &code(&vec![1_u8, 1])));
    assert!(!allows(&set, &code(&vec![1_u8, 1, 2])));
    assert!(!allows(&set, &code(&vec![1_u8, 3])));
    assert!(!allows(&set, &code(&vec![1_u8])));
    assert!(!allows(&set, &code(&1_u8)));
    // Both ways: every member the code gave is one of the spec's.
    let pair = read("{1, 1}").unwrap();
    assert!(!allows(&pair, &code(&vec![1_u8, 2])));
}

#[test]
fn a_sequence_is_an_array_in_order_and_a_function_an_object() {
    let sequence = read("<<1, 2>>").unwrap();
    assert!(allows(&sequence, &code(&vec![1_u8, 2])));
    assert!(!allows(&sequence, &code(&vec![2_u8, 1])));
    assert!(!allows(&sequence, &code(&vec![1_u8])));
    assert!(!allows(&sequence, &code(&json::Set(vec![1_u8, 2]))));
    let function = read("(A :> 1 @@ B :> 2)").unwrap();
    let object = std::collections::BTreeMap::from([("A", 1_u8), ("B", 2)]);
    assert!(allows(&function, &code(&object)));
    let other = std::collections::BTreeMap::from([("A", 1_u8), ("C", 2)]);
    assert!(!allows(&function, &code(&other)));
    let less = std::collections::BTreeMap::from([("A", 1_u8)]);
    assert!(!allows(&function, &code(&less)));
    let wrong = std::collections::BTreeMap::from([("A", 1_u8), ("B", 3)]);
    assert!(!allows(&function, &code(&wrong)));
    // Nothing in either is the same: TLA+ prints both as <<>>.
    let none = read("<<>>").unwrap();
    let empty = std::collections::BTreeMap::<String, u8>::new();
    assert!(allows(&none, &code(&empty)));
    assert!(allows(&Value::Map(Vec::new()), &code(&Vec::<u8>::new())));
    assert!(!allows(&none, &code(&object)));
    assert!(!allows(&function, &code(&Vec::<u8>::new())));
}

#[test]
fn a_number_a_string_and_a_boolean_are_themselves() {
    assert!(allows(&number("3"), &code(&3_i64)));
    assert!(!allows(&number("3"), &code(&4_i64)));
    assert!(allows(&text("A"), &code(&"A")));
    assert!(!allows(&text("A"), &code(&"B")));
    assert!(allows(&Value::Bool(true), &code(&true)));
    assert!(!allows(&Value::Bool(true), &code(&"TRUE")));
    // A value TLA+ has none of is never the spec's.
    let null = Value::Other("null".into());
    assert!(!allows(&null, &null));
}

#[test]
fn a_state_is_the_spec_s_in_the_variables_the_code_names() {
    let spec = state(&[("i", number("1")), ("last", text("x"))]);
    assert!(is_state(&spec, &state(&[("i", number("1"))])));
    assert!(!is_state(&spec, &state(&[("i", number("2"))])));
    assert!(!is_state(&spec, &state(&[("j", number("1"))])));
    assert!(is_state(&spec, &State::new()));
}

#[test]
fn what_differs_goes_down_to_the_value_that_does() {
    let spec = state(&[
        ("reserved", number("15")),
        (
            "status",
            read("(A :> \"approved\" @@ B :> \"rejected\")").unwrap(),
        ),
        ("queue", read("<<1, 2>>").unwrap()),
        ("held", read("{1}").unwrap()),
    ]);
    let did = state(&[
        ("reserved", number("30")),
        (
            "status",
            read("(A :> \"approved\" @@ B :> \"approved\")").unwrap(),
        ),
        ("queue", read("<<1, 3>>").unwrap()),
        ("held", read("<<1>>").unwrap()),
        ("new", number("1")),
    ]);
    assert_eq!(
        differences(&spec, &did),
        [
            "new null → 1",
            "queue[2] 2 → 3",
            "reserved 15 → 30",
            "status[B] rejected → approved",
        ]
    );
    let keys = state(&[("status", read("(A :> 1)").unwrap())]);
    let other_keys = state(&[("status", read("(B :> 1)").unwrap())]);
    assert_eq!(differences(&keys, &other_keys), ["status {A=1} → {B=1}"]);
    let longer = state(&[("queue", read("<<1, 2, 3>>").unwrap())]);
    assert_eq!(differences(&spec, &longer), ["queue [1, 2] → [1, 2, 3]"]);
}

/// A step's argument as the library knows its kind.
fn plain<T: crate::SourceForm>(argument: &T) -> Option<Plain> {
    argument.plain()
}

#[test]
fn a_step_s_argument_is_the_spec_s_only_of_its_own_kind() {
    #[derive(Debug, crate::SourceForm)]
    enum Order {
        Held(u8),
    }
    #[derive(Debug, crate::SourceForm)]
    struct A;
    let matches = |spec: &str, argument: Option<Plain>| {
        argument.is_some_and(|argument| is_argument(&read(spec).unwrap(), &argument))
    };
    // Each kind is only its own.
    assert!(!matches("\"1\"", plain(&1_i64)));
    assert!(!matches("\"true\"", plain(&true)));
    assert!(!matches("\"A\"", plain(&A)));
    assert!(!matches("1", plain(&1.0_f64)));
    assert!(!matches("1", plain(&"1".to_string())));
    assert!(!matches("TRUE", plain(&"TRUE")));
    assert!(!matches("A", plain(&'A')));
    assert!(!matches("A", plain(&Order::Held(1))));
    assert!(!matches("<<1, 2>>", plain(&vec![2_u8, 1])));
    assert!(!matches(
        "<<1, 2>>",
        plain(&std::collections::BTreeSet::from([1_u8, 2]))
    ));
    assert!(!matches("{1, 2}", plain(&vec![1_u8, 2])));
    // A map is no list, nor a list a map, but with nothing in either both are `<<>>`.
    let map = std::collections::BTreeMap::from([(1_u8, 1_u8)]);
    assert!(!matches("<<1>>", plain(&map)));
    assert!(!matches("(1 :> 1)", plain(&vec![1_u8])));
    assert!(!matches("{1}", plain(&map)));
}

#[test]
fn a_step_s_argument_of_the_spec_s_own_kind_is_it() {
    #[derive(Debug, crate::SourceForm)]
    enum Order {
        A,
        B,
    }
    let matches = |spec: &str, argument: Option<Plain>| {
        argument.is_some_and(|argument| is_argument(&read(spec).unwrap(), &argument))
    };
    assert!(matches("A", plain(&"A".to_string())));
    assert!(matches("A", plain(&Order::A)));
    assert!(!matches("A", plain(&Order::B)));
    assert!(matches("\"A\"", plain(&"A")));
    assert!(matches("1", plain(&1_u8)));
    assert!(matches("1", plain(&1_i64)));
    assert!(matches("-2", plain(&-2_i32)));
    assert!(!matches("2", plain(&3_u64)));
    assert!(matches("TRUE", plain(&true)));
    assert!(!matches("TRUE", plain(&false)));
    assert!(matches("<<1, 2>>", plain(&vec![1_u8, 2])));
    assert!(!matches("<<1, 2>>", plain(&vec![1_u8])));
    assert!(!matches("<<1, 2>>", plain(&vec![1_u8, 3])));
    assert!(matches(
        "<<\"a\">>",
        plain(&std::rc::Rc::new(vec!["a".to_string()]))
    ));
    assert!(matches("7", plain(&std::num::NonZeroU8::new(7).unwrap())));
    assert!(matches("7", plain(&Box::new(7_u16))));
    assert!(matches("7", plain(&std::sync::Arc::new(7_usize))));
    // A list with an item of no plain kind has none either.
    assert_eq!(plain(&vec![1.0_f64]), None);
    assert_eq!(
        Value::from(&Plain::Set(vec![Plain::Bool(true)])),
        read("{TRUE}").unwrap()
    );
    assert_eq!(
        Value::from(&Plain::List(vec![
            Plain::Whole("1".into()),
            Plain::Text("a".into())
        ])),
        read("<<1, \"a\">>").unwrap()
    );
}

#[test]
fn a_value_is_written_back_as_tla() {
    let models = ["A".to_string()];
    let written = |value: &Value| tla(value, &models).unwrap();
    assert_eq!(written(&Value::Bool(true)), "TRUE");
    assert_eq!(written(&Value::Bool(false)), "FALSE");
    assert_eq!(written(&number("-4")), "-4");
    assert_eq!(written(&text("A")), "A");
    assert_eq!(written(&text("say \"\\\"")), r#""say \"\\\"""#);
    assert_eq!(written(&read("{1, 2}").unwrap()), "{1, 2}");
    assert_eq!(written(&read("<<1, 2>>").unwrap()), "<<1, 2>>");
    assert_eq!(written(&Value::Map(Vec::new())), "[key \\in {} |-> 0]");
    assert_eq!(
        written(&read("(A :> 1 @@ b :> 2 @@ -3 :> 3 @@ 4 :> <<>>)").unwrap()),
        "(-3 :> 3 @@ 4 :> <<>> @@ A :> 1 @@ \"b\" :> 2)"
    );
    assert_eq!(
        tla(&Value::Seq(vec![Value::Other("1.5".into())]), &models).unwrap_err(),
        "TLA+ has no value 1.5"
    );
    let keyed = Value::Map(vec![("k".into(), Value::Other("null".into()))]);
    assert_eq!(tla(&keyed, &models).unwrap_err(), "TLA+ has no value null");
    assert!(!whole("-"));
    assert!(!whole("1a"));
    assert!(whole("12"));
}

#[test]
fn a_value_inside_a_function_or_a_record_that_can_t_be_read_says_where() {
    for (text, expected) in [
        ("(<< :> 1)", "a value"),
        ("(a :> <<)", "a value"),
        ("[ , ]", "a value"),
        ("[a |-> <<]", "a value"),
        ("{1, <<}", "a value"),
    ] {
        let refused = read(text).unwrap_err();
        assert!(
            refused.starts_with(&format!("not a TLA+ value: expected {expected} at ")),
            "{text}: {refused}"
        );
    }
}

#[test]
fn a_function_whose_keys_changed_differs_as_a_whole() {
    let more = state(&[("f", read("(A :> 1 @@ B :> 2)").unwrap())]);
    let less = state(&[("f", read("(A :> 1)").unwrap())]);
    assert_eq!(differences(&more, &less), ["f {A=1, B=2} → {A=1}"]);
    assert_eq!(differences(&less, &more), ["f {A=1} → {A=1, B=2}"]);
}

#[test]
fn a_value_in_brackets_ends_with_its_bracket() {
    assert_eq!(
        read("(3 4)").unwrap_err(),
        "not a TLA+ value: expected ')' at 3 of (3 4)"
    );
    let same = state(&[("f", read("(A :> 1 @@ B :> 2)").unwrap())]);
    let other = state(&[("f", read("(A :> 1 @@ C :> 3)").unwrap())]);
    assert_eq!(differences(&same, &other), ["f {A=1, B=2} → {A=1, C=3}"]);
}

#[test]
fn a_set_argument_is_a_set_of_the_same_members_in_any_order() {
    let matches = |spec: &str, argument: Option<Plain>| {
        argument.is_some_and(|argument| is_argument(&read(spec).unwrap(), &argument))
    };
    assert!(matches(
        "{1, 2}",
        plain(&std::collections::HashSet::from([2_u8, 1]))
    ));
    assert!(matches(
        "{1, 2}",
        plain(&std::collections::BTreeSet::from([1_u8, 2]))
    ));
    assert!(!matches(
        "{1, 2}",
        plain(&std::collections::BTreeSet::from([1_u8]))
    ));
    assert!(!matches(
        "{1, 2}",
        plain(&std::collections::BTreeSet::from([1_u8, 3]))
    ));
    assert!(!matches(
        "{1, 1}",
        plain(&std::collections::BTreeSet::from([1_u8, 2]))
    ));
    assert!(!matches(
        "{1}",
        plain(&std::collections::BTreeSet::from([1_u8, 3]))
    ));
}

#[test]
fn a_map_argument_is_a_function_or_a_record_of_the_same_keys() {
    use std::collections::{BTreeMap, HashMap};
    #[derive(Debug, PartialEq, Eq, PartialOrd, Ord, crate::SourceForm)]
    enum Order {
        A,
        B,
    }
    let matches = |spec: &str, argument: Option<Plain>| {
        argument.is_some_and(|argument| is_argument(&read(spec).unwrap(), &argument))
    };
    let held = BTreeMap::from([(Order::B, 2_u8), (Order::A, 1)]);
    assert!(matches("(A :> 1 @@ B :> 2)", plain(&held)));
    assert!(matches("[A |-> 1, B |-> 2]", plain(&held)));
    let hashed = HashMap::from([("b".to_string(), true), ("a".to_string(), false)]);
    assert!(matches("[a |-> FALSE, b |-> TRUE]", plain(&hashed)));
    // Keys are compared by their text, in no order: 10 comes before 9 as text.
    let numbered = BTreeMap::from([(9_u8, vec![1_u8]), (10, vec![])]);
    assert!(matches("(9 :> <<1>> @@ 10 :> <<>>)", plain(&numbered)));
    // Another value, another key, one fewer, one more.
    assert!(!matches("(A :> 1 @@ B :> 3)", plain(&held)));
    assert!(!matches("(A :> 1 @@ C :> 2)", plain(&held)));
    assert!(!matches("(A :> 1 @@ B :> 2 @@ C :> 3)", plain(&held)));
    assert!(!matches("(A :> 1)", plain(&held)));
    // The values each only of its own kind, as anywhere.
    assert!(!matches("(A :> \"1\" @@ B :> 2)", plain(&held)));
    // TLC prints an empty function as it prints an empty sequence.
    assert!(matches("<<>>", plain(&BTreeMap::<u8, u8>::new())));
    assert!(!matches("<<1>>", plain(&BTreeMap::<u8, u8>::new())));
    assert!(!matches("<<>>", plain(&held)));
    // A key or a value of no plain kind leaves the map with none.
    assert_eq!(plain(&BTreeMap::from([("a", 1.0_f64)])), None);
    assert_eq!(plain(&HashMap::from([('a', 1_u8)])), None);
    assert_eq!(
        Value::from(&plain(&held).unwrap()),
        read("(A :> 1 @@ B :> 2)").unwrap()
    );
}
