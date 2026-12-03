//! proptastic's CLI keeps proptastic's contract, `proptastic.contract/v1`, which lives in the Java
//! repository (`contract/v1.json` in proptastic/proptastic). The repository is private, so the
//! contract is kept here as a copy, `contract/v1.json`, at the commit `contract/pin.json` names,
//! and `just pin-contract` moves it (`scripts/pin-contract.sh`).
//!
//! A stub until the contract has a CLI section (slice C1): this holds the copy to its pin, and the
//! CLI to the settings' rule it will pass on, every setting a `PROPTASTIC_` variable. Once the
//! contract declares the commands, options, exit codes and errors, this checks the CLI's
//! declarations against them, as mutastic-rs's `tests/contract.rs` does for mutastic.
#![expect(
    clippy::unwrap_used,
    reason = "a helper here asserts as the tests it serves do: a value that isn't there fails the test"
)]

use std::path::{Path, PathBuf};

use serde_json::Value;
use sha2::Digest;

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

#[test]
fn the_cli_section_is_still_to_come() {
    let contract = contract();
    for section in ["commands", "options", "exitCodes", "errors", "help"] {
        assert!(
            contract.get(section).is_none(),
            "the contract has a CLI section now (`{section}`, slice C1): check the CLI's \
             declarations against it here, and drop this"
        );
    }
}
