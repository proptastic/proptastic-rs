//! The contract's conformance scenarios (decision 113), each a property here, run alone in a
//! child process as `cargo test` runs it: its failure's report, after the check's own message, is
//! masked as the contract's masks say and compared with the scenario's, line for line.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use proptastic::{
    assume, booleans, domain_of, doubles, floats, for_all, integers, lists, step, steps, strings,
};
use regex::Regex;

/// Each scenario's id, and its property's test here.
pub const SCENARIOS: [(&str, &str); 12] = [
    ("C1", "conformance::c1"),
    ("C2", "conformance::c2"),
    ("C3", "conformance::c3"),
    ("C4", "conformance::c4"),
    ("C5", "conformance::c5"),
    ("C6", "conformance::c6"),
    ("C7", "conformance::c7"),
    ("C8", "conformance::c8"),
    ("C9", "conformance::c9"),
    ("C10", "conformance::c10"),
    ("C11", "conformance::c11"),
    ("C12", "conformance::c12"),
];

/// The masks this edition applies, in the contract's order: a new one fails until it's here.
pub const MASKS: [&str; 6] = ["test", "tries", "seed", "names", "pin", "facts"];

#[test]
#[ignore = "a conformance scenario, run by the contract test in a child process"]
fn c1() {
    for_all(lists(integers::<i32>())).seed(1).check(|xs| {
        let distinct: HashSet<&i32> = xs.iter().collect();
        assert_eq!(xs.len(), distinct.len(), "an element appears twice");
    });
}

#[test]
#[ignore = "a conformance scenario, run by the contract test in a child process"]
fn c2() {
    for_all(integers::<i32>())
        .seed(1)
        .check(|number| assert!(number < 100, "{number} isn't less than 100"));
}

#[test]
#[ignore = "a conformance scenario, run by the contract test in a child process"]
fn c3() {
    for_all(strings())
        .seed(1)
        .check(|text| assert!(text.chars().count() < 3, "{text:?} is too long"));
}

#[test]
#[ignore = "a conformance scenario, run by the contract test in a child process"]
fn c4() {
    for_all(booleans())
        .seed(1)
        .check(|flag| assert!(!flag, "the boolean is true"));
}

#[test]
#[ignore = "a conformance scenario, run by the contract test in a child process"]
fn c5() {
    for_all(integers::<i32>())
        .example(5)
        .seed(1)
        .check(|number| assert_ne!(number, 5, "the integer is 5"));
}

#[test]
#[ignore = "a conformance scenario, run by the contract test in a child process"]
fn c6() {
    for_all(lists(integers::<i32>())).seed(1).check(|xs| {
        let sum: i64 = xs.iter().map(|&x| i64::from(x)).sum();
        assert!(sum < 100, "the elements add up to {sum}");
    });
}

#[test]
#[ignore = "a conformance scenario, run by the contract test in a child process"]
fn c7() {
    for_all(doubles::<f64>())
        .seed(1)
        .check(|number| assert!(!number.is_infinite(), "{number} is infinite"));
}

#[test]
#[ignore = "a conformance scenario, run by the contract test in a child process"]
fn c8() {
    for_all(lists(doubles::<f64>()))
        .example(vec![
            1e-5,
            1e-4,
            0.001,
            9_999_999.0,
            1e7,
            0.300_000_000_000_000_04,
        ])
        .seed(1)
        .check(|numbers| assert!(numbers.is_empty(), "the list isn't empty"));
}

#[test]
#[ignore = "a conformance scenario, run by the contract test in a child process"]
fn c9() {
    for_all(lists(floats()))
        .example(vec![2.441_406_2e-4_f32, 1e-5, 1.4e-45, 1.677_721_6e7])
        .seed(1)
        .check(|numbers| assert!(numbers.is_empty(), "the list isn't empty"));
}

#[test]
#[ignore = "a conformance scenario, run by the contract test in a child process"]
fn c10() {
    for_all(lists(integers::<i32>().at_least(0).at_most(100)).of_size(5))
        .seed(1)
        .check(|waits| {
            let total: i32 = waits.iter().sum();
            assert!(total < 9, "the waits add up to {total}");
        });
}

/// C11: a step whose assume doesn't hold is skipped, and the run goes on past it.
#[test]
#[ignore = "a conformance scenario, run by the contract test in a child process"]
fn c11() {
    let adding = steps(|| 0_i32)
        .step("add", integers::<i32>(), |counter: &mut i32, amount| {
            assume(amount > 0);
            *counter += amount;
        })
        .invariant("stays below 2", |counter| *counter < 2);
    for_all(adding)
        .example([step("add", 0_i32), step("add", 1_i32), step("add", 1_i32)])
        .seed(1)
        .check();
}

/// C12: a version is made from a major and a minor number, so it's kept where only the minor
/// didn't matter.
#[test]
#[ignore = "a conformance scenario, run by the contract test in a child process"]
fn c12() {
    let part = || integers::<i32>().at_least(0).at_most(5);
    let versions = domain_of((part(), part()), |(major, minor)| {
        format!("{major}.{minor}")
    });
    for_all(lists(versions)).seed(1).check(|versions| {
        let all = versions.iter().all(|version| version.starts_with('0'));
        assert!(all, "a major above 0");
    });
}

/// The report the scenario `test` prints when it fails alone in a child process, its files in
/// `dir`: what its panic says after the check's own message.
pub fn reported(test: &str, dir: &Path) -> String {
    let mut command = Command::new(std::env::current_exe().unwrap());
    for (key, _) in std::env::vars_os() {
        let key = key.to_string_lossy().into_owned();
        let colour = [
            "NO_COLOR",
            "FORCE_COLOR",
            "CLICOLOR_FORCE",
            "CARGO_TERM_COLOR",
        ];
        if key.starts_with("PROPTASTIC_") || key.starts_with("NEXTEST") || colour.contains(&&*key) {
            command.env_remove(key);
        }
    }
    let output = command
        .args([test, "--exact", "--ignored", "--test-threads=1"])
        .env("CARGO_PKG_NAME", env!("CARGO_PKG_NAME"))
        .env("PROPTASTIC_DIR", dir)
        .env("PROPTASTIC_CORPUS", "off")
        .env("PROPTASTIC_REPLAY", "false")
        .env("RUST_BACKTRACE", "0")
        .output()
        .unwrap();
    let printed = String::from_utf8_lossy(&output.stdout);
    let after = printed.split_once("panicked at ").unwrap().1;
    let message = after.split_once(":\n").unwrap().1;
    let message = message
        .split_once("\nnote: run with `RUST_BACKTRACE")
        .unwrap()
        .0;
    message.split_once("\n\n").unwrap().1.to_string()
}

/// `report` with each of the contract's masks applied, in order, as lines.
pub fn masked(report: &str) -> Vec<String> {
    let test = Regex::new(r"^(?<test>\S+) failed ").unwrap();
    let tries = Regex::new(r" failed after (?<tries>1 try|[\d,]+ tries) ").unwrap();
    let seed = Regex::new(r"\(seed (?<seed>0x[0-9a-f]+)\)").unwrap();
    let name = Regex::new(r"(?<before>counterexample: |, )(?<name>[a-z][A-Za-z0-9_]*) = ").unwrap();
    let pin = Regex::new(r"^(?<key> *pin it: ).*$").unwrap();
    let dropped = Regex::new(r"^ *(?<key>rerun|failed at|saved): .*$").unwrap();
    unstacked(report)
        .iter()
        .filter(|line| !dropped.is_match(line))
        .map(|line| {
            let line = test.replace(line, "<test> failed ");
            let line = tries.replace(&line, " failed after <tries> ");
            let line = seed.replace(&line, "(seed <seed>)");
            let line = name.replace_all(&line, "${before}");
            pin.replace(&line, "${key}<pin>").into_owned()
        })
        .collect()
}

/// `report`'s lines, each stacked fact's value, the lines indented under its key, put on the
/// key's line, as a fact that fits is printed: so the masks see a fact one way, stacked or not.
fn unstacked(report: &str) -> Vec<String> {
    let stacked = Regex::new(r"^(?<indent> *)(?<key>pin it|rerun|failed at|saved):$").unwrap();
    let mut lines: Vec<String> = Vec::new();
    let mut stacked_at: Option<usize> = None;
    for line in report.lines() {
        let indent = line.len() - line.trim_start().len();
        if let (Some(at), Some(last)) = (stacked_at, lines.last_mut()) {
            if indent > at {
                last.push(' ');
                last.push_str(line.trim());
                continue;
            }
        }
        stacked_at = stacked.captures(line).map(|found| found["indent"].len());
        lines.push(line.to_string());
    }
    lines
}

/// A fresh directory for the scenario `id`'s files.
pub fn scratch(id: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "proptastic-conformance-{id}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}
