//! What proptastic's docs site shows for Rust, in one file: `docs/rust.json`, each snippet by name
//! and each capture by `<file>/<test>`, which proptastic pins at a commit (its
//! `scripts/pin-rust.sh`) as it pins the CLI's docs. A snippet is the code between
//! `// snippet: <name>` and `// end snippet` in a file of this crate (`# snippet:` in a TOML
//! file), moved left as far as its lines all go; the captures are `docs/output/`, which each
//! page's file holds to what its properties print. So the site shows only code that compiles and
//! runs here, and only what it printed. `just docs-output` writes the file again.

mod support;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use support::{docs, writing};

/// The widest a snippet's line may be: what a page's code column shows without scrolling.
const WIDTH: usize = 80;

/// The files snippets may be in: this crate's, and each sample project's beside it.
// `cfg(test)` marks a helper as a test's, where clippy lets `unwrap` stand as its assertion.
#[cfg(test)]
fn sources() -> Vec<PathBuf> {
    let mut found = Vec::new();
    walk(&docs(), &mut found);
    found.retain(|file| {
        let name = file.to_string_lossy();
        (name.ends_with(".rs") || name.ends_with(".toml")) && !name.contains("/support/")
    });
    found.sort();
    found
}

#[cfg(test)]
fn walk(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            if path.file_name().is_some_and(|name| name != "target") {
                walk(&path, found);
            }
        } else {
            found.push(path);
        }
    }
}

/// Each snippet in `text` by name, its lines moved left as far as they all go.
#[cfg(test)]
fn regions(text: &str, file: &Path, snippets: &mut BTreeMap<String, String>) {
    let mut open: Option<(String, String, Vec<&str>)> = None;
    for line in text.lines() {
        let trimmed = line.trim_start();
        if let Some((marker, name, lines)) = &mut open {
            if trimmed == format!("{marker} end snippet") {
                let body = dedent(lines);
                let previous = snippets.insert(name.clone(), body);
                assert!(previous.is_none(), "two snippets named {name}");
                open = None;
            } else {
                lines.push(line);
            }
            continue;
        }
        for marker in ["//", "#"] {
            if let Some(name) = trimmed.strip_prefix(&format!("{marker} snippet: ")) {
                open = Some((marker.to_string(), name.trim().to_string(), Vec::new()));
            }
        }
    }
    assert!(
        open.is_none(),
        "{} has a snippet with no end",
        file.display()
    );
}

#[cfg(test)]
fn dedent(lines: &[&str]) -> String {
    let indent = lines
        .iter()
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.len() - line.trim_start().len())
        .min()
        .unwrap_or(0);
    let body: Vec<&str> = lines
        .iter()
        .map(|line| line.get(indent..).unwrap_or("").trim_end())
        .collect();
    format!("{}\n", body.join("\n").trim_end())
}

/// Each capture under `docs/output/`, by `<file>/<test>`.
#[cfg(test)]
fn outputs() -> BTreeMap<String, String> {
    let root = docs().join("output");
    let mut files = Vec::new();
    if root.is_dir() {
        walk(&root, &mut files);
    }
    files
        .into_iter()
        .filter(|file| file.extension().is_some_and(|extension| extension == "txt"))
        .map(|file| {
            let name = file.strip_prefix(&root).unwrap().with_extension("");
            let name = name.to_string_lossy().replace('\\', "/");
            (name, std::fs::read_to_string(&file).unwrap())
        })
        .collect()
}

#[test]
fn the_export_is_every_snippet_and_capture() {
    let mut snippets = BTreeMap::new();
    for file in sources() {
        regions(
            &std::fs::read_to_string(&file).unwrap(),
            &file,
            &mut snippets,
        );
    }
    // In the keys' order, as serde_json writes an object with `preserve_order` (which another
    // crate of the workspace may turn on) and without it.
    let export = serde_json::json!({ "outputs": outputs(), "snippets": snippets });
    let now = format!("{}\n", serde_json::to_string_pretty(&export).unwrap());
    let file = docs().join("rust.json");
    if std::fs::read_to_string(&file).unwrap_or_default() != now {
        assert!(
            writing(),
            "docs/rust.json isn't this crate's snippets and captures: just docs-output"
        );
        std::fs::write(&file, now).unwrap();
    }
}

#[test]
fn every_snippet_fits_the_page() {
    let mut snippets = BTreeMap::new();
    for file in sources() {
        regions(
            &std::fs::read_to_string(&file).unwrap(),
            &file,
            &mut snippets,
        );
    }
    let wide: Vec<String> = snippets
        .iter()
        .flat_map(|(name, body)| {
            body.lines()
                .filter(|line| line.chars().count() > WIDTH)
                .map(move |line| format!("{name}: {line}"))
        })
        .collect();
    assert!(
        wide.is_empty(),
        "lines wider than a page's {WIDTH} columns:\n{}",
        wide.join("\n")
    );
}

#[test]
fn a_region_is_its_lines_moved_left() {
    let text =
        "mod a {\n    // snippet: two\n    fn b() {\n        c();\n    }\n    // end snippet\n}\n";
    let mut snippets = BTreeMap::new();
    regions(text, Path::new("a.rs"), &mut snippets);
    assert_eq!(snippets["two"], "fn b() {\n    c();\n}\n");
}
