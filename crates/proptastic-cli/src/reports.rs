//! proptastic's own report of a run (decision 76), apart from the build's test report: Surefire,
//! Gradle's HTML and an IDE show a property as one pass or one stack trace, and what proptastic
//! knows is lost there. `--report=KIND[:PATH]`, repeated, says which to write: `json`, `html` or
//! `sarif`, each into `report/` in proptastic's directory unless a path follows, or `none`.
//!
//! The JSON, `report.json`, is `proptastic.report/v1`: the run, and each property the run chose or
//! registered with its verdict, its event as the library wrote it, the counterexample saved for it
//! and the inputs kept in its corpus, built from the files the library left. It compares with the
//! report it replaces, naming the properties newly failing and those fixed.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use proptastic_files::{corpus, counterexamples};
use serde_json::{Value, json};

use crate::failure::{Code, Failure};
use crate::line::Line;
use crate::select::{self, Known};
use crate::summary::Report;

/// The report's file name, in its directory.
pub const JSON: &str = "report.json";

/// The directory reports go in, within proptastic's directory.
pub const DIR: &str = "report";

/// A report asked for: its kind, and where it goes when a path followed it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    pub kind: &'static str,
    pub path: Option<PathBuf>,
}

/// The reports `line` asks for: by default the JSON; none with `none`. A kind not built yet is
/// said, before anything runs.
pub fn asked(line: &Line) -> Result<Vec<Asked>, Failure> {
    let given = line.values("report");
    if given.is_empty() {
        return Ok(vec![Asked {
            kind: "json",
            path: None,
        }]);
    }
    let mut reports = Vec::new();
    for value in given {
        let (kind, path) = match value.split_once(':') {
            Some((kind, path)) => (kind, Some(PathBuf::from(path))),
            None => (value, None),
        };
        match kind {
            "none" => return Ok(Vec::new()),
            "json" => reports.push(Asked { kind: "json", path }),
            other => {
                return Err(Code::OptionValue.with(format!(
                    "--report={other} isn't built yet: this proptastic writes the JSON report, \
                     report.json. To write it:\n  proptastic run --report=json"
                )));
            }
        }
    }
    Ok(reports)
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
    for asked in reports {
        let file = match &asked.path {
            Some(path) => sources.cwd.join(path),
            None => sources.files.join(DIR).join(JSON),
        };
        let previous = std::fs::read_to_string(&file)
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok());
        let value = json(report, sources, exit, previous.as_ref());
        let written = file
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&file, format!("{value:#}\n")));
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
        "edition": "java",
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
            "failed": report.failed.len(),
            "didntRun": report.missing.len(),
            "added": report.added.len(),
            "registered": report.registered,
        },
        "overridden": report.overridden.iter().map(|o| o.event()).collect::<Vec<_>>(),
        "warnings": report.warnings,
        "changes": previous.map(|previous| changes(&properties, previous)),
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
    if line.flag("no-shrink") {
        asked.insert("noShrink".to_string(), json!(true));
    }
    for (option, key) in [("only", "only"), ("at", "at")] {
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
    json!({
        "id": id,
        "name": select::header(property),
        "module": shown(&module.dir, Path::new(&report.project)),
        "task": property.task,
        "at": property.at,
        "verdict": verdict,
        "event": event,
        "counterexample": counterexample,
        "corpus": kept,
    })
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
            let rest = path.strip_prefix(base).unwrap_or(Path::new(""));
            return resolved.join(rest);
        }
    }
    path.to_path_buf()
}

#[cfg(test)]
mod tests;
