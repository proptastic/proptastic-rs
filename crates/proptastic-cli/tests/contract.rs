//! proptastic's CLI keeps proptastic's contract, `proptastic.contract/v1`, which lives in the Java
//! repository (`contract/v1.json` in proptastic/proptastic). The repository is private, so the
//! contract is kept here as a copy, `contract/v1.json`, at the commit `contract/pin.json` names,
//! and `just pin-contract` moves it (`scripts/pin-contract.sh`).
//!
//! A stub until the CLI declares its commands (slice R2): this holds the copy to its pin, the CLI
//! to the settings' rule it will pass on (every setting a `PROPTASTIC_` variable), its help's first
//! and last lines and its exit codes. R2 checks the commands, options, environment, errors and
//! help sections against the contract, as mutastic-rs's `tests/contract.rs` does for mutastic.
#![expect(
    clippy::unwrap_used,
    reason = "a helper here asserts as the tests it serves do: a value that isn't there fails the test"
)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use proptastic_cli::Proptastic;
use regex::Regex;
use serde_json::Value;
use sha2::Digest;
use tastic_cli::commands::Declaring;

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &str) -> String {
    std::fs::read_to_string(repository().join(path))
        .unwrap_or_else(|error| panic!("{path}: {error}"))
}

fn pin() -> Value {
    serde_json::from_str(&read("contract/pin.json")).unwrap()
}

fn contract() -> Value {
    serde_json::from_str(&read("contract/v1.json")).unwrap()
}

#[test]
fn the_copy_is_the_contract_the_pin_names() {
    let pin = pin();
    let commit = pin["commit"].as_str().unwrap_or_default();
    let date = pin["date"].as_str().unwrap_or_default();
    assert!(
        commit.len() == 40 && commit.bytes().all(|byte| byte.is_ascii_hexdigit()),
        "contract/pin.json names a commit of 40 hex digits, not {commit:?}: just pin-contract"
    );
    assert!(
        date.len() == 20 && date.ends_with('Z'),
        "contract/pin.json has a UTC date, as 2026-12-03T01:27:07Z, not {date:?}"
    );
    let sum = format!("{:x}", sha2::Sha256::digest(read("contract/v1.json")));
    assert_eq!(
        pin["sha256"], sum,
        "contract/v1.json isn't the file contract/pin.json pins: move both with just pin-contract, \
         never edit the copy"
    );
    assert_eq!(contract()["schema"], "proptastic.contract/v1");
}

#[test]
fn every_setting_the_cli_passes_on_is_a_proptastic_variable() {
    let contract = contract();
    let variables: Vec<&str> = contract["settings"]["variables"]
        .as_array()
        .unwrap()
        .iter()
        .map(|setting| setting["variable"].as_str().unwrap())
        .collect();
    assert!(!variables.is_empty(), "the contract lists its settings");
    for variable in variables {
        let name = variable.strip_prefix("PROPTASTIC_").unwrap_or_default();
        assert!(
            !name.is_empty() && name.bytes().all(|b| b.is_ascii_uppercase() || b == b'_'),
            "{variable} isn't PROPTASTIC_ and a name in capitals, which run passes through as it is"
        );
    }
}

fn help(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_proptastic"))
        .args(args)
        .output()
        .unwrap()
}

/// `--help`'s first and last lines, its stream and exit, and `proptastic` alone's, as the
/// contract's `help` has them. Its sections and each command's help come with the commands (R2).
#[test]
fn the_help_starts_and_ends_as_the_contract_says() {
    let contract = contract();
    let top = &contract["help"]["top"];
    let asked = help(&["--help"]);
    assert_eq!(
        asked.status.code(),
        top["exit"].as_i64().map(|exit| exit as i32)
    );
    assert_eq!(top["stream"], "stdout");
    let text = String::from_utf8_lossy(&asked.stdout).into_owned();
    let first = Regex::new(top["first"].as_str().unwrap()).unwrap();
    let last = Regex::new(top["last"].as_str().unwrap()).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert!(first.is_match(lines[0]), "{}: {}", top["first"], lines[0]);
    assert!(
        last.is_match(lines[lines.len() - 1]),
        "{}: {text}",
        top["last"]
    );
    let width = contract["help"]["command"]["width"].as_u64().unwrap() as usize;
    for line in &lines {
        assert!(line.chars().count() <= width, "wider than {width}: {line}");
    }
    let none = &contract["help"]["none"];
    let bare = help(&[]);
    assert_eq!(
        bare.status.code(),
        none["exit"].as_i64().map(|exit| exit as i32)
    );
    assert_eq!(none["stream"], "stderr");
    assert_eq!(String::from_utf8_lossy(&bare.stderr), text);
}

/// Each exit code the help lists, with the contract's words for it, and none besides.
#[test]
fn the_exit_codes_are_the_contracts() {
    let contract = contract();
    let codes = contract["exitCodes"].as_object().unwrap();
    let declared = Proptastic::EXIT_CODES;
    let named: Vec<&str> = declared.iter().map(|code| code.name).collect();
    let listed: Vec<&str> = codes.keys().map(String::as_str).collect();
    assert_eq!(named, listed);
    for code in declared {
        assert_eq!(codes[code.name], code.meaning, "exit {}", code.name);
    }
}
