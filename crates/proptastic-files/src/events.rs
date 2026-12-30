//! The events, `proptastic.events/v1`: each property's last event, one JSON line, in
//! `events/<name>.json` in proptastic's directory ([`crate::name`]), replaced by the next run's.
//! The library writes `property-passed`, `property-failed` and `property-inconclusive`; the CLI writes `run-failed` as the
//! last line of its output, which is read here too, for the tests and for a tool reading the CLI.
//!
//! Each of the library's events is stamped with its run, 16 hex digits the test process draws
//! once, and when the property started. An event is the CLI's run's when it started at or after
//! the CLI started the host ([`Event::started_since`]), never by a file's time (decision 61).
//!
//! The Rust library writes its events with [`write()`], each as [`Event::line`] gives it.
//!
//! Within v1 events only gain fields and reasons: a field this doesn't know is ignored, and an
//! event with a reason it doesn't know is [`Event::Other`], as the schema asks of a reader.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::Error;
use crate::manifest::{At, Edition, Profile};
use crate::time::Instant;
use crate::token::Token;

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
    Other {
        /// The event's reason, as the file said it.
        reason: String,
    },
}

/// What every one of the library's events carries: the property, the run, and when it started.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stamp {
    /// The edition whose library wrote the event.
    pub edition: Edition,
    /// The property named after its test's class, suite or module from the outermost (decision
    /// 180): `SortTest#sortKeepsSize`, `NestedTest$Inner#keepsSize`, `tests::inner::keeps_size`.
    /// Its exact id is the manifest's.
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
    /// The property, the run, and when it started.
    #[serde(flatten)]
    pub stamp: Stamp,
    /// The tries it passed, corpus entries among them, examples not.
    pub tries: u64,
    /// Tries a filter or `assume` threw away.
    pub discarded: u64,
    /// The run's seed, `0x` and hex digits, which replays the same tries.
    pub seed: String,
    /// Corpus entries it ran.
    pub corpus: u64,
    /// The profile the run spent its tries under.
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
    /// How long the property ran, in milliseconds.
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
    /// Each `require` label the tries couldn't tell (decision 107), in the order asked for; absent
    /// when every label was told.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub incomplete: Option<Vec<Incomplete>>,
}

/// A `require` label the tries couldn't tell either way (decision 107).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Incomplete {
    /// The label, as `require` was given it.
    pub label: String,
    /// The tries the label held on.
    pub held: u64,
    /// The tries it was judged on.
    pub tries: u64,
    /// The percent `require` asked for.
    pub needs: f64,
    /// Which way the label's share leans, as far as the tries could tell.
    pub leans: Leans,
    /// The most chance the lean is wrong, at most 1.
    pub chance: f64,
    /// The chance a call needed, `PROPTASTIC_CERTAINTY`.
    pub certainty: f64,
}

/// Which side of nine tenths of what was asked a label's share is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Leans {
    /// The share is below nine tenths of what was asked: the label is likely too rare.
    TooRare,
    /// The share is at or above nine tenths of what was asked: the label likely holds often
    /// enough.
    Enough,
    /// Neither side is likelier than even odds.
    Neither,
}

/// The 50th, 90th and 99th percentiles, by nearest rank, of a sized draw's sizes (decision 100).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sizes {
    /// The median size: half the sizes drawn were at most this.
    pub p50: u64,
    /// Nine in ten of the sizes drawn were at most this.
    pub p90: u64,
    /// 99 in 100 of the sizes drawn were at most this.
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
    /// The model's name, or the spec's module.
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
    /// The outcome's name, or the action's, as the model or spec names it.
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
    /// The property, the run, and when it started.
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
    /// Tries a filter or `assume` threw away before the failing one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub discarded: Option<u64>,
    /// The smaller inputs shrinking found on its way.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shrink_steps: Option<u64>,
    /// Whether the failing input was a corpus entry.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from_corpus: Option<bool>,
    /// The run's seed, `0x` and hex digits, when it found the input at random.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seed: Option<String>,
    /// Whether shrinking made the input smaller.
    pub shrunk: bool,
    /// Whether the input passed when it ran again.
    pub flaky: bool,
    /// The input that failed.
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
    /// What `classify` counted up to the failure: each label, and the tries it held on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub statistics: Option<BTreeMap<String, u64>>,
    /// The sizes the tries up to the failure drew, by each sized draw's name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sizes: Option<BTreeMap<String, Sizes>>,
    /// How long the property ran before it failed, in milliseconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
    /// proptastic's report, as the failure prints it after the check's message.
    pub rendered: String,
}

/// The property failed though no input broke its check, `property-inconclusive` (decision 218):
/// it failed a health check, gave up, or its tries said less than a pass would claim. Read by
/// [`read_inconclusive`] and written by [`write_inconclusive`], apart from [`Event`], whose
/// variants a user of this crate may match whole: there it's an [`Event::Other`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Inconclusive {
    /// The property, the run, and when it started.
    #[serde(flatten)]
    pub stamp: Stamp,
    /// Why it failed: `healthCheck`, `gaveUp`, `coverage`, `outcomes`, `flaky` or `states`,
    /// or a cause a later v1 adds.
    pub why: String,
    /// What it's about: the health checks failed, what discarded the most tries, the labels, or
    /// the outcome.
    pub names: Vec<String>,
    /// The tries that ran and passed before it failed.
    pub tries: u64,
    /// Tries a filter or `assume` threw away.
    pub discarded: u64,
    /// The run's seed, `0x` and hex digits.
    pub seed: String,
    /// The `rerun:` line, `null` where there's none.
    pub rerun: Option<String>,
    /// How long the property ran before it failed, in milliseconds.
    pub duration_ms: u64,
    /// The failure's whole message.
    pub rendered: String,
}

/// `property-inconclusive`'s reason.
const INCONCLUSIVE: &str = "property-inconclusive";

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
    /// The value, as the failure prints it but for whole numbers, each in decimal as it is,
    /// `4294967295` where the failure says `u32::MAX` (decision 188).
    pub text: String,
}

/// The CLI couldn't do what it was asked: the last line of its output under `--format=agent` or
/// `jsonl`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunFailed {
    /// The edition of the project the command ran on, when it had found one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edition: Option<Edition>,
    /// One of the contract's `errors`, such as `unknown-option`.
    pub code: String,
    /// The error's first line, without `proptastic: `.
    pub message: String,
    /// The commands the error ends in, in its order.
    pub help: Vec<Help>,
    /// The status the command exited with.
    pub exit_code: u8,
    /// The error as stderr has it, every line.
    pub rendered: String,
}

/// A command an error ends in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Help {
    /// The command, as the error prints it.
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

impl Event {
    /// The event as one JSON line, `schema` and `reason` first, as the library writes it. A failure
    /// on an input it found writes `pin`, `rerun` and `location` as `null` when it has none, as the
    /// schema asks of that kind of failure. What a reader can't see is escaped, as in a value
    /// (decision 101).
    pub fn line(&self) -> String {
        self.line_with(None)
    }

    /// [`Event::line`], with the replay token of a property's event, if it has one.
    fn line_with(&self, token: Option<&Token>) -> String {
        let token = token.map(|token| ("token".to_string(), Value::from(token.to_string())));
        let written = match self {
            Event::Passed(passed) => serde_json::to_string(&Line {
                beside: token.into_iter().collect(),
                ..Line::of("property-passed", passed)
            }),
            Event::Failed(failed) => serde_json::to_string(&Line {
                beside: nulls(failed).chain(token).collect(),
                ..Line::of("property-failed", failed)
            }),
            Event::RunFailed(failed) => serde_json::to_string(&Line::of("run-failed", failed)),
            Event::Other { reason } => serde_json::to_string(&Line::of(reason, &Map::new())),
        };
        // serde_json fails only on a map whose keys aren't text, and every map here is keyed by
        // text.
        crate::escaping::json_escaped(&written.unwrap_or_default())
    }
}

/// An event's line: the schema and the reason, then the event's own fields, then those written
/// beside them: any that's `null`, and a replay token.
#[derive(Serialize)]
struct Line<'a, T> {
    schema: &'static str,
    reason: &'a str,
    #[serde(flatten)]
    event: &'a T,
    #[serde(flatten)]
    beside: Map<String, Value>,
}

impl<'a, T> Line<'a, T> {
    fn of(reason: &'a str, event: &'a T) -> Self {
        Self {
            schema: SCHEMA,
            reason,
            event,
            beside: Map::new(),
        }
    }
}

/// The fields a failure on an input it found has as `null`: its pin, rerun and location lines,
/// where it has none.
fn nulls(failed: &Failed) -> impl Iterator<Item = (String, Value)> {
    let absent = [
        ("pin", failed.pin.is_none()),
        ("rerun", failed.rerun.is_none()),
        ("location", failed.location.is_none()),
    ];
    absent
        .into_iter()
        .filter(|(_, absent)| failed.id.is_some() && *absent)
        .map(|(field, _)| (field.to_string(), Value::Null))
}

/// Writes `event` as the last event of the property whose exact id is `property`, in proptastic's
/// directory `dir`, over the one before.
///
/// # Errors
///
/// When the file or its directory can't be written, naming the file and what's wrong.
pub fn write(dir: &Path, property: &str, event: &Event) -> Result<(), Error> {
    write_with_token(dir, property, event, None)
}

/// [`write()`], with the replay token of the property's input (decision 226), which [`read_token`]
/// reads: a failure's, or that of the one input a pass ran.
///
/// # Errors
///
/// When the file or its directory can't be written, naming the file and what's wrong.
pub fn write_with_token(
    dir: &Path,
    property: &str,
    event: &Event,
    token: Option<&Token>,
) -> Result<(), Error> {
    crate::replace(
        &file(dir, property),
        &format!("{}\n", event.line_with(token)),
    )
}

/// Writes `event` as the last event of the property whose exact id is `property`, as [`write()`]
/// writes any other.
///
/// # Errors
///
/// When the file or its directory can't be written, naming the file and what's wrong.
pub fn write_inconclusive(dir: &Path, property: &str, event: &Inconclusive) -> Result<(), Error> {
    // It fails only on a map whose keys aren't text, and this has none.
    let line = serde_json::to_string(&Line::of(INCONCLUSIVE, event)).unwrap_or_default();
    let line = crate::escaping::json_escaped(&line);
    crate::replace(&file(dir, property), &format!("{line}\n"))
}

/// The last event of the property whose exact id is `property`, when it's a
/// `property-inconclusive`; `None` when it's another, or there's none.
///
/// # Errors
///
/// When a file there can't be read, or isn't one this reads, naming the file and what's wrong.
pub fn read_inconclusive(dir: &Path, property: &str) -> Result<Option<Inconclusive>, Error> {
    let file = file(dir, property);
    let Some(text) = crate::read_if_there(&file)? else {
        return Ok(None);
    };
    inconclusive(&text).map_err(|problem| Error::new(&file, problem))
}

/// One event's line, when it's a `property-inconclusive`; `None` when it's another.
///
/// # Errors
///
/// When `line` isn't an event of [`SCHEMA`], saying why.
pub fn inconclusive(line: &str) -> Result<Option<Inconclusive>, String> {
    let value = checked(line)?;
    if value["reason"] != INCONCLUSIVE {
        return Ok(None);
    }
    typed(value).map(|event| Some(*event))
}

/// The event's file of the property whose exact id is `property`, in proptastic's directory `dir`.
pub fn file(dir: &Path, property: &str) -> PathBuf {
    dir.join(DIR)
        .join(format!("{}.json", crate::name(property)))
}

/// The last event of the property whose exact id is `property`, `None` when it has none.
///
/// # Errors
///
/// When a file there can't be read, or isn't one this reads, naming the file and what's wrong.
pub fn read(dir: &Path, property: &str) -> Result<Option<Event>, Error> {
    let file = file(dir, property);
    let Some(text) = crate::read_if_there(&file)? else {
        return Ok(None);
    };
    parse(&text)
        .map(Some)
        .map_err(|problem| Error::new(&file, problem))
}

/// The name the test's framework shows for the property whose exact id is `property`, as its last
/// event in proptastic's directory `dir` gives it (decision 180); `None` when it has no event, or
/// the code gives no name, as libtest never does.
///
/// # Errors
///
/// When a file there can't be read, or isn't one this reads, naming the file and what's wrong.
pub fn read_display_name(dir: &Path, property: &str) -> Result<Option<String>, Error> {
    read_beside(dir, property, display_name)
}

/// The replay token in the last event of the property whose exact id is `property`, in proptastic's
/// directory `dir` (decision 226): its failure's input, or the one input a pass was given; `None`
/// when it has no event, or one with no token, as a pinned example's failure is.
///
/// # Errors
///
/// When a file there can't be read, or isn't one this reads, naming the file and what's wrong.
pub fn read_token(dir: &Path, property: &str) -> Result<Option<String>, Error> {
    read_beside(dir, property, token)
}

/// What `reads` finds in the last event of the property whose exact id is `property`.
fn read_beside(
    dir: &Path,
    property: &str,
    reads: impl Fn(&str) -> Result<Option<String>, String>,
) -> Result<Option<String>, Error> {
    let file = file(dir, property);
    let Some(text) = crate::read_if_there(&file)? else {
        return Ok(None);
    };
    reads(&text).map_err(|problem| Error::new(&file, problem))
}

/// The name the test's framework shows for an event's property, from the event's line, which must
/// be a [`SCHEMA`] event: the `displayName` beside its `property`, where the code gives one. Read
/// apart from [`Stamp`], which a user of this crate may build whole, so it keeps the fields it had
/// at 1.1.0.
///
/// # Errors
///
/// When `line` isn't an event of [`SCHEMA`], saying why.
pub fn display_name(line: &str) -> Result<Option<String>, String> {
    beside(line, "displayName")
}

/// The replay token in an event's line, which must be a [`SCHEMA`] event, where it has one. Read
/// apart from [`Passed`] and [`Failed`], which a user of this crate may build whole.
///
/// # Errors
///
/// When `line` isn't an event of [`SCHEMA`], saying why.
pub fn token(line: &str) -> Result<Option<String>, String> {
    beside(line, "token")
}

/// The text of `field` in an event's line, `None` where it has none.
fn beside(line: &str, field: &str) -> Result<Option<String>, String> {
    match &checked(line)?[field] {
        Value::Null => Ok(None),
        Value::String(text) => Ok(Some(text.clone())),
        other => Err(format!(
            "isn't an event proptastic can read: its {field} is {other}, not text"
        )),
    }
}

/// Every property's last event in proptastic's directory `dir`, in order of their files' names;
/// none when there's no events directory.
///
/// # Errors
///
/// When a file there can't be read, or isn't one this reads, naming the file and what's wrong.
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
///
/// # Errors
///
/// When `line` isn't an event of [`SCHEMA`], saying why.
pub fn parse(line: &str) -> Result<Event, String> {
    let value = checked(line)?;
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

/// One event's line as JSON, which must be a [`SCHEMA`] event.
fn checked(line: &str) -> Result<Value, String> {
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
    Ok(value)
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
    fn a_failure_with_no_counterexample_is_read_and_written_apart() {
        let line = include_str!("../tests/fixtures/events/failed-a-health-check.json");
        let event = inconclusive(line).unwrap().unwrap();
        assert_eq!(event.why, "healthCheck");
        assert_eq!(event.names, ["filter"]);
        assert_eq!((event.tries, event.discarded), (9, 91));
        assert_eq!((event.seed.as_str(), event.duration_ms), ("0x5eed", 31));
        assert_eq!(event.stamp.property, "SortTest#evens");
        assert!(event.rerun.is_some());
        assert!(event.rendered.starts_with("evens failed a health check"));
        assert_eq!(inconclusive(PASSED).unwrap(), None);
        // A reader of `Event`, which doesn't have it, is told of a reason it doesn't know.
        assert_eq!(
            parse(line).unwrap(),
            Event::Other {
                reason: INCONCLUSIVE.into()
            }
        );
        let wrong = inconclusive(&line.replace("\"why\"", "\"y\"")).unwrap_err();
        assert!(
            wrong.starts_with("isn't a property-inconclusive event proptastic can read: "),
            "{wrong}"
        );
        assert!(inconclusive("{").is_err());

        let dir = std::env::temp_dir().join(format!("proptastic-ended-{}", std::process::id()));
        assert_eq!(read_inconclusive(&dir, "a::b").unwrap(), None);
        let written = Inconclusive {
            rerun: None,
            ..event
        };
        write_inconclusive(&dir, "a::b", &written).unwrap();
        let text = std::fs::read_to_string(file(&dir, "a::b")).unwrap();
        assert!(
            text.starts_with(
                r#"{"schema":"proptastic.events/v1","reason":"property-inconclusive","#
            ),
            "{text}"
        );
        assert!(text.contains(r#""rerun":null"#), "{text}");
        assert_eq!(read_inconclusive(&dir, "a::b").unwrap(), Some(written));
        std::fs::write(file(&dir, "a::b"), "{").unwrap();
        assert!(read_inconclusive(&dir, "a::b").is_err());
        std::fs::create_dir_all(file(&dir, "a folder")).unwrap();
        assert!(read_inconclusive(&dir, "a folder").is_err());
        std::fs::remove_dir_all(&dir).unwrap();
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
    fn an_event_is_written_as_it_is_read() {
        for line in [
            PASSED.to_string(),
            PASSED.replace("property-passed", "property-later"),
        ] {
            let event = parse(&line).unwrap();
            let written = event.line();
            assert!(
                written.starts_with("{\"schema\":\"proptastic.events/v1\",\"reason\":\"property-"),
                "{written}"
            );
            assert_eq!(parse(&written).unwrap(), event);
        }
        let failed = r#"{"schema":"proptastic.events/v1","edition":"rust","reason":"property-failed","property":"a::b","run":"6bc3ab779dec2ae6","started":"2026-12-03T03:56:14.945Z","example":1,"shrunk":false,"flaky":false,"counterexample":{"text":"","values":[]},"assertion":null,"rendered":"b failed"}"#;
        let ran_failed = r#"{"schema":"proptastic.events/v1","reason":"run-failed","code":"unknown-option","message":"m","help":[],"exitCode":2,"rendered":"r"}"#;
        for line in [failed, ran_failed] {
            let event = parse(line).unwrap();
            assert_eq!(parse(&event.line()).unwrap(), event);
        }
        assert_eq!(
            Event::Other {
                reason: "later".into()
            }
            .line(),
            r#"{"schema":"proptastic.events/v1","reason":"later"}"#
        );
    }

    #[test]
    fn what_a_reader_can_t_see_is_escaped_in_an_event() {
        let failed = r#"{"schema":"proptastic.events/v1","edition":"rust","reason":"property-failed","property":"a::b","run":"6bc3ab779dec2ae6","started":"2026-12-03T03:56:14.945Z","example":1,"shrunk":false,"flaky":false,"counterexample":{"text":"","values":[]},"assertion":null,"rendered":"b\u202e\u0085 é failed"}"#;
        let event = parse(failed).unwrap();
        let written = event.line();
        assert!(
            written.ends_with(r#""rendered":"b\u202e\u0085 é failed"}"#),
            "{written}"
        );
        assert_eq!(parse(&written).unwrap(), event);
    }

    #[test]
    fn each_short_escape_is_the_contracts_in_an_event() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contract/v1.json");
        let contract: Value =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let short = contract["escaping"]["short"].as_array().unwrap();
        assert_eq!(short.len(), 3);
        for entry in short {
            let point = u32::from_str_radix(entry["point"].as_str().unwrap(), 16).unwrap();
            let rendered = char::from_u32(point).unwrap().to_string();
            let failed = format!(
                r#"{{"schema":"proptastic.events/v1","edition":"rust","reason":"property-failed","property":"a::b","run":"6bc3ab779dec2ae6","started":"2026-12-03T03:56:14.945Z","example":1,"shrunk":false,"flaky":false,"counterexample":{{"text":"","values":[]}},"assertion":null,"rendered":{}}}"#,
                Value::String(rendered)
            );
            let written = parse(&failed).unwrap().line();
            let escape = entry["escape"].as_str().unwrap();
            assert!(
                written.ends_with(&format!("\"rendered\":\"{escape}\"}}")),
                "{point:X}: {written}"
            );
        }
    }

    #[test]
    fn a_failure_found_writes_its_missing_lines_as_null() {
        let example = r#"{"schema":"proptastic.events/v1","edition":"rust","reason":"property-failed","property":"a::b","run":"6bc3ab779dec2ae6","started":"2026-12-03T03:56:14.945Z","example":1,"shrunk":false,"flaky":false,"counterexample":{"text":"","values":[]},"assertion":null,"rendered":"b failed"}"#;
        let Event::Failed(mut failed) = parse(example).unwrap() else {
            panic!("a failure");
        };
        let fields = |failed: &Failed| -> Value {
            serde_json::from_str(&Event::Failed(Box::new(failed.clone())).line()).unwrap()
        };
        assert!(fields(&failed).get("pin").is_none());
        failed.id = Some("c12345678".into());
        let written = fields(&failed);
        for field in ["pin", "rerun", "location"] {
            assert_eq!(written[field], Value::Null, "{field}");
        }
        failed.pin = Some(".example(1)".into());
        failed.rerun = Some("cargo test".into());
        failed.location = Some(At {
            path: "a.rs".into(),
            line: 1,
        });
        let written = fields(&failed);
        assert_eq!(written["pin"], ".example(1)");
        assert_eq!(written["rerun"], "cargo test");
        assert_eq!(written["location"]["line"], 1);
    }

    #[test]
    fn an_event_written_replaces_the_one_before() {
        let dir = std::env::temp_dir().join(format!("proptastic-writing-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let passed = parse(PASSED).unwrap();
        write(&dir, "a::b", &passed).unwrap();
        write(&dir, "a::b", &passed).unwrap();
        let text = std::fs::read_to_string(file(&dir, "a::b")).unwrap();
        assert_eq!(text, format!("{}\n", passed.line()));
        assert_eq!(read(&dir, "a::b").unwrap(), Some(passed.clone()));
        assert_eq!(std::fs::read_dir(dir.join(DIR)).unwrap().count(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
        std::fs::write(&dir, "a file where the directory should be").unwrap();
        assert!(write(&dir, "a::b", &passed).is_err());
        std::fs::remove_file(&dir).unwrap();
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

    #[test]
    fn an_event_s_token_is_written_and_read_beside_it() {
        let dir = std::env::temp_dir().join(format!("proptastic-token-{}", std::process::id()));
        let said = "pt1_50f2b393_1_z3";
        let token_of = |line: &str| {
            let event = parse(line).unwrap();
            write_with_token(&dir, "a.B#c()", &event, Token::parse(said).as_ref()).unwrap();
            let read = read(&dir, "a.B#c()").unwrap().unwrap();
            assert_eq!(read, event);
            let whole = std::fs::read_to_string(file(&dir, "a.B#c()")).unwrap();
            let line = event.line();
            let fields = line.strip_suffix('}').unwrap();
            assert_eq!(whole, format!("{fields},\"token\":\"{said}\"}}\n"));
            read_token(&dir, "a.B#c()").unwrap()
        };
        let failed = include_str!("../tests/fixtures/events/found-with-a-location.json");
        assert_eq!(token_of(PASSED).as_deref(), Some(said));
        assert_eq!(token_of(failed).as_deref(), Some(said));
        write(&dir, "a.B#c()", &parse(PASSED).unwrap()).unwrap();
        assert_eq!(read_token(&dir, "a.B#c()").unwrap(), None);
        assert_eq!(read_token(&dir, "a.B#d()").unwrap(), None);
        let wrong = token(&PASSED.replace(r#""tries""#, r#""token":7,"tries""#)).unwrap_err();
        assert_eq!(
            wrong,
            "isn't an event proptastic can read: its token is 7, not text"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn an_event_s_display_name_is_read_beside_it() {
        let named = PASSED.replace(
            r#""property":"A#b","#,
            r#""property":"A#b","displayName":"b holds","#,
        );
        assert_eq!(display_name(&named).unwrap().as_deref(), Some("b holds"));
        assert_eq!(display_name(PASSED).unwrap(), None);
        assert!(display_name(&named.replace(r#""b holds""#, "7")).is_err());
        assert!(display_name(&named.replace("events/v1", "events/v2")).is_err());
        assert!(display_name("{").is_err());
        let dir = std::env::temp_dir().join(format!("proptastic-named-{}", std::process::id()));
        assert_eq!(read_display_name(&dir, "a.B#c()").unwrap(), None);
        let file = file(&dir, "a.B#c()");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, format!("{named}\n")).unwrap();
        assert_eq!(
            read_display_name(&dir, "a.B#c()").unwrap().as_deref(),
            Some("b holds")
        );
        std::fs::write(&file, "{").unwrap();
        assert_eq!(read_display_name(&dir, "a.B#c()").unwrap_err().file, file);
        std::fs::remove_file(&file).unwrap();
        std::fs::create_dir(&file).unwrap();
        assert_eq!(read_display_name(&dir, "a.B#c()").unwrap_err().file, file);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
