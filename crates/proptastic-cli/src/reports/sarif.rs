//! The run as SARIF 2.1.0, `report.sarif`, as mutastic writes its own: what code scanning reads,
//! GitHub's alerts on a pull request's lines and Jenkins' Warnings NG among them.
//!
//! One result for each property that failed, an error at the line its `forAll` is on, with the
//! input, the pin and the rerun line, under the rule `proptastic/counterexample`; one that failed
//! with no counterexample has its message, under `proptastic/no-counterexample`. Its
//! `partialFingerprints` carries the counterexample's id, which stays the same when code above it
//! moves, so an alert follows its counterexample. A result never has a `fixes` entry: whether the
//! code or the property is wrong is for a person to say.
//!
//! Paths are relative to the git repository the project is in, as code scanning resolves them
//! against the repository's root, or to the project where there's no repository.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

pub const SCHEMA: &str = "https://json.schemastore.org/sarif-2.1.0.json";

/// The rule of a property with a counterexample.
pub const RULE: &str = "proptastic/counterexample";

/// The rule of a property that failed with no counterexample, listed when a run has one.
pub const NO_COUNTEREXAMPLE: &str = "proptastic/no-counterexample";

/// The key the counterexample's id goes under in `partialFingerprints`.
pub const FINGERPRINT: &str = "proptasticId/v1";

/// The source roots a manifest's `at` is under, within a source set: `src/test/java`.
const LANGUAGES: &[&str] = &["java", "kotlin", "groovy"];

/// `report`, a `proptastic.report/v1` document, as SARIF.
pub fn document(report: &Value) -> Value {
    let project = PathBuf::from(report["project"].as_str().unwrap_or("."));
    let base = project
        .ancestors()
        .find(|dir| dir.join(".git").exists())
        .map_or_else(|| project.clone(), Path::to_path_buf);
    let results: Vec<Value> = report["properties"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|property| property["verdict"] == "failed")
        .map(|property| result(property, &project, &base))
        .collect();
    let mut rules = vec![json!({
        "id": RULE,
        "shortDescription": { "text": "A property has a counterexample." },
        "fullDescription": { "text": "proptastic found an input the property fails \
            on. Fix the code, or the property if the property is wrong; pin the \
            input with its pin line, so it stays checked." },
        "defaultConfiguration": { "level": "error" },
        "properties": { "tags": ["property-based-testing", "tests"] },
    })];
    if results
        .iter()
        .any(|result| result["ruleId"] == NO_COUNTEREXAMPLE)
    {
        rules.push(no_counterexample());
    }
    json!({
        "$schema": SCHEMA,
        "version": "2.1.0",
        "runs": [{
            "tool": { "driver": {
                "name": "proptastic",
                "version": report["tool"]["version"],
                "informationUri": "https://github.com/proptastic/proptastic",
                "rules": rules,
            }},
            "originalUriBaseIds": { "%SRCROOT%": { "uri": directory_uri(&base) } },
            "results": results,
        }],
    })
}

/// The rule for a failure with no counterexample.
fn no_counterexample() -> Value {
    json!({
        "id": NO_COUNTEREXAMPLE,
        "shortDescription": { "text": "A property failed with no counterexample." },
        "fullDescription": { "text": "The property failed though no input broke its check: its \
            tries were mostly thrown away, or never reached a case it has to check. Its message \
            says which, and what to change." },
        "defaultConfiguration": { "level": "error" },
        "properties": { "tags": ["property-based-testing", "tests"] },
    })
}

/// What a result says of a failure on an input: the input, the check's message, and its pin and
/// rerun lines.
fn failed_said(name: &str, event: &Value) -> String {
    let input = event["counterexample"]["text"].as_str().unwrap_or_default();
    let mut said = match event["example"].as_u64() {
        Some(example) => format!("{name} failed on its example {example}"),
        None => format!("{name} has a counterexample: {}", input.replace('\n', "; ")),
    };
    if let Some(message) = event["assertion"].as_str().filter(|m| !m.is_empty()) {
        said.push_str(&format!(". {message}"));
    }
    if let Some(pin) = event["pin"].as_str() {
        said.push_str(&format!(". Pin it: {pin}"));
    }
    if let Some(rerun) = event["rerun"].as_str() {
        said.push_str(&format!(". Rerun: {rerun}"));
    }
    said
}

/// A failed property as a result, at its `forAll` where the manifest says where that is.
fn result(property: &Value, project: &Path, base: &Path) -> Value {
    let event = &property["event"];
    let name = super::named(property);
    let (rule, index, said) = if super::inconclusive(event) {
        let rendered = event["rendered"].as_str().unwrap_or_default();
        let said = format!("{name} failed with no counterexample: {rendered}");
        (NO_COUNTEREXAMPLE, 1, said)
    } else {
        (RULE, 0, failed_said(&name, event))
    };
    let id = event["id"]
        .as_str()
        .or_else(|| property["id"].as_str())
        .unwrap_or_default();
    let mut entry = json!({
        "ruleId": rule,
        "ruleIndex": index,
        "level": "error",
        "message": { "text": said },
        "partialFingerprints": { FINGERPRINT: id },
        "properties": {
            "property": property["id"],
            "counterexample": event["id"],
            "seed": event["seed"],
        },
    });
    if let Some(at) = property["at"].as_object() {
        let module = match property["module"].as_str().unwrap_or(".") {
            "." => project.to_path_buf(),
            module => project.join(module),
        };
        let file = source(&module, at["path"].as_str().unwrap_or_default());
        let relative = file.strip_prefix(base).unwrap_or(&file);
        entry["locations"] = json!([{ "physicalLocation": {
            "artifactLocation": {
                "uri": relative.display().to_string().replace('\\', "/"),
                "uriBaseId": "%SRCROOT%",
            },
            "region": { "startLine": at["line"] },
        }}]);
    }
    entry
}

/// The file `path`, as a manifest's `at` names it under its source root, in `module`: under one
/// of its source sets, `src/test/java/com/example/SortTest.java`, where one has it; else `path`
/// as it is, from the module.
fn source(module: &Path, path: &str) -> PathBuf {
    let sets = std::fs::read_dir(module.join("src"))
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|set| set.path());
    let mut found: Vec<PathBuf> = sets
        .flat_map(|set| {
            LANGUAGES
                .iter()
                .map(move |language| set.join(language).join(path))
        })
        .filter(|file| file.is_file())
        .collect();
    found.sort();
    found
        .into_iter()
        .next()
        .unwrap_or_else(|| module.join(path))
}

/// `file:///code/shop/`: a directory as a URI, ending in `/`, as a base must.
fn directory_uri(dir: &Path) -> String {
    let path = dir.display().to_string().replace('\\', "/");
    let path = if path.starts_with('/') {
        path
    } else {
        format!("/{path}")
    };
    if path.ends_with('/') {
        format!("file://{path}")
    } else {
        format!("file://{path}/")
    }
}
