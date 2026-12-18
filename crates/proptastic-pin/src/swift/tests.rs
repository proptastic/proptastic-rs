use super::*;

const BALANCES: &str = "@Suite struct Balances {
  @Test func sharesAreFair() async {
    await forAll(integers().atLeast(0).atMost(100), integers().atLeast(1).atMost(10))
      .check { amount, parts in #expect(share(amount, parts) * parts == amount) }
  }
}
";

#[test]
fn a_pin_goes_after_the_forall_line_indented_as_the_chain() {
    let pinned = insert(BALANCES, 3, ".example(1, 2)", "ce705ede6").unwrap();
    assert_eq!(pinned.line, 4);
    assert_eq!(
        pinned.inserted,
        "      .example(1, 2).via(\"proptastic: ce705ede6\")"
    );
    assert_eq!(
        pinned.text,
        BALANCES.replace(
            "      .check {",
            "      .example(1, 2).via(\"proptastic: ce705ede6\")\n      .check {"
        )
    );
    let (removed, found) = crate::remove(&pinned.text, "ce705ede6").unwrap();
    assert_eq!(removed, BALANCES);
    assert_eq!(found.line, 4);
}

#[test]
fn a_pin_goes_after_the_chains_last_example_named_draws_and_all() {
    let source = "    await forAll(integers().named(\"lo\"), integers().named(\"hi\"))\n      \
                  .example(/* lo */ 0, /* hi */ 1)\n      .tries(50)\n      .check { lo, hi in }\n";
    let pin = ".example(/* lo */ 1, /* hi */ 0)";
    let pinned = insert(source, 1, pin, "c00000001").unwrap();
    assert_eq!(pinned.line, 3);
    assert_eq!(
        pinned.text.lines().nth(2),
        Some("      .example(/* lo */ 1, /* hi */ 0).via(\"proptastic: c00000001\")")
    );
}

#[test]
fn a_chain_kept_on_one_line_is_broken_before_its_next_call() {
    let source = "  @Test func namesEveryDay() async {\n    await forAll(integers()).tries(5).check \
                  { day in #expect(day >= 0) }\n  }\n";
    let pinned = insert(source, 2, ".example(7)", "c11111111").unwrap();
    assert_eq!(pinned.line, 3);
    assert_eq!(
        pinned.text,
        "  @Test func namesEveryDay() async {\n    await forAll(integers())\n      \
         .example(7).via(\"proptastic: c11111111\")\n      .tries(5).check { day in #expect(day \
         >= 0) }\n  }\n"
    );
    assert_eq!(
        pinned.inserted,
        "      .example(7).via(\"proptastic: c11111111\")"
    );
    let spaced = "    await forAll(integers())  .check { day in }\n";
    assert_eq!(
        insert(spaced, 1, ".example(7)", "c1").unwrap().text,
        "    await forAll(integers())\n      .example(7).via(\"proptastic: c1\")\n      .check { day \
         in }\n"
    );
    let windows = source.replace('\n', "\r\n");
    let pinned = insert(&windows, 2, ".example(7)", "c11111111").unwrap();
    assert!(pinned.text.ends_with("  }\r\n"));
    assert_eq!(pinned.text.lines().count(), 5);
    let unended = source.trim_end();
    assert!(
        !insert(unended, 2, ".example(7)", "c1")
            .unwrap()
            .text
            .ends_with('\n')
    );
}

#[test]
fn a_chain_that_ends_with_its_forall_or_spans_lines_is_refused() {
    let alone = "    let property = forAll(integers())\n    await property.check { _ in }\n";
    assert_eq!(insert(alone, 1, ".example(1)", "c1"), Err(Refused::OneLine));
    let spans = "    await forAll(\n      integers()\n    ).check { _ in }\n";
    assert_eq!(
        insert(spans, 1, ".example(1)", "c1"),
        Err(Refused::SpansLines)
    );
    assert_eq!(
        insert("    #expect(true)\n", 1, ".example(1)", "c1"),
        Err(Refused::NoForAll(Some("    #expect(true)".into())))
    );
}
