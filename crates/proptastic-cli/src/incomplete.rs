//! The `require` labels a pass couldn't tell at its last look (decision 107), as every format says
//! them: word for word as the library's own `incomplete:` and `leaning:` lines do, worked from the
//! numbers in the pass's event.

use proptastic_files::events::{Incomplete, Leans, Passed};

use crate::how_sure::exact;
use crate::summary::{Report, count, grouped, thousands};

/// The labels `passed` couldn't tell, in the order asked for; none when it told every one.
fn labels(passed: &Passed) -> &[Incomplete] {
    passed.incomplete.as_deref().unwrap_or_default()
}

/// What a pass's own line says: `incomplete: "one in eleven", "two"`; nothing when every label
/// was told.
pub fn on_the_pass(passed: &Passed) -> Option<String> {
    let quoted: Vec<String> = labels(passed)
        .iter()
        .map(|label| format!("\"{}\"", label.label))
        .collect();
    (!quoted.is_empty()).then(|| format!("incomplete: {}", quoted.join(", ")))
}

/// The properties that passed with a label untold, by the manifest's ids.
pub fn ids(report: &Report) -> Vec<&str> {
    report
        .passed
        .iter()
        .filter(|(_, passed)| !labels(passed).is_empty())
        .map(|(id, _)| id.as_str())
        .collect()
}

/// A line for each label untold: `incomplete: A#b's "one in eleven" in 581 of 6,400 tries (9.08%),
/// needs 10%: neither way yet; a call needs 1 in 1,000,000,000`.
pub fn said(report: &Report) -> Vec<String> {
    report
        .passed
        .iter()
        .flat_map(|(_, passed)| {
            labels(passed)
                .iter()
                .map(|label| line(&passed.stamp.property, label))
        })
        .collect()
}

fn line(property: &str, label: &Incomplete) -> String {
    #[expect(
        clippy::cast_precision_loss,
        reason = "a count of tries is far below 2^52, where a double holds it exactly"
    )]
    let share = label.held as f64 / label.tries as f64;
    format!(
        "incomplete: {property}'s \"{}\" in {} of {} ({}%), needs {}%: {}",
        label.label,
        thousands(label.held),
        count(label.tries, "try", "tries"),
        exact(share),
        exact(label.needs / 100.0),
        leaning(label)
    )
}

/// Which way `label` leans, and how sure the tries got of it: `too rare, wrong at most 1 time in
/// 2,100; a call needs 1 in 1,000,000,000`.
fn leaning(label: &Incomplete) -> String {
    let needs = format!("a call needs 1 in {}", times(label.certainty));
    let wrong = || format!("wrong at most 1 time in {}", times(label.chance));
    match label.leans {
        Leans::TooRare => format!("too rare, {}; {needs}", wrong()),
        Leans::Enough => format!("enough, {}; {needs}", wrong()),
        Leans::Neither => format!("neither way yet; {needs}"),
    }
}

/// How many times `1 / chance` is, to two figures with thousands grouped, rounded down so it never
/// overstates: 1/2,150 is `2,100`. Worked from the chance's shortest digits, as the library does.
fn times(chance: f64) -> String {
    let shortest = format!("{chance:e}");
    let (mantissa, power) = shortest.split_once('e').unwrap_or((&shortest, "0"));
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let length = u32::try_from(digits.len()).unwrap_or(1);
    // Zero has no `1 / chance`. The library never writes it, but a file read may hold it.
    let digits = digits.parse::<u128>().unwrap_or(1).max(1);
    let power = power.parse::<i32>().unwrap_or(0);
    // Above 10 and at most 100: the first two figures.
    let mut two = 10_u128.pow(length + 1) / digits;
    let mut shift = -power - 2;
    if two >= 100 {
        two /= 10;
        shift += 1;
    }
    match usize::try_from(shift) {
        Ok(zeros) => grouped(&format!("{two}{}", "0".repeat(zeros))),
        Err(_) => (two / 10).to_string(),
    }
}

#[cfg(test)]
mod tests;
