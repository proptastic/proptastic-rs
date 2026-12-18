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
use std::path::Path;

use support::{docs, regions, snippets, sources, stripped, walk, writing};

/// The widest a snippet's line may be: what a page's code column shows without scrolling.
const WIDTH: usize = 80;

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
    let snippets = snippets(&sources());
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
    let snippets = snippets(&sources());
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
