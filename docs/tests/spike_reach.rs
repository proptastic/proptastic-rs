//! Spike: how often a sparse failure shrinks to the nearest failing input, over seeds.

use std::fmt::Write as _;
use std::panic::{AssertUnwindSafe, catch_unwind};

use jiff::ToSpan;
use jiff::civil::Date;
use proptastic::{dates, for_all, integers};

fn seeds() -> u64 {
    std::env::var("SPIKE_SEEDS").ok().and_then(|said| said.parse().ok()).unwrap_or(300)
}

fn found(message: &str, name: &str) -> String {
    let key = format!("counterexample: {name} = ");
    message
        .find(&key)
        .map(|at| message[at + key.len()..].split_whitespace().next().unwrap_or("").to_owned())
        .unwrap_or_else(|| "passed".to_owned())
}

fn message(payload: &Box<dyn std::any::Any + Send>) -> String {
    payload
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| payload.downcast_ref::<&str>().map(|said| (*said).to_owned()))
        .unwrap_or_default()
}

#[test]
#[proptastic::property]
fn a_month_on_and_back_is_the_same_day() {
    std::panic::set_hook(Box::new(|_| {}));
    let mut lines = String::new();
    let (mut reached, mut failing, mut runs) = (0, 0, 0u64);
    for seed in 1..=seeds() {
        let outcome = catch_unwind(AssertUnwindSafe(|| {
            for_all(dates::<Date>()).seed(seed).check(|day| {
                let back = day + 1.month() - 1.month();
                assert_eq!(day, back);
            });
        }));
        let day = outcome.err().map_or_else(|| "passed".to_owned(), |p| found(&message(&p), "day"));
        if day != "passed" {
            failing += 1;
            runs += u64::from(proptastic::spike_last_runs());
        }
        if day == "2001-01-29" {
            reached += 1;
        }
        writeln!(lines, "{seed} {day} runs={}", proptastic::spike_last_runs()).unwrap();
    }
    writeln!(lines, "reached {reached}/{failing} mean runs {}", runs / failing.max(1)).unwrap();
    std::fs::write(std::env::var("SPIKE_OUT").unwrap_or("/tmp/rs-reach.txt".into()), lines).unwrap();
}

#[test]
#[proptastic::property]
fn edge_values_of_your_own_find_what_the_range_misses() {
    std::panic::set_hook(Box::new(|_| {}));
    let mut lines = String::new();
    let (mut reached, mut failing, mut runs) = (0, 0, 0u64);
    for seed in 1..=seeds() {
        let outcome = catch_unwind(AssertUnwindSafe(|| {
            for_all(integers::<i32>().at_least(1).at_most(3000)).seed(seed).tries(10_000).check(|year| {
                let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
                let forgetting = year % 4 == 0 && year % 100 != 0;
                assert_eq!(leap, forgetting);
            });
        }));
        let year = outcome.err().map_or_else(|| "passed".to_owned(), |p| found(&message(&p), "year"));
        if year != "passed" {
            failing += 1;
            runs += u64::from(proptastic::spike_last_runs());
        }
        if year == "400" {
            reached += 1;
        }
        writeln!(lines, "{seed} {year} runs={}", proptastic::spike_last_runs()).unwrap();
    }
    writeln!(lines, "reached {reached}/{failing} mean runs {}", runs / failing.max(1)).unwrap();
    std::fs::write(std::env::var("SPIKE_OUT2").unwrap_or("/tmp/rs-century.txt".into()), lines).unwrap();
}
