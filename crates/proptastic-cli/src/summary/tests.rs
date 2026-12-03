use super::*;
use proptastic_files::events::{self, Event};

fn failed(line: &str) -> Failed {
    match events::parse(line).unwrap() {
        Event::Failed(failed) => *failed,
        other => panic!("{other:?}"),
    }
}

const ON_AN_EXAMPLE: &str = r#"{"schema":"proptastic.events/v1","edition":"java","reason":"property-failed","property":"CartTest#totals","run":"6bc3ab779dec2ae6","started":"2026-12-03T03:56:14.945Z","example":2,"shrunk":false,"flaky":true,"counterexample":{"text":"cart = []","values":[]},"assertion":"expected: <0>\nbut was: <1>","rendered":""}"#;

#[test]
fn a_pinned_example_failing_is_said_with_a_rerun_by_its_id() {
    let report = Report {
        failed: vec![("shop.CartTest#totals()".into(), failed(ON_AN_EXAMPLE))],
        ran: "./gradlew test --rerun".into(),
        ..Report::default()
    };
    let text = render(&report, Style::default());
    assert!(
        text.contains(
            "  ✗ CartTest#totals  example 2 failed · flaky: it passed when run again\n    \
             expected: <0>\n    but was: <1>\n\n    rerun: proptastic run \
             --only='shop.CartTest#totals()'\n"
        ),
        "{text}"
    );
    assert!(text.contains(" Next: proptastic run --only='shop.CartTest#totals()'\n"));
}

#[test]
fn a_failure_with_neither_id_nor_example_is_said_to_have_failed() {
    let bare = ON_AN_EXAMPLE.replace(r#""example":2,"#, "").replace(
        r#""assertion":"expected: <0>\nbut was: <1>""#,
        r#""assertion":null"#,
    );
    let report = Report {
        failed: vec![("CartTest#totals()".into(), failed(&bare))],
        ..Report::default()
    };
    let text = render(&report, Style::default());
    assert!(
        text.contains("  ✗ CartTest#totals  failed · flaky"),
        "{text}"
    );
}

#[test]
fn nothing_found_says_none_ran_with_the_properties_missing_and_registers_nothing() {
    let report = Report {
        missing: vec!["A#b()".into(), "A#c()".into()],
        ran: "gradle test".into(),
        registered: Some(0),
        ..Report::default()
    };
    assert_eq!(
        render(&report, Style::default()),
        " Properties  none ran\n        Ran  gradle test\n\n ! didn't run: A#b() and A#c(). The \
         manifest has them, but the build ran no test by those names: if they're gone or \
         renamed, delete the manifest, properties.json, and run again to register the \
         properties afresh.\n"
    );
}

#[test]
fn a_count_has_its_thousands_separated() {
    assert_eq!(thousands(0u64), "0");
    assert_eq!(thousands(999u64), "999");
    assert_eq!(thousands(1000u64), "1,000");
    assert_eq!(thousands(2_100_000u64), "2,100,000");
    assert_eq!(count(1000, "try", "tries"), "1,000 tries");
}

#[test]
fn a_count_of_one_is_singular() {
    assert_eq!(count(1, "try", "tries"), "1 try");
    assert_eq!(count(0, "try", "tries"), "0 tries");
}
