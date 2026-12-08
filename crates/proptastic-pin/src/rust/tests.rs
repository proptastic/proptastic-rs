use super::*;

const TELLER: &str = "fn receipt(amount: i64) -> String {
    format!(\"paid {amount}\")
}

#[cfg(test)]
mod tests {
    use proptastic::for_all;

    #[test]
    fn a_receipt_shows_the_amount() {
        for_all(0..1_000_i64)
            .check(|amount| assert!(super::receipt(amount).ends_with(&amount.to_string())));
    }
}
";

const ID: &str = "c4f1a2b9e";

#[test]
fn a_pin_goes_after_the_for_all_line_indented_as_the_chain() {
    let pinned = insert(
        TELLER,
        11,
        ".example(5_i64)",
        ID,
        "a_receipt_shows_the_amount",
    )
    .unwrap();
    assert_eq!(pinned.line, 12);
    let lines = "            .example(5_i64)\n            .via(\"proptastic: c4f1a2b9e\")";
    assert_eq!(pinned.inserted, lines);
    assert_eq!(
        pinned.text,
        TELLER.replace(
            "            .check(",
            &format!("{lines}\n            .check(")
        )
    );
    let (back, found) = remove(&pinned.text, ID).unwrap();
    assert_eq!(back, TELLER);
    assert_eq!(found.line, 12);
}

#[test]
fn a_pin_goes_after_the_chains_last_example_and_a_stateful_one_too() {
    let source = "#[test]
fn deposits_add_up() {
    for_all(steps(Bank::default()))
        .example([step(\"deposit\", (\"alice\".to_string(), 1_i64))])
        .tries(50)
        .check(|bank| bank.balanced());
}
";
    let pin = ".example([step(\"withdraw\", (\"bob\".to_string(), 2_i64))])";
    let pinned = insert(source, 3, pin, ID, "deposits_add_up").unwrap();
    assert_eq!(pinned.line, 5);
    assert_eq!(
        find(&pinned.text, ID).map(|found| found.line),
        Some(5),
        "{}",
        pinned.text
    );
}

#[test]
fn a_pin_on_threads_goes_after_the_threads_line() {
    let source = "#[test]
fn appends_in_turn() {
    for_all(appends)
        .threads(2)
        .tries(50)
        .check();
}
";
    let pin = ".example([thread([step(\"append\", ())]), thread([step(\"append\", ())])])";
    let pinned = insert(source, 3, pin, ID, "appends_in_turn").unwrap();
    assert_eq!(pinned.line, 5, "{}", pinned.text);
    let examples = "        .threads(2)
        .example([thread([step(\"append\", ())])])
        .tries(50)";
    let pinned = insert(
        &source.replace("        .threads(2)\n        .tries(50)", examples),
        3,
        pin,
        ID,
        "appends_in_turn",
    )
    .unwrap();
    assert_eq!(pinned.line, 6, "{}", pinned.text);
}

#[test]
fn a_chain_in_a_macro_is_refused() {
    let in_a_call = "fn sorts() {
    assert_holds!(for_all(lists(integers()))
        .check(|xs| sorted(xs)));
}
";
    assert_eq!(
        insert(in_a_call, 2, ".example(vec![])", ID, "sorts"),
        Err(Refused::InMacro)
    );
    let in_rules = "macro_rules! property {
    ($name:ident, $domain:expr) => {
        #[test]
        fn $name() {
            for_all($domain)
                .check(|x| assert!(x >= 0));
        }
    };
}
";
    assert_eq!(
        insert(in_rules, 5, ".example(1)", ID, "$name"),
        Err(Refused::InMacro)
    );
    let in_braces = "my_tests! {
    fn holds() {
        for_all(0..9)
            .check(|x| ());
    }
}
";
    assert_eq!(
        insert(in_braces, 3, ".example(1)", ID, "holds"),
        Err(Refused::InMacro)
    );
}

#[test]
fn a_macro_closed_before_the_chain_or_an_attribute_doesnt_refuse_it() {
    let source = "#![allow(unused)]
#[cfg(test)]
mod tests {
    #[test]
    fn holds() {
        let xs = vec![1, 2];
        assert!(!xs.is_empty());
        if !(xs.len() != 3) {}
        let _ = (format!(\"{{\"), xs);
        for_all(0..9)
            .check(|x| ());
    }
}
";
    assert_eq!(
        insert(source, 10, ".example(1)", ID, "holds").map(|p| p.line),
        Ok(11)
    );
}

#[test]
fn a_chain_built_outside_the_test_function_is_refused() {
    let helper = "fn sorted_property() -> Property<Vec<i64>> {
    for_all(lists(integers()))
        .tries(10)
}

#[test]
fn sorts() {
    sorted_property().check(|xs| ());
}
";
    assert_eq!(
        insert(helper, 2, ".example(vec![])", ID, "sorts"),
        Err(Refused::Elsewhere {
            function: "sorts".to_string(),
            found: Some("sorted_property".to_string()),
        })
    );
    let nested = "fn sorts() {
    fn inner() {
        for_all(0..9)
            .check(|x| ());
    }
    inner();
}
";
    assert_eq!(
        insert(nested, 3, ".example(1)", ID, "sorts"),
        Err(Refused::Elsewhere {
            function: "sorts".to_string(),
            found: Some("inner".to_string()),
        })
    );
    let outside = "static P: Lazy<Property<i64>> = Lazy::new(|| for_all(0..9)
    .tries(1));
";
    assert_eq!(
        insert(outside, 1, ".example(1)", ID, "sorts"),
        Err(Refused::Elsewhere {
            function: "sorts".to_string(),
            found: None,
        })
    );
}

#[test]
fn rusts_refusals_are_said_in_a_persons_words() {
    assert_eq!(
        Refused::Elsewhere {
            function: "sorts".to_string(),
            found: Some("inner".to_string()),
        }
        .said(CALL),
        "its chain is built in inner, not in the test function sorts"
    );
    assert_eq!(
        Refused::Elsewhere {
            function: "sorts".to_string(),
            found: None,
        }
        .said(CALL),
        "its chain is built outside the test function sorts"
    );
    assert_eq!(
        Refused::InMacro.said(CALL),
        "its for_all(…) is inside a macro, whose code proptastic doesn't edit"
    );
}

#[test]
fn a_function_is_the_one_whose_body_opens_after_its_name() {
    let source = "trait Banking {
    fn deposit(&mut self, cents: [u8; 4]);
}

fn holds<F: Fn(i64) -> [u8; 2]>(check: F) -> Vec<[u8; 3]> where F: Copy {
    let pointer: fn(i64) -> i64 = |x| x;
    for_all(0..9)
        .check(|x| ());
}
";
    assert_eq!(
        insert(source, 7, ".example(1)", ID, "holds").map(|p| p.line),
        Ok(8)
    );
    let declared = "fn declared();\nfn later() {\n    for_all(0..9)\n        .check(|x| ());\n}\n";
    assert_eq!(
        insert(declared, 3, ".example(1)", ID, "later").map(|p| p.line),
        Ok(4)
    );
}

#[test]
fn comments_strings_and_characters_are_skipped() {
    let source = "// fn commented() { assert!(
/* fn blocked() { /* nested } */ vec![ */
fn holds() {
    let a = \"} fn quoted() { assert!(\";
    let b = r#\"} \"fn raw() { vec![\"#;
    let c = br\"}\";
    let d = b\"}\\\"}\";
    let e = c\"}\";
    let f = r\"}\";
    let g = ['}', '\\'', '\\u{7d}', 'é', b'}'];
    let h: &'static str = \"\";
    'outer: loop { break 'outer; }
    let i = r#ident;
    let crate_ = break_ + return_;
    for_all(0..9)
        .check(|x| ());
}
";
    assert_eq!(
        insert(source, 15, ".example(1)", ID, "holds").map(|p| p.line),
        Ok(16)
    );
}

#[test]
fn a_line_with_no_for_all_or_past_the_end_is_said_as_in_java() {
    assert_eq!(
        insert(TELLER, 10, ".example(1)", ID, "a_receipt_shows_the_amount"),
        Err(Refused::NoForAll(Some(
            "    fn a_receipt_shows_the_amount() {".to_string()
        )))
    );
    assert_eq!(
        insert(TELLER, 99, ".example(1)", ID, "a_receipt_shows_the_amount"),
        Err(Refused::NoForAll(None))
    );
    let alone = "fn holds() {\n    for_all(0..9);\n}\n";
    assert_eq!(
        insert(alone, 2, ".example(1)", ID, "holds"),
        Err(Refused::OneLine)
    );
    let spans = "fn holds() {\n    for_all((0..9,\n        0..9))\n        .check(|x| ());\n}\n";
    assert_eq!(
        insert(spans, 2, ".example(1)", ID, "holds"),
        Err(Refused::SpansLines)
    );
    let lifetime = "fn holds() {\n    for_all(names::<'static>())\n        .check(|x| ());\n}\n";
    assert_eq!(
        insert(lifetime, 2, ".example(1)", ID, "holds").map(|p| p.line),
        Ok(3)
    );
}

#[test]
fn unclosed_things_run_to_the_end() {
    assert_eq!(skipped("/* open"), Some(7));
    assert_eq!(skipped("\"open"), Some(5));
    assert_eq!(skipped("'\\"), Some(2));
    assert_eq!(skipped("// to the end"), Some(13));
    assert_eq!(skipped("'a"), Some(1));
    assert_eq!(skipped("x"), None);
    assert_eq!(raw_string("r#\"open"), Some(7));
    assert_eq!(raw_string("b\"open"), Some(6));
    assert_eq!(raw_string("r#x"), None);
    assert_eq!(raw_string("br\"\\\" x\""), Some(5));
    assert_eq!(raw_string("cr\"\\\" x\""), Some(5));
    assert_eq!(raw_string("bx"), None);
    assert_eq!(block_comment("/* a */ b"), 7);
    assert_eq!(string_end("a\\\"b\" c"), 5);
    assert_eq!(call_offset("a\nfor_all(1)\n", 2), Some(2));
    assert_eq!(call_offset("a\n", 2), None);
}

/// What the end of `text` is within, said as the function, empty for none, and whether it's in
/// a macro.
fn at_end(text: &str) -> (String, bool) {
    let within = within(text);
    (within.function.unwrap_or_default(), within.in_macro)
}

#[test]
fn a_bang_is_a_macros_only_straight_after_its_name() {
    assert_eq!(at_end("fn f() { if !("), ("f".to_string(), false));
    assert_eq!(at_end("fn f() { if !done { "), ("f".to_string(), false));
    assert_eq!(at_end("fn f() { let y = x*("), ("f".to_string(), false));
    assert_eq!(at_end("fn f() { if x != (1) { "), ("f".to_string(), false));
    assert_eq!(at_end("fn f() { cases!("), ("f".to_string(), true));
    assert_eq!(
        at_end("cases! /* the cases */ {\n fn f() { "),
        ("f".to_string(), true)
    );
}

#[test]
fn a_function_is_named_by_the_word_after_fn() {
    assert_eq!(at_end("fn f() { fn _g() { "), ("_g".to_string(), false));
    assert_eq!(
        at_end("fn declared();\nconst X: () = { "),
        (String::new(), false)
    );
    assert_eq!(at_end("fn f(x: [u8; { 2 }]) { "), ("f".to_string(), false));
    assert_eq!(
        at_end("fn f() { let a = r\"\\\"; fn g() { "),
        ("g".to_string(), false)
    );
    assert_eq!(
        at_end("fn f() { let a = '\\''; fn g() { "),
        ("g".to_string(), false)
    );
    assert_eq!(
        at_end("fn f() { let a = \"\"; fn g() { "),
        ("g".to_string(), false)
    );
}

#[test]
fn a_pin_goes_into_a_chain_awaited_in_an_async_test() {
    let source = "#[tokio::test(flavor = \"multi_thread\")]
async fn totals_add_up() {
    let app = start().await;
    for_all(lists(integers::<u32>()))
        .check_async(async |values| {
            assert_eq!(app.total(&values).await, values.iter().sum());
        })
        .await;
}
";
    let pinned = insert(source, 4, ".example(vec![40_u32, 60])", ID, "totals_add_up").unwrap();
    assert_eq!(
        pinned.text,
        source.replace(
            "        .check_async(",
            "        .example(vec![40_u32, 60])\n        .via(\"proptastic: c4f1a2b9e\")\n        .check_async("
        )
    );
    let (back, _) = remove(&pinned.text, ID).unwrap();
    assert_eq!(back, source);
}

#[test]
fn a_file_is_read_in_pieces_as_finding_brackets_needs() {
    let text = "a.b_1('x', r#\"(\"#) // c\n/* d */ &'l é _e";
    let read: Vec<&str> = pieces(text, 0).map(|(_, piece)| piece).collect();
    assert_eq!(
        read,
        [
            "a", ".", "b_1", "(", "'x'", ",", " ", "r#\"(\"#", ")", " ", "// c", "\n", "/* d */",
            " ", "&", "'", "l", " ", "é", " ", "_e"
        ]
    );
    assert_eq!(pieces(text, 2).next(), Some((2, "b_1")));
    assert!(comment("// c") && comment("/* d */"));
    assert!(!comment("a//") && !comment("a/*") && !comment("/"));
}

/// A law's pin goes after the chain's last `.laws_example(…)`, as after its last `.example(…)`
/// (decision 172).
#[test]
fn a_laws_pin_goes_after_the_chains_last_laws_example() {
    let source = "#[test]
fn emails_hash_as_they_equal() {
    for_all(emails())
        .laws_example(email(\"a\"), email(\"A\"), email(\"\"))
        .tries(50)
        .check_eq();
}
";
    let pin = ".laws_example(/* a */ email(\"b\"), /* b */ email(\"B\"), /* c */ email(\"\"))";
    let pinned = insert(source, 3, pin, ID, "emails_hash_as_they_equal").unwrap();
    assert_eq!(pinned.line, 5);
    assert_eq!(find(&pinned.text, ID).map(|found| found.line), Some(5));
}
