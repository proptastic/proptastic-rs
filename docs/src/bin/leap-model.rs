//! The leap-year rule as a model, a process of its own that speaks proptastic's model protocol
//! (`proptastic::Model`): it names itself and its outcomes, then answers each year it's given,
//! `[2000]`, with whether it's a leap year and which case of the rule it is. With `cases`, the
//! outcomes are the rule's four cases, so a run fails unless each came up; without, leap and
//! common.

use std::io::{BufRead, Write};

// snippet: how-sure-cases
/// The rule's four cases: each one's name, what it is, and whether
/// it's a leap year.
const CASES: [(&str, &str, bool); 4] = [
    ("common", "not a multiple of 4", false),
    ("leap", "a multiple of 4, not of 100", true),
    ("century", "a multiple of 100, not of 400", false),
    ("every-400th", "a multiple of 400", true),
];

/// Which of the rule's cases `year` is, written as the rule is said.
fn decide(year: i64) -> (&'static str, &'static str, bool) {
    if year % 400 == 0 {
        CASES[3]
    } else if year % 100 == 0 {
        CASES[2]
    } else if year % 4 == 0 {
        CASES[1]
    } else {
        CASES[0]
    }
}
// end snippet

fn main() -> std::io::Result<()> {
    let by_case = std::env::args().nth(1).as_deref() == Some("cases");
    let outcomes: Vec<String> = if by_case {
        CASES
            .iter()
            .map(|(name, about, _)| format!(r#"{{"name":"{name}","about":"{about}"}}"#))
            .collect()
    } else {
        vec![
            r#"{"name":"leap","about":"a leap year"}"#.to_string(),
            r#"{"name":"common","about":"not a leap year"}"#.to_string(),
        ]
    };
    let mut out = std::io::stdout().lock();
    writeln!(
        out,
        r#"{{"model":"Calendar.is_leap","outcomes":[{}],"version":"1.0.0"}}"#,
        outcomes.join(",")
    )?;
    out.flush()?;
    for line in std::io::stdin().lock().lines() {
        let line = line?;
        let year = line
            .trim()
            .trim_start_matches('[')
            .trim_end_matches(']')
            .trim();
        let Ok(year) = year.parse::<i64>() else {
            writeln!(out, r#"{{"error":"a year, as [2000], not {line}"}}"#)?;
            out.flush()?;
            continue;
        };
        let (case, _, leap) = decide(year);
        let said = if by_case {
            case
        } else if leap {
            "leap"
        } else {
            "common"
        };
        writeln!(out, r#"{{"outcome":"{said}","answer":{leap}}}"#)?;
        out.flush()?;
    }
    Ok(())
}
