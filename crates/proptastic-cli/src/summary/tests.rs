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
fn a_property_named_that_didnt_run_blames_the_runners_filter_before_the_manifest() {
    let named = |missing: &[&str], concise: bool| {
        let report = Report {
            missing: missing.iter().map(|id| (*id).to_string()).collect(),
            ran: "./mvnw test -Dtest='A#a+b+c'".into(),
            named: true,
            ..Report::default()
        };
        render(
            &report,
            Style {
                concise,
                ..Style::default()
            },
        )
    };
    let one = " ! didn't run: A#b(). The test runner selected no test for it, though the \
               manifest has it, so the filter proptastic made from its id names its test \
               otherwise than the runner does. If it's gone or renamed instead, delete the \
               manifest, properties.json, and run again to register the properties afresh.\n";
    assert_eq!(
        named(&["A#b()"], false),
        format!(" Properties  none ran\n        Ran  ./mvnw test -Dtest='A#a+b+c'\n\n{one}")
    );
    assert!(named(&["A#b()"], true).ends_with(one));
    let two = named(&["A#b()", "A#c()"], false);
    assert!(
        two.ends_with(
            " ! didn't run: A#b() and A#c(). The test runner selected no test for them, though \
             the manifest has them, so the filters proptastic made from their ids name their \
             tests otherwise than the runner does. If they're gone or renamed instead, delete \
             the manifest, properties.json, and run again to register the properties afresh.\n"
        ),
        "{two}"
    );
}

#[test]
fn a_property_that_ended_before_its_tries_is_said_so_and_not_gone() {
    let report = Report {
        missing: vec!["A#b()".into(), "A#gone()".into()],
        ended: vec!["A#b()".into()],
        ran: "gradle test".into(),
        ..Report::default()
    };
    assert_eq!(
        render(&report, Style::default()),
        " Properties  none ran\n        Ran  gradle test\n\n ! A#b() gave no result: it \
         started, but failed a health check, gave up or was stopped before its tries were done. \
         The build's output says which.\n\n ! didn't run: A#gone(). The manifest has it, but the \
         build ran no test by that name: if it's gone or renamed, delete the manifest, \
         properties.json, and run again to register the properties afresh.\n"
    );
    assert_eq!(
        ended(&["A#b()".into(), "A#c()".into()]),
        "A#b() and A#c() gave no result: each started, but failed a health check, gave up or was \
         stopped before its tries were done. The build's output says which."
    );
}

#[test]
fn a_property_whose_binary_the_build_didnt_make_is_said_so_and_not_gone() {
    let time = |path: &str| {
        (
            format!("time::integration {path}"),
            "time::integration".to_string(),
        )
    };
    let two = [time("properties::a"), time("properties::b")];
    let built = ["time".to_string(), "time::tests".to_string()];
    let warning = unmade(&two, &built);
    assert_eq!(
        warning,
        "time::integration properties::a and time::integration properties::b didn't run: the \
         manifest names their test binary time::integration, and the build made none by that \
         name, only time and time::tests."
    );
    let report = Report {
        missing: vec![
            two[0].0.clone(),
            two[1].0.clone(),
            "hexyl tests::gone".into(),
        ],
        unmade: vec![two[0].0.clone(), two[1].0.clone()],
        warnings: vec![warning.clone()],
        ran: "cargo test".into(),
        ..Report::default()
    };
    assert_eq!(
        render(&report, Style::default()),
        format!(
            " Properties  none ran\n        Ran  cargo test\n\n ! {warning}\n\n ! didn't run: \
             hexyl tests::gone. The manifest has it, but the build ran no test by that name: if \
             it's gone or renamed, delete the manifest, properties.json, and run again to \
             register the properties afresh.\n"
        )
    );
    let apart = [
        time("a"),
        ("hexyl tests::b".into(), "hexyl::bin/hexyl".into()),
    ];
    assert_eq!(
        unmade(&apart[..1], &[]),
        "time::integration a didn't run: the manifest names its test binary time::integration, \
         and the build made no test binary."
    );
    assert_eq!(
        unmade(&apart, &built[..1]),
        "time::integration a and hexyl tests::b didn't run: the manifest names their test \
         binaries time::integration and hexyl::bin/hexyl, and the build made none by those \
         names, only time."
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

const RERUN: &str = "proptastic run --only='shop.\\\"Cart\\\"Test#totals()' --seed=0x5eed";

/// A failure whose rerun line is `rerun`, as an event's line writes it, in its rendered report.
fn rerun_by(rerun: &str) -> String {
    ON_AN_EXAMPLE.replace(
        r#""rendered":"""#,
        &format!(r#""rendered":"totals failed\n  rerun: {rerun}","rerun":"{rerun}""#),
    )
}

fn hosted(typed_host: Option<&str>, line: &str) -> Report {
    let mut report = Report {
        failed: vec![("shop.CartTest#totals()".into(), failed(line))],
        events: [("shop.CartTest#totals()".to_string(), line.to_string())].into(),
        lines: vec!["another".into(), line.to_string()],
        typed_host: typed_host.map(str::to_string),
        ..Report::default()
    };
    report.hosted();
    report
}

#[test]
fn a_host_typed_is_given_in_each_rerun_line_so_it_runs_as_printed() {
    let line = rerun_by(RERUN);
    let report = hosted(Some("xcode"), &line);
    let now = "proptastic run --host=xcode --only='shop.\"Cart\"Test#totals()' --seed=0x5eed";
    let failed = &report.failed[0].1;
    assert_eq!(failed.rerun.as_deref(), Some(now));
    assert_eq!(failed.rendered, format!("totals failed\n  rerun: {now}"));
    let edited = line.replace(
        "proptastic run --only",
        "proptastic run --host=xcode --only",
    );
    assert_ne!(edited, line);
    assert_eq!(report.events["shop.CartTest#totals()"], edited);
    assert_eq!(report.lines, ["another".to_string(), edited]);
    let written = events::parse(&report.lines[1]).unwrap();
    let Event::Failed(written) = written else {
        panic!("{written:?}")
    };
    assert_eq!(written.rerun.as_deref(), Some(now));
}

#[test]
fn with_no_host_typed_or_another_commands_line_the_rerun_is_left_as_written() {
    let line = rerun_by(RERUN);
    let report = hosted(None, &line);
    assert_eq!(report.failed[0].1, failed(&line));
    assert_eq!(report.events["shop.CartTest#totals()"], line);
    for other in [
        "./gradlew proptasticRun -Pproptastic.only='A#b()'",
        "proptastic runs --only='A#b()'",
    ] {
        let line = rerun_by(other);
        let report = hosted(Some("maven"), &line);
        assert_eq!(report.failed[0].1, failed(&line), "{other}");
        assert_eq!(report.lines[1], line, "{other}");
    }
}

#[test]
fn a_failure_with_no_rerun_line_is_run_again_on_the_host_typed() {
    let report = hosted(Some("maven"), ON_AN_EXAMPLE);
    assert_eq!(report.failed[0].1.rerun, None);
    let text = render(&report, Style::default());
    assert!(
        text.contains("    rerun: proptastic run --host=maven --only='shop.CartTest#totals()'\n"),
        "{text}"
    );
    assert!(text.contains(" Next: proptastic run --host=maven --only='shop.CartTest#totals()'\n"));
}

fn passed(line: &str) -> Passed {
    match events::parse(line).unwrap() {
        Event::Passed(passed) => *passed,
        other => panic!("{other:?}"),
    }
}

const COUNTED: &str = r#"{"schema":"proptastic.events/v1","edition":"csharp","reason":"property-passed","property":"PropertyTests#RomanReadsBack","run":"9f46ef343cff340b","started":"2026-12-25T13:35:24.983Z","tries":100,"discarded":0,"seed":"0x1","corpus":0,"profile":"local","statistics":{"long numeral":18,"short":82},"durationMs":15}"#;

/// `--statistics` says what each property counted, from its event, concise or not, as the
/// test's own output is hidden on a pass; without it, or with nothing counted, nothing is said.
#[test]
fn statistics_say_each_propertys_counts_from_its_event() {
    let report = Report {
        passed: vec![(
            "Humanizer.Tests.PropertyTests#RomanReadsBack".into(),
            passed(COUNTED),
        )],
        ..Report::default()
    };
    let asked = Style {
        concise: true,
        statistics: true,
        ..Style::default()
    };
    let text = render(&report, asked);
    assert!(
        text.contains(" Classified ")
            && text.contains(
                "\n  PropertyTests#RomanReadsBack  long numeral 18 (18%) · short 82 (82%)\n"
            ),
        "{text}"
    );
    assert!(!render(&report, Style::default()).contains("Classified"));
    let counting =
        ON_AN_EXAMPLE.replace(r#""example":2,"#, r#""tries":10,"statistics":{"edge":5},"#);
    let report = Report {
        failed: vec![("shop.CartTest#totals()".into(), failed(&counting))],
        ..Report::default()
    };
    let text = render(&report, asked);
    assert!(
        text.contains("\n  CartTest#totals  edge 5 (50%)\n"),
        "{text}"
    );
    let none = COUNTED.replace(r#"{"long numeral":18,"short":82}"#, "{}");
    let report = Report {
        passed: vec![("A#b".into(), passed(&none))],
        ..Report::default()
    };
    assert!(!render(&report, asked).contains("Classified"));
}

/// The classified lines align on the longest name and end with a blank line before what
/// follows; a failure that counted nothing is left out of them.
#[test]
fn statistics_align_and_end_their_section() {
    let asked = Style {
        concise: true,
        statistics: true,
        ..Style::default()
    };
    let short = COUNTED
        .replace("PropertyTests#RomanReadsBack", "A#b")
        .replace(r#"{"long numeral":18,"short":82}"#, r#"{"x":1}"#);
    let report = Report {
        passed: vec![
            (
                "Humanizer.Tests.PropertyTests#RomanReadsBack".into(),
                passed(COUNTED),
            ),
            ("A#b".into(), passed(&short)),
        ],
        failed: vec![("shop.CartTest#totals()".into(), failed(ON_AN_EXAMPLE))],
        ..Report::default()
    };
    let text = render(&report, asked);
    assert!(
        text.contains(&format!(
            "\n\n  PropertyTests#RomanReadsBack  long numeral 18 (18%) · short 82 (82%)\n  A#b{}  x 1 \
             (1%)\n\n Failed ",
            " ".repeat(25)
        )),
        "{text}"
    );
}

const ENDED: &str =
    include_str!("../../../proptastic-files/tests/fixtures/events/failed-a-health-check.json");

/// A failed health check, whose rerun line is `rerun`.
fn with_none(rerun: &str) -> (String, Inconclusive) {
    let line = ENDED.replace(
        "PROPTASTIC_SEED=0x5eed ./gradlew test --tests 'SortTest.evens'",
        rerun,
    );
    let ended = events::inconclusive(line.trim()).unwrap().unwrap();
    ("SortTest#evens()".into(), ended)
}

#[test]
fn a_failure_with_no_counterexample_has_a_card_of_its_message_and_counts() {
    let report = Report {
        inconclusive: vec![with_none(
            "proptastic run --only='SortTest#evens()' --seed=0x5eed",
        )],
        ..Report::default()
    };
    let text = render(&report, Style::default());
    for said in [
        "  ✗ SortTest#evens  failed with no counterexample\n    evens failed a health check (seed \
         0x5eed)\n      filter: 91 of the first 100 tries were discarded, over 3 in 4\n",
        "1 failed",
        "\n\n Next: proptastic run --only='SortTest#evens()' --seed=0x5eed\n",
    ] {
        assert!(text.contains(said), "{said}\n{text}");
    }
}

#[test]
fn a_counterexample_is_what_to_run_next_before_a_failure_with_none() {
    let report = Report {
        failed: vec![("shop.CartTest#totals()".into(), failed(ON_AN_EXAMPLE))],
        inconclusive: vec![with_none(
            "proptastic run --only='SortTest#evens()' --seed=0x5eed",
        )],
        ..Report::default()
    };
    let text = render(&report, Style::default());
    assert!(text.contains("2 failed"), "{text}");
    assert!(text.contains(" Next: proptastic run --only='shop.CartTest#totals()'\n"));
    assert_eq!(report.failures(), 2);
    assert!(report.printed().contains("evens failed a health check"));
}

#[test]
fn a_host_typed_is_given_in_the_rerun_of_a_failure_with_no_counterexample() {
    let mut report = Report {
        inconclusive: vec![with_none(
            "proptastic run --only='SortTest#evens()' --seed=0x5eed",
        )],
        typed_host: Some("maven".into()),
        ..Report::default()
    };
    report.hosted();
    let now = "proptastic run --host=maven --only='SortTest#evens()' --seed=0x5eed";
    let ended = &report.inconclusive[0].1;
    assert_eq!(ended.rerun.as_deref(), Some(now));
    assert!(ended.rendered.contains(&format!("rerun: {now}\n")));
}

#[test]
fn a_failure_whose_message_has_no_rerun_line_has_one_under_it() {
    let line = "proptastic run --only='SortTest#evens()' --seed=0x5eed";
    let (id, said) = with_none(line);
    let gave_up = Inconclusive {
        rendered: "proptastic: evens gave up after 1,001 tries".into(),
        ..said.clone()
    };
    let text = |ended: Inconclusive| {
        let report = Report {
            inconclusive: vec![(id.clone(), ended)],
            ..Report::default()
        };
        render(&report, Style::default())
    };
    let under = format!("1,001 tries\n\n    rerun: {line}\n");
    assert!(text(gave_up.clone()).contains(&under), "{}", text(gave_up));
    // Once in the message, and once as what to run next.
    assert_eq!(text(said).matches(line).count(), 2);
}
