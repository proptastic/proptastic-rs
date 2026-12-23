use super::*;

const TEST: &str = "class CalendarTest {
  @Test
  void novemberHas30Days() {
    forAll(integers().atLeast(1).atMost(3_000))
        .check(year -> assertTrue(Calendar.daysIn(11, year) == 30));
  }
}
";

#[test]
fn a_pin_goes_after_the_forall_line_indented_as_the_chain() {
    let pinned = insert(TEST, 4, ".example(1)", "c890c8808").unwrap();
    assert_eq!(pinned.line, 5);
    assert_eq!(
        pinned.inserted,
        "        .example(1).via(\"proptastic: c890c8808\")"
    );
    assert_eq!(
        pinned.text,
        TEST.replace(
            "        .check(",
            "        .example(1).via(\"proptastic: c890c8808\")\n        .check("
        )
    );
}

#[test]
fn a_pin_goes_after_the_chains_last_example() {
    let source = "    forAll(lists(integers()))\n      .example(List.of())\n      .examples(List.of(1), List.of(2))\n      .seed(1)\n      .check(xs -> {});\n";
    let pinned = insert(source, 1, ".example(List.of(0, 0))", "ca97c5d54").unwrap();
    assert_eq!(pinned.line, 4);
    assert_eq!(
        pinned.text.lines().nth(3),
        Some("      .example(List.of(0, 0)).via(\"proptastic: ca97c5d54\")")
    );
}

#[test]
fn a_chain_it_doesnt_edit_is_refused() {
    assert_eq!(
        insert(TEST, 3, ".example(1)", "c1"),
        Err(Refused::NoForAll(Some(
            "  void novemberHas30Days() {".into()
        )))
    );
    assert_eq!(
        insert(TEST, 40, ".example(1)", "c1"),
        Err(Refused::NoForAll(None))
    );
    assert_eq!(
        insert(TEST, 0, ".example(1)", "c1"),
        Err(Refused::NoForAll(None))
    );
    let spans = "forAll(integers(),\n    strings())\n    .check(x -> {});\n";
    assert_eq!(
        insert(spans, 1, ".example(1)", "c1"),
        Err(Refused::SpansLines)
    );
    let one = "forAll(integers()).check(x -> {});\n}\n";
    assert_eq!(insert(one, 1, ".example(1)", "c1"), Err(Refused::OneLine));
    let example = "forAll(integers())\n  .example(\n    1)\n  .check(x -> {});\n";
    assert_eq!(
        insert(example, 1, ".example(2)", "c1"),
        Err(Refused::ExampleSpans(2))
    );
    assert_eq!(
        Refused::NoForAll(Some(String::new())).said("for_all"),
        "that line has no for_all( now: the code moved, or the chain is built elsewhere"
    );
    assert_eq!(
        Refused::SpansLines.said("for_all"),
        "its for_all(…) call spans more than one line"
    );
    assert_eq!(
        Refused::OneLine.said("forAll"),
        "its chain doesn't go on to a line of its own after forAll(…)"
    );
    assert_eq!(
        Refused::NoForAll(None).said("forAll"),
        "the file is shorter than that now"
    );
    assert_eq!(
        Refused::ExampleSpans(2).said("forAll"),
        "the .example(…) on line 2 spans more than one line"
    );
}

#[test]
fn a_string_with_a_parenthesis_doesnt_close_the_call() {
    let source = "forAll(strings().filter(s -> !s.equals(\")\")))\n  .check(s -> {});\n";
    assert_eq!(
        insert(source, 1, ".example(\"\")", "c1").map(|p| p.line),
        Ok(2)
    );
    let escaped = "forAll(strings().filter(s -> !s.equals(\"\\\")(\")))\n  .check(s -> {});\n";
    assert!(insert(escaped, 1, ".example('a')", "c1").is_ok());
    let characters = "forAll(chars().filter(c -> c != '(' && c != '\\''))\n  .check(c -> {});\n";
    assert_eq!(
        insert(characters, 1, ".example('a')", "c1").map(|p| p.line),
        Ok(2)
    );
    let unclosed = "forAll(strings().example(\")\"\n  ).check(s -> {});\n";
    assert_eq!(
        insert(unclosed, 1, ".example(1)", "c1"),
        Err(Refused::SpansLines)
    );
}

#[test]
fn windows_line_endings_are_kept() {
    let source = TEST.replace('\n', "\r\n");
    let pinned = insert(&source, 4, ".example(1)", "c890c8808").unwrap();
    assert!(pinned.text.contains("3_000))\r\n        .example(1)"));
    assert!(pinned.text.ends_with("}\r\n"));
    let (back, _) = remove(&pinned.text, "c890c8808").unwrap();
    assert_eq!(back, source);
}

#[test]
fn the_line_pinned_is_found_and_taken_out_exactly() {
    let pinned = insert(TEST, 4, ".example(1)", "c890c8808").unwrap();
    assert!(mentions(&pinned.text, "c890c8808"));
    let found = find(&pinned.text, "c890c8808").unwrap();
    assert_eq!(found.line, 5);
    let (back, removed) = remove(&pinned.text, "c890c8808").unwrap();
    assert_eq!(back, TEST);
    assert_eq!(removed, found);
    assert_eq!(remove(TEST, "c890c8808"), None);
    let changed = pinned.text.replace(".example(1)", ".example(1).seed(2)");
    assert!(find(&changed, "c890c8808").is_none());
    assert!(mentions(&changed, "c890c8808"));
    let unterminated = "  .example(\"x\".via(\"proptastic: c1\")\n";
    assert!(find(unterminated, "c1").is_none());
    let no_trailing = TEST.trim_end_matches('\n');
    let pinned = insert(no_trailing, 4, ".example(1)", "c1").unwrap();
    assert!(!pinned.text.ends_with('\n'));
}

const VIA: &str = "    .example(1).via(\"proptastic: c1\")";

/// Where `forAll(` on line `at` of `lines` is now.
fn now(lines: &[&str], at: usize) -> usize {
    now_at(&lines.join("\n"), at, |line| line.contains("forAll("))
}

#[test]
fn a_line_is_found_below_the_pins_put_in_above_it() {
    let pinned = [
        "forAll(a)",
        VIA,
        "    .check(f)",
        "",
        "forAll(b)",
        "    .check(g)",
    ];
    assert_eq!(now(&pinned, 4), 5);
    // Still there, or run again since: its line is right.
    assert_eq!(now(&pinned, 5), 5);
    assert_eq!(now(&pinned, 1), 1);
    // Still there, though a pin in its own chain could have moved it to the next one.
    assert_eq!(now(&["forAll(a)", VIA, "forAll(b)"], 1), 1);
    // A pin that broke a chain kept on one line added two lines.
    let broken = ["forAll(a)", VIA, "    .check(f)", "", "forAll(b)"];
    assert_eq!(now(&broken, 3), 5);
    // A pin on two lines, and one more for the chain it may have broken.
    let long = [
        "forAll(a)",
        "    .example(1)",
        "    .via(\"proptastic: c1\")",
        "    .check(f)",
        "",
        "",
        "forAll(b)",
    ];
    assert_eq!(now(&long, 4), 7);
    assert_eq!(now(&long, 3), 3, "further than its pins can have moved it");
}

#[test]
fn a_line_moved_any_other_way_isnt_looked_for() {
    let moved = [
        "forAll(a)",
        "    .check(f)",
        "// new",
        "",
        "forAll(b)",
        "    .check(g)",
    ];
    assert_eq!(now(&moved, 4), 4);
    // A pin below it didn't move it, nor did an example a person wrote.
    let below = ["// new", "forAll(a)", VIA, "    .check(f)"];
    assert_eq!(now(&below, 1), 1);
    let its_own = "forAll(b).example(1).via(\"proptastic: c2\").check(g)";
    assert_eq!(now(&["// new", its_own], 1), 1);
    let by_hand = [
        "forAll(a)",
        "    .example(1).via(\"a ticket\")",
        "",
        "forAll(b)",
    ];
    assert_eq!(now(&by_hand, 3), 3);
    // No such line, or past the file's end.
    assert_eq!(now(&moved, 0), 0);
    assert_eq!(now(&moved, 9), 9);
}
