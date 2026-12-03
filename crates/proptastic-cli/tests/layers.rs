//! The workspace's crates keep to their layers, as ARCHITECTURE.md's table says: `cli` uses the
//! crates below it, and nothing reaches up. `proptastic-files` is the bottom, pure parsing that
//! knows no build tool, no terminal and no source, so it depends on none of the others.
//!
//! This asks Cargo for each member's dependencies and fails on one that names a member in a higher
//! layer or its own, and on a member the layers don't place.

use std::process::Command;

use serde_json::Value;

/// The layers, top first; a crate may use those in the layers below its own.
const LAYERS: &[&[&str]] = &[
    &["proptastic-cli"],
    &["proptastic-hosts", "proptastic-pin"],
    &["proptastic-files"],
];

fn layer_of(name: &str) -> Option<usize> {
    LAYERS.iter().position(|layer| layer.contains(&name))
}

#[test]
fn each_crate_uses_only_the_layers_below_its_own() {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let output = Command::new(cargo)
        .args([
            "metadata",
            "--format-version",
            "1",
            "--no-deps",
            "--offline",
        ])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let metadata: Value = serde_json::from_slice(&output.stdout).unwrap();
    let mut wrong = Vec::new();
    for package in metadata["packages"].as_array().unwrap() {
        let name = package["name"].as_str().unwrap();
        let Some(own) = layer_of(name) else {
            wrong.push(format!(
                "{name} isn't in a layer: place it in LAYERS and ARCHITECTURE.md"
            ));
            continue;
        };
        for dependency in package["dependencies"].as_array().unwrap() {
            let used = dependency["name"].as_str().unwrap();
            if layer_of(used).is_some_and(|theirs| theirs <= own) {
                wrong.push(format!(
                    "{name} uses {used}, which isn't in a layer below it"
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
