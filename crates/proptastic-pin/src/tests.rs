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
    let characters = "forAll(chars().filter(c -> c != ')' && c != '\\''))\n  .check(c -> {});\n";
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
