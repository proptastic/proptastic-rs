//! The command reference the docs are written from: `docs/commands.json`, in the family's shape
//! (`proptastic.commands/v1`), for the docs site's reference pages, and `docs/reference/commands.md`,
//! the same as a page GitHub shows. Both are what the CLI's declarations write, so the docs can't
//! offer an option the parser doesn't take. `just docs-output` writes them again.

use std::path::{Path, PathBuf};

use proptastic_cli::Proptastic;
use tastic_cli::commands;

fn docs() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs")
}

/// Whether this run writes what's kept, `PROPTASTIC_DOCS_WRITE=1`, rather than checks it.
fn writing() -> bool {
    std::env::var_os("PROPTASTIC_DOCS_WRITE").is_some_and(|value| value == "1")
}

#[test]
fn the_commands_reference_is_the_parsers_declarations() {
    for (name, now) in [
        ("commands.json", commands::json::<Proptastic>()),
        ("reference/commands.md", commands::markdown::<Proptastic>()),
    ] {
        let file = docs().join(name);
        let kept = std::fs::read_to_string(&file).unwrap_or_default();
        if kept != now {
            assert!(
                writing(),
                "docs/{name} isn't what the CLI declares: just docs-output"
            );
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(&file, now).unwrap();
        }
    }
}

#[test]
fn every_id_the_reference_names_is_a_counterexamples() {
    let json = commands::json::<Proptastic>();
    let model: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(model["schema"], "proptastic.commands/v1");
    let id = regex::Regex::new(r"\bc[0-9a-f]{6,}\b").unwrap();
    for found in id.find_iter(&json) {
        assert!(
            proptastic_cli::project::is_counterexample_id(found.as_str()),
            "{} isn't a counterexample's id, c and eight hex digits",
            found.as_str()
        );
    }
}
