use super::*;
use crate::tree::lexed;

fn named(arguments: &str) -> Option<Vec<Option<String>>> {
    names(&lexed(arguments))
}

fn some(names: &[&str]) -> Option<Vec<Option<String>>> {
    Some(names.iter().map(|name| Some((*name).to_string())).collect())
}

#[test]
fn a_closure_s_one_name_names_its_one_draw() {
    assert_eq!(named("|sku| assert!(sku.len() > 0)"), some(&["sku"]));
    assert_eq!(named("move |sku| {}"), some(&["sku"]));
    assert_eq!(named("async move |sku| {}"), some(&["sku"]));
    assert_eq!(named("|mut sku| {}"), some(&["sku"]));
    assert_eq!(named("|ref mut sku| {}"), some(&["sku"]));
    assert_eq!(named("|sku: String| {}"), some(&["sku"]));
    assert_eq!(named("|sku @ _| {}"), some(&["sku"]));
}

#[test]
fn a_tuple_pattern_names_each_part() {
    assert_eq!(named("|(sku, quantity)| {}"), some(&["sku", "quantity"]));
    assert_eq!(
        named("|(sku, quantity): (String, u32)| {}"),
        some(&["sku", "quantity"])
    );
    assert_eq!(named("|(sku,)| {}"), some(&["sku"]));
    assert_eq!(
        named("|(sku, _, &price, (a, b), mut line)| {}"),
        Some(vec![
            Some("sku".to_string()),
            None,
            None,
            None,
            Some("line".to_string())
        ])
    );
}

#[test]
fn a_pattern_that_isn_t_a_name_names_nothing() {
    assert_eq!(named("|_| {}"), Some(vec![None]));
    assert_eq!(named("|&sku| {}"), Some(vec![None]));
    assert_eq!(named("|Line { sku, .. }| {}"), Some(vec![None]));
    assert_eq!(named("|Order::Open| {}"), Some(vec![None]));
    assert_eq!(named("|sku: Vec<u8>| {}"), some(&["sku"]));
}

#[test]
fn a_raw_name_is_named_without_its_prefix() {
    let raw = [
        Tree::Punct('|'),
        Tree::Ident("r#type".to_string()),
        Tree::Punct('|'),
    ];
    assert_eq!(names(&raw), some(&["type"]));
}

#[test]
fn an_argument_that_isn_t_a_closure_written_there_names_nothing() {
    assert_eq!(named("checked"), None);
    assert_eq!(named("&mut checked"), None);
    assert_eq!(named("move"), None);
    assert_eq!(named("|sku"), None);
    assert_eq!(named("|a, b| {}"), None);
    assert_eq!(named(""), None);
}

#[test]
fn the_names_are_passed_as_options_of_strings() {
    assert_eq!(
        draw_names(&[Some("sku".to_string()), None]),
        ".draw_names(&[::core::option::Option::Some(\"sku\"), ::core::option::Option::None])"
    );
}

#[test]
fn the_attribute_takes_no_arguments_and_goes_on_a_function() {
    let function = lexed("#[test] fn a_test() { }");
    assert_eq!(refusal(&[], &function), None);
    let argued = refusal(&lexed("sku"), &function).unwrap();
    assert!(argued.contains("takes no arguments"), "{argued}");
    for item in ["struct Line;", "fn declared();", "struct Line { fn_: u8 }"] {
        let refused = refusal(&[], &lexed(item)).unwrap();
        assert!(refused.contains("goes on a test function"), "{item}");
    }
}
