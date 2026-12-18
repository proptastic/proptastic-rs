//! The READMEs: the repository's, and the crate's, which crates.io shows. They're the first Rust a
//! reader sees, so each Rust block in them is marked with where it comes from, and held to it:
//! `<!-- snippet: a b -->`, those snippets, a blank line between; and a text block under
//! `<!-- capture: <file> -->`, that file, which a test of the library holds to what a property
//! printed. A snippet is a region of this crate's, as the site's are, or of the library's tests a
//! README names. The properties the READMEs show that pass run here, as plain tests.

mod support;

use std::collections::BTreeMap;

use support::{root, snippets, sources};

// snippet: readme-use
use proptastic::{for_all, integers, lists};
// end snippet

// snippet: readme-sorting
#[test]
fn sorting_keeps_every_element() {
    for_all(lists(integers::<i32>())).check(|list| {
        let mut sorted = list.clone();
        sorted.sort();
        assert_eq!(sorted.len(), list.len());
    });
}
// end snippet

/// The app the crate's README checks: a till that totals prices, awaited as a service would be.
struct App;

impl App {
    async fn total(&self, prices: &[u32]) -> u32 {
        tokio::task::yield_now().await;
        prices.iter().sum()
    }
}

/// Starts the app, as a test's setup would.
async fn start() -> App {
    App
}

// snippet: readme-async
#[tokio::test]
async fn totals_add_up() {
    let app = start().await;
    for_all(lists(integers::<u32>().at_most(99)))
        .check_async(async |prices| {
            assert_eq!(app.total(&prices).await, prices.iter().sum::<u32>());
        })
        .await;
}
// end snippet

/// The READMEs, by their path in the repository.
const READMES: [&str; 2] = ["README.md", "crates/proptastic/README.md"];

/// The library's test the repository's README shows failing, beside the golden that holds what it
/// prints.
const LIBRARY: &str = "crates/proptastic/tests/report/rerun.rs";

/// Where a golden's `$DIR` is, the directory its test ran in: a reader's run writes to the
/// default, `target/proptastic`.
const DIR: (&str, &str) = ("$DIR", "target/proptastic");

/// A fenced block of a README: the marker above it, if any, its language, and its lines.
struct Block {
    marker: Option<String>,
    language: String,
    body: String,
}

/// The fenced blocks of the README at `path`, in order, each with the marker on the last line
/// before it that isn't blank, if that line is one.
// `cfg(test)` marks a helper as a test's, where clippy lets `unwrap` stand as its assertion.
#[cfg(test)]
fn blocks(path: &str) -> Vec<Block> {
    let text = std::fs::read_to_string(root().join(path)).unwrap();
    let mut found = Vec::new();
    let mut marker: Option<String> = None;
    let mut open: Option<(String, Vec<&str>)> = None;
    for line in text.lines() {
        if let Some((language, lines)) = &mut open {
            if line == "```" {
                found.push(Block {
                    marker: marker.take(),
                    language: std::mem::take(language),
                    body: format!("{}\n", lines.join("\n")),
                });
                open = None;
            } else {
                lines.push(line);
            }
        } else if let Some(fence) = line.strip_prefix("```") {
            let language = fence.split_whitespace().next().unwrap_or_default();
            open = Some((language.to_string(), Vec::new()));
        } else if let Some(said) = line
            .strip_prefix("<!-- ")
            .and_then(|rest| rest.strip_suffix(" -->"))
        {
            marker = Some(said.to_string());
        } else if !line.trim().is_empty() {
            marker = None;
        }
    }
    assert!(open.is_none(), "{path} has a block with no end");
    found
}

/// Each block of every README marked `kind`, with what its marker names and the README it's in.
fn marked(kind: &str) -> Vec<(&'static str, Block, String)> {
    let prefix = format!("{kind}: ");
    READMES
        .iter()
        .flat_map(|path| blocks(path).into_iter().map(move |block| (*path, block)))
        .filter_map(|(path, block)| {
            let named = block.marker.as_deref()?.strip_prefix(&prefix)?.to_string();
            Some((path, block, named))
        })
        .collect()
}

/// Every snippet a README may show: this crate's, and the library test's it names.
#[cfg(test)]
fn all_snippets() -> BTreeMap<String, String> {
    let mut files = sources();
    files.push(root().join(LIBRARY));
    snippets(&files)
}

#[test]
fn every_rust_block_is_marked() {
    for path in READMES {
        for block in blocks(path) {
            assert!(
                block.language != "rust" || block.marker.is_some(),
                "{path}: a Rust block no test holds:\n{}",
                block.body
            );
        }
    }
}

#[test]
fn each_snippet_block_is_its_snippets() {
    let snippets = all_snippets();
    let marked = marked("snippet");
    assert!(marked.len() >= 5, "the READMEs' snippets: {}", marked.len());
    for (path, block, names) in marked {
        let named: Vec<&str> = names
            .split_whitespace()
            .map(|name| {
                snippets
                    .get(name)
                    .unwrap_or_else(|| panic!("{path}: no snippet {name}"))
                    .as_str()
            })
            .collect();
        assert_eq!(block.body, named.join("\n"), "{path}'s block of {names}");
    }
}

#[test]
fn each_capture_block_is_its_capture() {
    let marked = marked("capture");
    assert!(!marked.is_empty(), "the READMEs show a failure");
    for (path, block, file) in marked {
        let captured = std::fs::read_to_string(root().join(&file))
            .unwrap_or_else(|error| panic!("{path}: {file}: {error}"));
        let (golden, default) = DIR;
        assert_eq!(
            block.body,
            captured.replace(golden, default),
            "{path}'s block of {file}"
        );
    }
}
