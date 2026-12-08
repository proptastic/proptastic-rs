use super::*;

const ID: &str = "c4f1a2b9e";

const CHAIN: &str = "fn holds() {
    for_all(0..9)
        .check(|x| ());
}
";

/// `CHAIN` with `pin` before its `.check(`.
fn pinned(pin: &str) -> String {
    CHAIN.replace("        .check(", &format!("{pin}\n        .check("))
}

#[test]
fn a_pin_on_its_lines_is_taken_out_with_them() {
    let pin = "        .example(Some(Order {
            held: 0_i64,
            side: Side::Buy,
        }))
        .via(\"proptastic: c4f1a2b9e\")";
    let source = pinned(pin);
    let found = Found {
        line: 3,
        text: pin.to_string(),
    };
    assert_eq!(find(&source, ID), Some(found.clone()));
    assert_eq!(remove(&source, ID), Some((CHAIN.to_string(), found)));
}

#[test]
fn a_pin_cargo_fmt_moved_is_found_by_its_tokens() {
    let reflowed = "        .example(Some(Order { held: 0_i64, side: Side::Buy })).via(
            \"proptastic: c4f1a2b9e\",
        )";
    assert_eq!(remove(&pinned(reflowed), ID).unwrap().0, CHAIN);
    let joined = "fn holds() {
    for_all(0..9).example(1).via(\"proptastic: c4f1a2b9e\").check(|x| ());
}
";
    let (back, found) = remove(joined, ID).unwrap();
    assert_eq!(back, "fn holds() {\n    for_all(0..9).check(|x| ());\n}\n");
    assert_eq!(found.line, 2);
    let nested = "    .example((vec![(1, [2])], { 3 })).via(\"proptastic: c4f1a2b9e\")\n";
    assert_eq!(remove(nested, ID).unwrap().0, "");
}

#[test]
fn a_pin_first_or_last_in_the_file_takes_one_line_break_with_it() {
    let ending = "fn holds() {\n    for_all(0..9)\n        .check(|x| ())\n        .example(1)\n        .via(\"proptastic: c4f1a2b9e\")";
    assert_eq!(
        remove(ending, ID).unwrap().0,
        "fn holds() {\n    for_all(0..9)\n        .check(|x| ())"
    );
    let crlf = "a\r\n.example(1).via(\"proptastic: c4f1a2b9e\")";
    assert_eq!(remove(crlf, ID).unwrap().0, "a");
    let first = ".example(1).via(\"proptastic: c4f1a2b9e\")\nrest\n";
    assert_eq!(remove(first, ID).unwrap().0, "rest\n");
    let alone = ".example(1).via(\"proptastic: c4f1a2b9e\")";
    assert_eq!(remove(alone, ID).unwrap().0, "");
    let then = "x.example(1).via(\"proptastic: c4f1a2b9e\")\n";
    assert_eq!(remove(then, ID).unwrap().0, "x\n");
}

#[test]
fn a_crlf_file_loses_the_pins_lines_and_their_endings() {
    let source = "    for_all(0..9)\r\n        .example(1)\r\n        .via(\"proptastic: c4f1a2b9e\")\r\n        .check(|x| ());\r\n";
    let (back, found) = remove(source, ID).unwrap();
    assert_eq!(back, "    for_all(0..9)\r\n        .check(|x| ());\r\n");
    assert_eq!(
        found.text,
        "        .example(1)\r\n        .via(\"proptastic: c4f1a2b9e\")"
    );
}

#[test]
fn a_pin_that_changed_or_isnt_there_isnt_found() {
    assert_eq!(remove(CHAIN, ID), None);
    let commented = "        .example(1 /* why */)\n        .via(\"proptastic: c4f1a2b9e\")";
    assert_eq!(remove(&pinned(commented), ID), None);
    let after = "        .example(1) // why\n        .via(\"proptastic: c4f1a2b9e\")";
    assert_eq!(find(&pinned(after), ID), None);
    let examples = "        .examples(1)\n        .via(\"proptastic: c4f1a2b9e\")";
    assert_eq!(find(&pinned(examples), ID), None);
    let alone = "        .via(\"proptastic: c4f1a2b9e\")";
    assert_eq!(find(&pinned(alone), ID), None);
    let after_a_call = "        .tries(5)\n        .via(\"proptastic: c4f1a2b9e\")";
    assert_eq!(find(&pinned(after_a_call), ID), None);
    let unopened = ".example)).via(\"proptastic: c4f1a2b9e\")";
    assert_eq!(find(unopened, ID), None);
    let at_the_start = "(1).via(\"proptastic: c4f1a2b9e\")";
    assert_eq!(find(at_the_start, ID), None);
    let more = "        .example(1)\n        .via(\"proptastic: c4f1a2b9e\", 2)";
    assert_eq!(find(&pinned(more), ID), None);
    let other = "        .example(1)\n        .via(\"proptastic: c00000000\")";
    assert_eq!(find(&pinned(other), ID), None);
    let open = "x.example(1).via(\"proptastic: c4f1a2b9e\"";
    assert_eq!(find(open, ID), None);
}

/// A law's pin, `.laws_example(…)` with a comment naming each draw, is found and taken out; a
/// comment of a person's in it, or one that names no draw, is a change (decision 172).
#[test]
fn a_laws_pin_with_its_draws_named_is_taken_out() {
    let pin = "        .laws_example(/* a */ 0_u8, /* b */ 1_u8, /* c */ 2_u8)
        .via(\"proptastic: c4f1a2b9e\")";
    assert_eq!(remove(&pinned(pin), ID).unwrap().0, CHAIN);
    let snake = "        .laws_example(/* first_value */ 0_u8, /* b */ 1_u8, /* c */ 2_u8)
        .via(\"proptastic: c4f1a2b9e\")";
    assert_eq!(remove(&pinned(snake), ID).unwrap().0, CHAIN);
    let broken = "        .laws_example(
            /* a */ 0_u8,
            /* b */ 1_u8,
            /* c */ 2_u8,
        )
        .via(\"proptastic: c4f1a2b9e\")";
    assert_eq!(remove(&pinned(broken), ID).unwrap().0, CHAIN);
    for changed in [
        ".laws_example(/* a */ 0_u8, /* b */ 1_u8, 2_u8 /* c */)",
        ".laws_example(/* a */ 0_u8, /* b */ 1_u8, /* the c */ 2_u8)",
        ".laws_example(/* a */ 0_u8, /* b */ 1_u8, /**/ 2_u8)",
        ".laws_example(/* a */ 0_u8, /* b */ 1_u8, // c\n 2_u8)",
        ".other_example(0_u8, 1_u8, 2_u8)",
    ] {
        let source = pinned(&format!("        {changed}.via(\"proptastic: c4f1a2b9e\")"));
        assert_eq!(remove(&source, ID), None, "{changed}");
    }
}
