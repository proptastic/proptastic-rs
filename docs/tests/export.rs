//! What proptastic's docs site shows for Rust, in one file: `docs/rust.json`, each snippet by name
//! and each capture by `<file>/<test>`, which proptastic pins at a commit (its
//! `scripts/pin-rust.sh`) as it pins the CLI's docs. A snippet is the code between
//! `// snippet: <name>` and `// end snippet` in a file of this crate (`# snippet:` in a TOML
//! file), moved left as far as its lines all go; the captures are `docs/output/`, which each
//! page's file holds to what its properties print, and `coloured` each capture's run in colour,
//! where it has one (`docs/output/<file>/<test>.ansi`), which the site shows in its place. So the
//! site shows only code that compiles and runs here, and only what it printed. `just docs-output`
//! writes the file again.

mod support;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use support::{docs, stripped, writing};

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

/// Each capture under `docs/output/` with the extension `kind`, `txt` or `ansi`, by
/// `<file>/<test>`.
#[cfg(test)]
fn outputs(kind: &str) -> BTreeMap<String, String> {
    let root = docs().join("output");
    let mut files = Vec::new();
    if root.is_dir() {
        walk(&root, &mut files);
    }
    files
        .into_iter()
        .filter(|file| file.extension().is_some_and(|extension| extension == kind))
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
    let (outputs, coloured) = (outputs("txt"), outputs("ansi"));
    let export = serde_json::json!({
        "coloured": coloured,
        "outputs": outputs,
        "snippets": snippets,
    });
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

/// The site shows a capture's run in colour in its place, so it must say just what the capture
/// does: its colour taken out, it's the capture.
#[test]
fn each_coloured_capture_is_its_capture() {
    let (outputs, coloured) = (outputs("txt"), outputs("ansi"));
    assert!(
        coloured.len() > 100,
        "the captures in colour: {}",
        coloured.len()
    );
    for (name, text) in &coloured {
        assert!(text.contains('\u{1b}'), "{name}.ansi has no colour");
        assert_eq!(
            Some(&stripped(text)),
            outputs.get(name),
            "{name}.ansi, its colour taken out, isn't {name}.txt"
        );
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

#[test]
fn stripping_takes_out_only_the_colour() {
    let text = "\u{1b}[1;31mfailed\u{1b}[0m after \u{1b}[2m3\u{1b}[m tries \u{1b}[x \u{1b}[";
    assert_eq!(stripped(text), "failed after 3 tries \u{1b}[x \u{1b}[");
}
