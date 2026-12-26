use super::*;

const BILL: &str = "module Billing.BillTests

[<Fact>]
let ``splitting a bill keeps every cent`` () =
    forAll (bills, people)
    |> check (fun totalInCents people ->
        let paid = split totalInCents people |> List.sum
        Assert.Equal(totalInCents, paid))
";

const PIN: &str = "|> example ((* totalInCents *) 1L, (* people *) 2)";

const PINNED: &str =
    "    |> example ((* totalInCents *) 1L, (* people *) 2) |> via \"proptastic: c8f834ece\"";

#[test]
fn a_pin_goes_after_the_forall_line_indented_as_the_pipeline() {
    let pinned = insert(BILL, 5, PIN, "c8f834ece").unwrap();
    assert_eq!(pinned.line, 6);
    assert_eq!(pinned.inserted, PINNED);
    assert_eq!(
        pinned.text,
        BILL.replace("    |> check (", &format!("{PINNED}\n    |> check ("))
    );
    assert_eq!(pinned.using, None);
    let found = find(&pinned.text, "c8f834ece").unwrap();
    assert_eq!((found.line, found.text.as_str()), (6, PINNED));
    let (removed, taken) = remove(&pinned.text, "c8f834ece").unwrap();
    assert_eq!(removed, BILL);
    assert_eq!(taken, found);
    assert!(crate::mentions(&pinned.text, "c8f834ece"));
    assert_eq!(crate::pinned(PIN, "c8f834ece"), PINNED.trim_start());
}

#[test]
fn the_line_of_the_pipelines_check_is_read_up_to_its_forall() {
    assert_eq!(insert(BILL, 6, PIN, "c8f834ece").unwrap().line, 6);
    let cut = "    let p = bills\n    |> check ignore\n";
    assert_eq!(
        insert(cut, 2, PIN, "c1"),
        Err(Refused::NoForAll(Some("    |> check ignore".into())))
    );
    let plain = "    printfn \"x\"\n";
    assert_eq!(
        insert(plain, 1, PIN, "c1"),
        Err(Refused::NoForAll(Some("    printfn \"x\"".into())))
    );
    assert_eq!(insert(BILL, 7, PIN, "c1").unwrap_err(), {
        Refused::NoForAll(Some(
            "        let paid = split totalInCents people |> List.sum".into(),
        ))
    });
    assert_eq!(insert(BILL, 0, PIN, "c1"), Err(Refused::NoForAll(None)));
    assert_eq!(insert(BILL, 9, PIN, "c1"), Err(Refused::NoForAll(None)));
    let examined = insert(BILL, 5, "|> example (0L, 1)", "c2").unwrap().text;
    assert_eq!(insert(&examined, 7, PIN, "c3").unwrap().line, 7);
    let apart = "    forAll xs
    let y = 1
    |> check ignore
";
    assert_eq!(
        insert(apart, 3, PIN, "c4"),
        Err(Refused::NoForAll(Some("    |> check ignore".into())))
    );
    assert!(starts("    forAll (bills, people)"));
    assert!(!starts("    |> check ignore"));
}

#[test]
fn a_pin_goes_after_the_pipelines_last_example_and_its_threads() {
    let source = "    forAll (integers (), integers ())\n    |> example (0, 1)\n    |> examples [ \
                  (1, 2) ]\n    |> tries 50\n    |> check (fun lo hi -> Assert.True(lo <= hi))\n";
    let pinned = insert(source, 1, "|> example (1, 0)", "c00000001").unwrap();
    assert_eq!(pinned.line, 4);
    let found = find(&pinned.text, "c00000001").unwrap();
    assert_eq!(found.line, 4);
    let threads = "    forAll (steps ())\n    |> example [\n        Steps.thread [ Step(\"a\") ]\n    \
                   ]\n    |> threads 2\n    |> tries 9\n    |> check ignore\n";
    assert_eq!(insert(threads, 1, PIN, "c1").unwrap().line, 6);
    let spans = "    forAll (integers ())\n    |> example [\n        1\n    |> check ignore\n";
    assert_eq!(insert(spans, 1, PIN, "c1"), Err(Refused::ExampleSpans(2)));
    let named = "    forAll (integers ())\n    |> examplesOf xs\n    |> check ignore\n";
    assert_eq!(insert(named, 1, PIN, "c1").unwrap().line, 2);
    let another = "    forAll xs\n    |> check ignore\n\nlet other () =\n    forAll ys\n    |> \
                   example 1\n    |> check ignore";
    let first = insert(another, 1, "|> example 2", "c9").unwrap();
    assert_eq!(first.line, 2);
    assert!(!first.text.ends_with('\n'));
}

#[test]
fn a_pin_over_several_lines_goes_in_whole_and_comes_out_whole() {
    let steps = "|> example [\n    Steps.thread [ Step(\"withdraw\", 1L) ];\n    Steps.thread [ \
                 Step(\"withdraw\", 100L) ];\n]";
    let source = "    forAll (account ())\n    |> threads 2\n    |> check ignore\n";
    let pinned = insert(source, 1, steps, "c2").unwrap();
    assert_eq!(pinned.line, 3);
    assert_eq!(
        pinned.inserted,
        "    |> example [\n        Steps.thread [ Step(\"withdraw\", 1L) ];\n        Steps.thread \
         [ Step(\"withdraw\", 100L) ];\n    ] |> via \"proptastic: c2\""
    );
    let found = find(&pinned.text, "c2").unwrap();
    assert_eq!(
        (found.line, found.text.as_str()),
        (3, pinned.inserted.as_str())
    );
    assert_eq!(remove(&pinned.text, "c2").unwrap().0, source);
}

#[test]
fn a_note_the_pin_ends_with_stays_after_its_via() {
    assert_eq!(
        pinned("|> seed 0x5eedUL  // no source form for this input", "c3"),
        "|> seed 0x5eedUL |> via \"proptastic: c3\"  // no source form for this input"
    );
    assert_eq!(
        pinned("|> example [\n    1\n]  // a note", "c3"),
        "|> example [\n    1\n] |> via \"proptastic: c3\"  // a note"
    );
    assert_eq!(
        pinned("|> example [\n    1  // inside\n]", "c3"),
        "|> example [\n    1  // inside\n] |> via \"proptastic: c3\""
    );
}

#[test]
fn a_pipeline_on_one_line_is_broken_before_its_first_pipe() {
    let source = "let ``reverses`` () =\n    forAll (lists (integers ())) |> check (fun xs -> \
                  Assert.Equal(xs, rev (rev xs)))\n";
    let pinned = insert(source, 2, "|> example [ 0; 1 ]", "c4").unwrap();
    assert_eq!(pinned.line, 3);
    assert_eq!(
        pinned.text,
        "let ``reverses`` () =\n    forAll (lists (integers ()))\n    |> example [ 0; 1 ] |> via \
         \"proptastic: c4\"\n    |> check (fun xs -> Assert.Equal(xs, rev (rev xs)))\n"
    );
    let bare = "\tforAll xs |> check ignore\r\n";
    let broken = insert(bare, 1, "|> example 1", "c5").unwrap();
    assert_eq!(
        broken.text,
        "\tforAll xs\r\n\t|> example 1 |> via \"proptastic: c5\"\r\n\t|> check ignore\r\n"
    );
    let assigned = "    let p = forAll xs |> check ignore\n";
    assert_eq!(
        insert(assigned, 1, "|> example 1", "c6").unwrap().text,
        "    let p = forAll xs\n            |> example 1 |> via \"proptastic: c6\"\n            |> \
         check ignore\n"
    );
    assert_eq!(
        insert("    forAll xs\n", 1, "|> example 1", "c7"),
        Err(Refused::OneLine)
    );
    assert_eq!(
        insert(
            "    forAll (xs,\n        ys)\n    |> check ignore\n",
            1,
            PIN,
            "c8"
        ),
        Err(Refused::SpansLines)
    );
}

#[test]
fn forall_is_found_as_a_word_of_its_own() {
    assert_eq!(call_at("    forAll (xs)"), Some(10));
    assert_eq!(call_at("forAll(xs)"), Some(6));
    assert_eq!(call_at("    forAllOf w xs"), None);
    assert_eq!(call_at("    Domain.forAll xs"), None);
    assert_eq!(call_at("    myforAll xs"), None);
    assert_eq!(call_at("    forAll"), None);
    assert_eq!(call_at("    x_forAll xs |> forAll (ys)"), Some(25));
}

#[test]
fn a_pin_changed_since_or_marked_for_another_isnt_found() {
    let pinned = insert(BILL, 5, PIN, "c8f834ece").unwrap().text;
    assert_eq!(find(&pinned, "c00000000"), None);
    let unclosed = pinned.replace("2) |> via", "2 |> via");
    assert_eq!(find(&unclosed, "c8f834ece"), None);
    let trailing = pinned.replace("c8f834ece\"", "c8f834ece\" |> tries 3");
    assert_eq!(find(&trailing, "c8f834ece"), None);
    let noted = pinned.replace("c8f834ece\"", "c8f834ece\"  // kept");
    assert!(find(&noted, "c8f834ece").is_some());
    let unpinned = pinned.replace("|> example (", "|> tries (");
    assert_eq!(find(&unpinned, "c8f834ece"), None);
    assert_eq!(remove(BILL, "c8f834ece"), None);
}

#[test]
fn brackets_are_counted_outside_strings() {
    assert_eq!(depth_after("[ \"(\" ; '", 0), 1);
    assert_eq!(depth_after("\"a\\\"]\" ]", 1), 0);
    assert_eq!(depth_after("{ ( [", 0), 3);
    assert_eq!(depth_after(") ]", 0), 0);
    assert_eq!(depth_after("[ \"\\\"\" ]", 0), 0);
}
