//! proptastic's own report of a run (decision 76), apart from the build's test report: Surefire,
//! Gradle's HTML and an IDE show a property as one pass or one stack trace, and what proptastic
//! knows is lost there. `--report=KIND[:PATH]`, repeated, says which to write: `json`, `html` or
//! `sarif`, each into `report/` in proptastic's directory unless a path follows, or `none`; by
//! default the JSON and the HTML.
//!
//! The JSON, `report.json`, is `proptastic.report/v1`: the run, and each property the run chose or
//! registered with its verdict, its event as the library wrote it, the counterexample saved for it
//! and the inputs kept in its corpus, built from the files the library left. It compares with the
//! report it replaces, naming the properties newly failing and those fixed.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use proptastic_files::{corpus, counterexamples};
use serde_json::{Map, Value, json};

use crate::failure::{Code, Failure};
use crate::line::Line;
use crate::names;
use crate::select::{self, Known, Named};
use crate::summary::Report;

/// Each report's file name, in its directory.
pub const JSON: &str = "report.json";
pub const HTML: &str = "index.html";
pub const SARIF: &str = "report.sarif";

pub mod html;
pub mod sarif;

/// The directory reports go in, within proptastic's directory.
pub const DIR: &str = "report";

/// A report asked for: its kind, and where it goes when a path followed it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    pub kind: &'static str,
    pub path: Option<PathBuf>,
}

/// The reports `line` asks for: by default the JSON and the HTML; none with `none`.
pub fn asked(line: &Line) -> Result<Vec<Asked>, Failure> {
    let given = line.values("report");
    if given.is_empty() {
        return Ok(["json", "html"]
            .into_iter()
            .map(|kind| Asked { kind, path: None })
            .collect());
    }
    let mut reports = Vec::new();
    for value in given {
        let (kind, path) = match value.split_once(':') {
            Some((kind, path)) => (kind, Some(PathBuf::from(path))),
            None => (value, None),
        };
        let kind = match kind {
            "none" => return Ok(Vec::new()),
            "json" => "json",
            "html" => "html",
            "sarif" => "sarif",
            other => {
                return Err(Code::OptionValue.with(format!(
                    "--report takes json, html, sarif or none, not {other}"
                )));
            }
        };
        reports.push(Asked { kind, path });
    }
    Ok(reports)
}

/// The file each kind is written to in the report directory, unless a path follows it.
fn file_name(kind: &str) -> &'static str {
    match kind {
        "html" => HTML,
        "sarif" => SARIF,
        _ => JSON,
    }
}

/// What the report is built from beyond the summary's report: the line, the properties the
/// manifests have after the run, proptastic's directory of the project, and where the CLI runs.
pub struct Sources<'a> {
    pub line: &'a Line,
    pub after: &'a [Known],
    pub files: &'a Path,
    pub cwd: &'a Path,
}

/// Writes each report `reports` asks for, of `report`, which exited with `exit`: the files
/// written, as typed from where the CLI runs. A report that can't be written is a warning, never
/// a failed run.
pub fn write(reports: &[Asked], report: &mut Report, sources: &Sources<'_>, exit: u8) {
    if reports.is_empty() {
        return;
    }
    let place = |asked: &Asked| match &asked.path {
        Some(path) => sources.cwd.join(path),
        None => sources.files.join(DIR).join(file_name(asked.kind)),
    };
    // The JSON it replaces, to say what changed: where this run writes its JSON, or the default.
    let json_file = reports
        .iter()
        .find(|asked| asked.kind == "json")
        .map_or_else(|| sources.files.join(DIR).join(JSON), place);
    let previous = std::fs::read_to_string(&json_file)
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok());
    let value = json(report, sources, exit, previous.as_ref());
    for asked in reports {
        let file = place(asked);
        let text = match asked.kind {
            "html" => html::page(&value),
            "sarif" => format!("{:#}\n", sarif::document(&value)),
            _ => format!("{value:#}\n"),
        };
        let written = file
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&file, text));
        match written {
            Ok(()) => report.reports.push(shown(&file, sources.cwd)),
            Err(error) => report.warnings.push(format!(
                "couldn't write the report {}: {error}",
                file.display()
            )),
        }
    }
}

/// `report` as `proptastic.report/v1`, compared with `previous`, the report it replaces.
pub fn json(report: &Report, sources: &Sources<'_>, exit: u8, previous: Option<&Value>) -> Value {
    let properties = properties(report, sources);
    json!({
        "schema": "proptastic.report/v1",
        "edition": report.edition,
        "tool": { "name": "proptastic", "version": env!("CARGO_PKG_VERSION") },
        "command": sources.line.command.name,
        "project": report.project,
        "host": report.host,
        "ran": report.ran,
        "started": report.started,
        "durationMs": report.duration_ms,
        "exitCode": exit,
        "asked": asked_settings(sources.line),
        "totals": {
            "passed": report.passed.len(),
            "failed": report.failures(),
            "didntRun": report.missing.len(),
            "added": report.added.len(),
            "registered": report.registered,
        },
        "overridden": report.overridden.iter().map(|o| o.event()).collect::<Vec<_>>(),
        "warnings": report.warnings,
        "changes": previous.map(|previous| changes(&properties, previous)),
        "fuzz": report.fuzz,
        "properties": properties,
    })
}

/// The settings asked for on `line`, each as typed.
fn asked_settings(line: &Line) -> Value {
    let mut asked = serde_json::Map::new();
    for (option, key) in [("seed", "seed"), ("tries", "tries"), ("profile", "profile")] {
        if let Some(value) = line.value(option) {
            asked.insert(key.to_string(), json!(value));
        }
    }
    asked.insert("replay".to_string(), json!(line.flag("replay")));
    if let Some(token) = line.token() {
        asked.insert("token".to_string(), json!(token));
    }
    if line.flag("no-shrink") {
        asked.insert("noShrink".to_string(), json!(true));
    }
    for (option, key) in [("only", "only"), ("at", "at"), ("skip", "skip")] {
        let values = line.values(option);
        if !values.is_empty() {
            asked.insert(key.to_string(), json!(values));
        }
    }
    Value::Object(asked)
}

/// Each property the run chose or registered, in order of id, with what's known of it.
fn properties(report: &Report, sources: &Sources<'_>) -> Vec<Value> {
    let mut verdicts: BTreeMap<&str, &str> = BTreeMap::new();
    for (id, _) in &report.passed {
        verdicts.insert(id, "passed");
    }
    for (id, _) in &report.failed {
        verdicts.insert(id, "failed");
    }
    for (id, _) in &report.inconclusive {
        verdicts.insert(id, "failed");
    }
    for id in &report.missing {
        verdicts.insert(id, "didntRun");
    }
    verdicts
        .into_iter()
        .map(|(id, verdict)| property(id, verdict, report, sources))
        .collect()
}

/// One property: who it is and where, its verdict, its event, its saved counterexample and its
/// corpus.
fn property(id: &str, verdict: &str, report: &Report, sources: &Sources<'_>) -> Value {
    let known = sources.after.iter().find(|(_, property)| property.id == id);
    let event = report
        .events
        .get(id)
        .and_then(|line| serde_json::from_str::<Value>(line).ok());
    let Some((module, property)) = known else {
        return json!({
            "id": id, "name": id, "module": ".", "task": null, "at": null,
            "verdict": verdict, "event": event, "counterexample": null, "corpus": 0,
        });
    };
    let saved = counterexamples::read(&module.files, id).ok().flatten();
    let counterexample = saved.map(|saved| {
        json!({
            "id": saved.id_or_computed(id),
            "file": shown(&saved.file, Path::new(&report.project)),
        })
    });
    let kept = corpus::read_kept(&corpus::dir(
        &module.dir.join(".proptastic/corpus"),
        &property.key,
    ))
    .map(|kept| kept.entries.len())
    .unwrap_or(0);
    let mut fields = identified(property);
    if let Value::Object(rest) = json!({
        "module": shown(&module.dir, Path::new(&report.project)),
        "task": property.task,
        "at": property.at,
        "verdict": verdict,
        "event": event,
        "counterexample": counterexample,
        "corpus": kept,
    }) {
        fields.extend(rest);
    }
    Value::Object(fields)
}

/// Who a report's property is, as its fields begin: its id, its name, and then the name its
/// framework shows only where there's one, as the report's schema has it (decision 180).
fn identified(property: &Named) -> Map<String, Value> {
    let mut fields = Map::new();
    fields.insert("id".into(), json!(property.id));
    fields.insert("name".into(), json!(select::header(property)));
    if let Some(display) = &property.display_name {
        fields.insert("displayName".into(), json!(display));
    }
    fields
}

/// Whether `event` is of a property that failed with no counterexample (decision 218).
pub(crate) fn inconclusive(event: &Value) -> bool {
    event["reason"] == "property-inconclusive"
}

/// A report's property as people read it: its `name`, then its `displayName`, quoted, when it has
/// one (decision 180).
pub(crate) fn named(property: &Value) -> String {
    let name = property["name"].as_str().unwrap_or_default().to_string();
    let id = property["id"].as_str().unwrap_or_default();
    names::labelled(name, property["displayName"].as_str(), id)
}

/// What changed since `previous`: the properties newly failing, and those fixed.
fn changes(properties: &[Value], previous: &Value) -> Value {
    let before: BTreeMap<&str, &str> = previous["properties"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| Some((p["id"].as_str()?, p["verdict"].as_str()?)))
        .collect();
    let mut newly_failing = Vec::new();
    let mut fixed = Vec::new();
    for property in properties {
        let (Some(id), Some(now)) = (property["id"].as_str(), property["verdict"].as_str()) else {
            continue;
        };
        match (before.get(id).copied(), now) {
            (Some("failed"), "failed") | (_, "didntRun") => {}
            (_, "failed") => newly_failing.push(id),
            (Some("failed"), "passed") => fixed.push(id),
            _ => {}
        }
    }
    json!({ "newlyFailing": newly_failing, "fixed": fixed })
}

/// `path` as typed from `here`: relative when it's within `here`, `.` for `here` itself, else
/// whole.
fn shown(path: &Path, here: &Path) -> String {
    let (path, here) = (canonical(path), canonical(here));
    match path.strip_prefix(&here) {
        Ok(inside) if inside.as_os_str().is_empty() => ".".to_string(),
        Ok(inside) => inside.display().to_string(),
        Err(_) => path.display().to_string(),
    }
}

/// `path` with its nearest directory that exists resolved, as `/tmp` is `/private/tmp` on macOS,
/// and the rest as it is.
fn canonical(path: &Path) -> PathBuf {
    for base in path.ancestors() {
        if let Ok(resolved) = std::fs::canonicalize(base) {
            // Joining nothing would end the path in a separator.
            return match path.strip_prefix(base) {
                Ok(rest) if !rest.as_os_str().is_empty() => resolved.join(rest),
                _ => resolved,
            };
        }
    }
    path.to_path_buf()
}

#[cfg(test)]
mod tests;
