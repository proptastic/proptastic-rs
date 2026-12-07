//! The contract's copy and its pin, read: shared by the contract's unit tests, `tests/contract.rs`,
//! and its end-to-end ones, `tests/e2e/contract.rs`.
#![allow(
    dead_code,
    reason = "each test crate that has this module uses only some of it"
)]

use std::path::{Path, PathBuf};

use serde_json::Value;
pub fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

pub fn read(path: &str) -> String {
    std::fs::read_to_string(repository().join(path))
        .unwrap_or_else(|error| panic!("{path}: {error}"))
}

pub fn pin() -> Value {
    serde_json::from_str(&read("contract/pin.json")).unwrap()
}

pub fn contract() -> Value {
    serde_json::from_str(&read("contract/v1.json")).unwrap()
}

pub fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
}

pub fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .map(|items| items.iter().map(|item| text(item).to_string()).collect())
        .unwrap_or_default()
}
