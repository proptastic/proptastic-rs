use super::*;
use crate::formats::{agent, finished};
use crate::summary::{Style, render};
use proptastic_files::events::{self, Event};

/// A pass whose event has `more` after its length: its `incomplete`, or nothing.
fn passed(property: &str, more: &str) -> Passed {
    let line = format!(
        r#"{{"schema":"proptastic.events/v1","edition":"java","reason":"property-passed","property":"{property}","run":"1","started":"2026-12-03T03:56:14.945Z","tries":6400,"discarded":0,"seed":"0x1","corpus":0,"profile":"local","statistics":{{"x":480}},"durationMs":26{more}}}"#
    );
    match events::parse(&line).unwrap() {
        Event::Passed(passed) => *passed,
        other => panic!("{other:?}"),
    }
}

/// One label's record, held on `held` of 6,400 tries.
fn label(name: &str, held: u64, leans: &str, chance: &str) -> String {
    format!(
        r#"{{"label":"{name}","held":{held},"tries":6400,"needs":10.0,"leans":"{leans}","chance":{chance},"certainty":1.0E-9}}"#
    )
}

fn report(labels: &[String]) -> Report {
    let more = format!(r#","incomplete":[{}]"#, labels.join(","));
    Report {
        passed: vec![
            ("A#b()".into(), passed("A#b", &more)),
            ("A#told()".into(), passed("A#told", "")),
        ],
        ran: "x".into(),
        ..Report::default()
    }
}

const NOTE: &str = "incomplete: A#b's \"x\" in 480 of 6,400 tries (7.5%), needs 10%: too rare, \
                    wrong at most 1 time in 2,100; a call needs 1 in 1,000,000,000";

#[test]
fn an_incomplete_label_is_said_every_way_a_run_answers() {
    let report = report(&[label("x", 480, "tooRare", "4.7E-4")]);
    let text = render(&report, Style::default());
    assert!(
        text.starts_with(
            " ✓ A#b     6,400 tries · seed 0x1 · incomplete: \"x\"\n ✓ A#told  6,400 tries · seed \
             0x1\n"
        ),
        "{text}"
    );
    assert!(text.ends_with(&format!("\n ! {NOTE}\n")), "{text}");
    assert_eq!(
        agent(&report, "0badc0de"),
        format!("proptastic: PASS · 0 failed, 2 passed of 2 properties\nnote: {NOTE}\nran: x\n")
    );
    assert_eq!(
        finished(&report, 0)["incomplete"],
        serde_json::json!(["A#b()"])
    );
}

/// `--concise` leaves out the passes' lines, so the `!` line is all that says it.
#[test]
fn a_concise_summary_still_says_what_is_incomplete() {
    let concise = Style {
        concise: true,
        ..Style::default()
    };
    let text = render(&report(&[label("x", 480, "tooRare", "4.7E-4")]), concise);
    assert!(text.contains(&format!("\n ! {NOTE}\n")), "{text}");
}

#[test]
fn a_run_that_told_every_label_says_nothing_of_it() {
    let report = Report {
        passed: vec![("A#told()".into(), passed("A#told", ""))],
        ..Report::default()
    };
    assert!(!render(&report, Style::default()).contains("incomplete"));
    assert!(!agent(&report, "0badc0de").contains("incomplete"));
    assert!(finished(&report, 0).get("incomplete").is_none());
}

#[test]
fn each_label_is_said_with_the_way_it_leans() {
    let report = report(&[
        label("one in eleven", 581, "neither", "1.0"),
        label("two", 620, "enough", "0.02"),
    ]);
    assert_eq!(
        on_the_pass(&report.passed[0].1).as_deref(),
        Some("incomplete: \"one in eleven\", \"two\"")
    );
    assert_eq!(
        said(&report),
        [
            "incomplete: A#b's \"one in eleven\" in 581 of 6,400 tries (9.08%), needs 10%: \
             neither way yet; a call needs 1 in 1,000,000,000",
            "incomplete: A#b's \"two\" in 620 of 6,400 tries (9.69%), needs 10%: enough, wrong at \
             most 1 time in 50; a call needs 1 in 1,000,000,000",
        ]
    );
    assert_eq!(ids(&report), ["A#b()"]);
}

#[test]
fn a_chance_is_one_in_so_many_to_two_figures_rounded_down() {
    assert_eq!(times(1.0 / 2_150.0), "2,100");
    assert_eq!(times(4.7e-4), "2,100");
    assert_eq!(times(1e-9), "1,000,000,000");
    assert_eq!(times(0.02), "50");
    assert_eq!(times(0.1), "10");
    assert_eq!(times(0.3), "3");
    assert_eq!(times(1.0), "1");
    // More than a u64 holds.
    assert_eq!(times(1e-21), "1,000,000,000,000,000,000,000");
    // Never written by the library, but a file read may hold it.
    assert_eq!(times(0.0), "1");
}
