//! The events, `proptastic.events/v1`: each property's last event, one JSON line, in
//! `events/<name>.json` in proptastic's directory ([`crate::name`]), replaced by the next run's.
//! The library writes `property-passed` and `property-failed`; the CLI writes `run-failed` as the
//! last line of its output, which is read here too, for the tests and for a tool reading the CLI.
//!
//! Each of the library's events is stamped with its run, 16 hex digits the test process draws
//! once, and when the property started. An event is the CLI's run's when it started at or after
//! the CLI started the host ([`Event::started_since`]), never by a file's time (decision 61).
//!
//! Within v1 events only gain fields and reasons: a field this doesn't know is ignored, and an
//! event with a reason it doesn't know is [`Event::Other`], as the schema asks of a reader.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::Error;
use crate::manifest::{At, Edition, Profile};
use crate::time::Instant;

/// The format and its major version.
pub const SCHEMA: &str = "proptastic.events/v1";

/// The events' directory, in proptastic's directory.
pub const DIR: &str = "events";

/// One event, by its reason.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// `property-passed`.
    Passed(Box<Passed>),
    /// `property-failed`.
    Failed(Box<Failed>),
    /// `run-failed`, the CLI's.
    RunFailed(Box<RunFailed>),
    /// An event with a reason this proptastic doesn't know, which a later v1 may add.
    Other { reason: String },
}

/// What every one of the library's events carries: the property, the run, and when it started.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stamp {
    pub edition: Edition,
    /// The property as a failure's header names it: `SortTest#sortKeepsSize`. Its exact id is
    /// the manifest's.
    pub property: String,
    /// The run's stamp, 16 hex digits, the same in every event one test process writes.
    pub run: String,
    /// When the property started, in UTC to the millisecond: `2026-12-02T21:24:13.120Z`.
    pub started: String,
}

impl Stamp {
    /// When the property started; `None` when `started` isn't a moment in UTC.
    pub fn started(&self) -> Option<Instant> {
        Instant::parse(&self.started)
    }
}

/// The property passed: its examples, its saved counterexample and corpus, then its random tries.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Passed {
    #[serde(flatten)]
    pub stamp: Stamp,
    /// The tries it passed, corpus entries among them, examples not.
    pub tries: u64,
    /// Tries a filter or `assume` threw away.
    pub discarded: u64,
    pub seed: String,
    /// Corpus entries it ran.
    pub corpus: u64,
    pub profile: Profile,
    /// The time budget, as said (`2s`), when it ran out before the tries did.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub budget: Option<String>,
    /// What `classify` counted: each label, and the tries it held on.
    pub statistics: BTreeMap<String, u64>,
    /// The sizes the counted tries drew (decision 100), by each sized draw's name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sizes: Option<BTreeMap<String, Sizes>>,
    /// Each `target` label's best score, `""` for a score with no label.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub targets: Option<BTreeMap<String, f64>>,
    pub duration_ms: u64,
    /// What the `how sure:` line is worked from; absent when no try was drawn at random.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub how_sure: Option<HowSure>,
    /// The model or spec it followed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<Model>,
    /// Each of the model's outcomes, or a spec's actions, with what the tries reached.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outcomes: Option<Vec<Outcome>>,
}

/// The 50th, 90th and 99th percentiles, by nearest rank, of a sized draw's sizes (decision 100).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sizes {
    pub p50: u64,
    pub p90: u64,
    pub p99: u64,
}

/// What the `how sure:` line is worked from (decision 41).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HowSure {
    /// The tries or runs drawn at random, none failing.
    pub passed: u64,
    /// What was counted: `tries`, `runs` or `threadedRuns`.
    pub unit: String,
    /// The share of what's drawn this way that may fail, at 95% confidence.
    pub bound: f64,
}

/// The model or spec a property followed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Model {
    pub name: String,
    /// Its version, `None` when it has none.
    pub version: Option<String>,
    /// `Lean`, `command`, or `TLA+` for a spec.
    pub kind: String,
    /// The theorems the model says it proved, in its order.
    pub proved: Vec<String>,
}

/// One of a model's outcomes, or a spec's actions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Outcome {
    pub name: String,
    /// What it means, as the model says, `None` where it doesn't.
    pub about: Option<String>,
    /// The tries it was the model's answer on, or the steps a spec's action took.
    pub count: u64,
    /// Why the draws can't reach it, as `.unreachable` said.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unreachable: Option<String>,
    /// The smallest input that reached a model's outcome, as shown: none for a spec's action, or
    /// an outcome no try reached.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub smallest: Option<String>,
}

/// The property failed: on a pinned example, with `example`; or on an input it found, with the
/// counterexample's `id`, the tries, the seed and the pin line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Failed {
    #[serde(flatten)]
    pub stamp: Stamp,
    /// The counterexample's id, `c` and 8 hex digits, when it found one (decision 52).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// Which pinned example failed, counting from 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub example: Option<u32>,
    /// The tries up to the failing one, that one included; 0 for a saved counterexample.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tries: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub discarded: Option<u64>,
    /// The smaller inputs shrinking found on its way.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shrink_steps: Option<u64>,
    /// Whether the failing input was a corpus entry.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from_corpus: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seed: Option<String>,
    /// Whether shrinking made the input smaller.
    pub shrunk: bool,
    /// Whether the input passed when it ran again.
    pub flaky: bool,
    pub counterexample: Counterexample,
    /// The `pin it:` line, as source.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pin: Option<String>,
    /// The draws whose values didn't matter.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fails_for_any: Option<Vec<String>>,
    /// The `rerun:` line.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rerun: Option<String>,
    /// The check's own message.
    pub assertion: Option<String>,
    /// Where the check failed, in the test's own source.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<At>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub statistics: Option<BTreeMap<String, u64>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sizes: Option<BTreeMap<String, Sizes>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
    /// proptastic's report, as the failure prints it after the check's message.
    pub rendered: String,
}

/// The input that failed, smallest first when shrunk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Counterexample {
    /// As the failure prints it: `xs = [0, 0]`, or a stateful test's steps, a line each.
    pub text: String,
    /// Each draw's value, in order.
    pub values: Vec<Drawn>,
}

/// One draw's value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Drawn {
    /// The draw's name, where the edition knows it.
    pub name: Option<String>,
    pub text: String,
}

/// The CLI couldn't do what it was asked: the last line of its output under `--format=agent` or
/// `jsonl`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunFailed {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edition: Option<Edition>,
    /// One of the contract's `errors`, such as `unknown-option`.
    pub code: String,
    /// The error's first line, without `proptastic: `.
    pub message: String,
    /// The commands the error ends in, in its order.
    pub help: Vec<Help>,
    pub exit_code: u8,
    /// The error as stderr has it, every line.
    pub rendered: String,
}

/// A command an error ends in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Help {
    pub command: String,
    /// `exact`, `placeholders` or `maybe`.
    pub applicability: String,
}

impl Event {
    /// The library's stamp: the property, the run, and when it started. `None` for the CLI's
    /// event and one this doesn't know.
    pub fn stamp(&self) -> Option<&Stamp> {
        match self {
            Event::Passed(passed) => Some(&passed.stamp),
            Event::Failed(failed) => Some(&failed.stamp),
            Event::RunFailed(_) | Event::Other { .. } => None,
        }
    }

    /// Whether this is the library's event of a property that started at or after `start`, when
    /// the CLI started the host: so it's from the CLI's run, not one before (decision 61).
    pub fn started_since(&self, start: Instant) -> bool {
        self.stamp()
            .and_then(Stamp::started)
            .is_some_and(|started| started >= start)
    }
}

/// The event's file of the property whose exact id is `property`, in proptastic's directory `dir`.
pub fn file(dir: &Path, property: &str) -> PathBuf {
    dir.join(DIR)
        .join(format!("{}.json", crate::name(property)))
}

/// The last event of the property whose exact id is `property`, `None` when it has none.
pub fn read(dir: &Path, property: &str) -> Result<Option<Event>, Error> {
    let file = file(dir, property);
    let Some(text) = crate::read_if_there(&file)? else {
        return Ok(None);
    };
    parse(&text)
        .map(Some)
        .map_err(|problem| Error::new(&file, problem))
}

/// Every property's last event in proptastic's directory `dir`, in order of their files' names;
/// none when there's no events directory.
pub fn read_all(dir: &Path) -> Result<Vec<Event>, Error> {
    let events = dir.join(DIR);
    let files = crate::files_in(&events, "json")?;
    files
        .iter()
        .map(|file| {
            let text = std::fs::read_to_string(file)
                .map_err(|error| Error::new(file, error.to_string()))?;
            parse(&text).map_err(|problem| Error::new(file, problem))
        })
        .collect()
}

/// One event's line.
pub fn parse(line: &str) -> Result<Event, String> {
    let value: Value = serde_json::from_str(line.trim())
        .map_err(|error| format!("isn't an event proptastic can read: {error}"))?;
    let schema = value["schema"].as_str().unwrap_or_default();
    if schema != SCHEMA {
        return Err(if schema.is_empty() {
            format!("isn't an event proptastic can read: it has no schema, {SCHEMA}")
        } else {
            format!("is a {schema} event, and this proptastic reads {SCHEMA}")
        });
    }
    match value["reason"].as_str() {
        Some("property-passed") => typed(value).map(Event::Passed),
        Some("property-failed") => typed(value).map(Event::Failed),
        Some("run-failed") => typed(value).map(Event::RunFailed),
        Some(reason) => Ok(Event::Other {
            reason: reason.to_string(),
        }),
        None => Err("isn't an event proptastic can read: it has no reason".to_string()),
    }
}

fn typed<T: DeserializeOwned>(value: Value) -> Result<Box<T>, String> {
    let reason = value["reason"].as_str().unwrap_or_default().to_string();
    serde_json::from_value(value)
        .map(Box::new)
        .map_err(|error| format!("isn't a {reason} event proptastic can read: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PASSED: &str = r#"{"schema":"proptastic.events/v1","edition":"java","reason":"property-passed","property":"A#b","run":"6bc3ab779dec2ae6","started":"2026-12-03T03:56:14.945Z","tries":100,"discarded":0,"seed":"0x1","corpus":0,"profile":"local","statistics":{},"durationMs":26}"#;

    #[test]
    fn an_event_is_read_by_its_reason() {
        let Event::Passed(passed) = parse(PASSED).unwrap() else {
            panic!("a pass");
        };
        assert_eq!(passed.tries, 100);
        assert_eq!(passed.stamp.run, "6bc3ab779dec2ae6");
        assert_eq!(passed.how_sure, None);
        let later = PASSED.replace("property-passed", "property-skipped");
        assert_eq!(
            parse(&later).unwrap(),
            Event::Other {
                reason: "property-skipped".into()
            }
        );
        assert_eq!(parse(&later).unwrap().stamp(), None);
    }

    #[test]
    fn an_event_is_this_runs_when_it_started_at_or_after_the_cli_started_the_host() {
        let event = parse(PASSED).unwrap();
        let at = |text| Instant::parse(text).unwrap();
        assert!(event.started_since(at("2026-12-03T03:56:14.945Z")));
        assert!(event.started_since(at("2026-12-03T03:56:14Z")));
        assert!(!event.started_since(at("2026-12-03T03:56:14.946Z")));
        let unstamped = parse(&PASSED.replace("2026-12-03T03:56:14.945Z", "today")).unwrap();
        assert!(!unstamped.started_since(at("1970-01-01T00:00:00Z")));
    }

    #[test]
    fn what_isnt_a_v1_event_is_said() {
        let said = |line: &str| parse(line).unwrap_err();
        assert!(said("{").starts_with("isn't an event proptastic can read: "));
        assert_eq!(
            said(r#"{"reason":"property-passed"}"#),
            "isn't an event proptastic can read: it has no schema, proptastic.events/v1"
        );
        assert_eq!(
            said(&PASSED.replace("events/v1", "events/v2")),
            "is a proptastic.events/v2 event, and this proptastic reads proptastic.events/v1"
        );
        assert_eq!(
            said(r#"{"schema":"proptastic.events/v1"}"#),
            "isn't an event proptastic can read: it has no reason"
        );
        assert!(
            said(&PASSED.replace("\"tries\":100,", ""))
                .starts_with("isn't a property-passed event proptastic can read: ")
        );
    }

    #[test]
    fn events_are_read_from_their_files() {
        let dir = std::env::temp_dir().join(format!("proptastic-events-{}", std::process::id()));
        assert_eq!(read_all(&dir).unwrap(), vec![]);
        assert_eq!(read(&dir, "a.B#c()").unwrap(), None);
        let file = file(&dir, "a.B#c()");
        assert_eq!(file, dir.join("events/a.B_c__-934498b3.json"));
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, format!("{PASSED}\n")).unwrap();
        std::fs::write(dir.join("events/notes.txt"), "not an event").unwrap();
        assert!(read(&dir, "a.B#c()").unwrap().is_some());
        assert_eq!(read_all(&dir).unwrap().len(), 1);
        std::fs::write(dir.join("events/broken.json"), "{").unwrap();
        assert_eq!(
            read_all(&dir).unwrap_err().file,
            dir.join("events/broken.json")
        );
        std::fs::write(&file, "{").unwrap();
        assert_eq!(read(&dir, "a.B#c()").unwrap_err().file, file);
        std::fs::remove_dir_all(&dir).unwrap();
        std::fs::write(&dir, "a file where the directory should be").unwrap();
        assert!(read_all(&dir).is_err());
        std::fs::remove_file(&dir).unwrap();
    }
}
