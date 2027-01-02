use super::*;
#[cfg(unix)]
use crate::script::script;

static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// A fresh directory with `files`, each with its text.
fn tree(files: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "proptastic-cargo-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    for (file, text) in files {
        let path = dir.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    std::fs::canonicalize(dir).unwrap()
}

/// A package's `Cargo.toml` and its empty `src/lib.rs`, in `dir`, with `dependencies`.
fn package(dir: &str, name: &str, dependencies: &str) -> [(String, String); 2] {
    [
        (
            format!("{dir}/Cargo.toml"),
            format!(
                "[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n\
                 [dependencies]\n{dependencies}"
            ),
        ),
        (format!("{dir}/src/lib.rs"), String::new()),
    ]
}

/// The packages, laid out as a tree.
fn packages(each: &[[(String, String); 2]]) -> PathBuf {
    let files: Vec<(&str, &str)> = each
        .iter()
        .flatten()
        .map(|(file, text)| (file.as_str(), text.as_str()))
        .collect();
    tree(&files)
}

/// The PATH's value, with the cargo running these tests first on it when cargo runs them: a
/// test binary run alone, as mutastic runs it, has no `CARGO`, and finds the PATH's.
fn cargo_path() -> String {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let running =
        std::env::var_os("CARGO").map(|cargo| Path::new(&cargo).parent().unwrap().to_path_buf());
    let dirs = running.into_iter().chain(std::env::split_paths(&path));
    std::env::join_paths(dirs).unwrap().into_string().unwrap()
}

/// A directory with a stand-in `cargo` that answers `--no-deps` with `members` and the whole
/// graph with `graph`, and the PATH's value that finds it.
#[cfg(unix)]
fn stand_in(members: &str, graph: &str) -> (PathBuf, String) {
    let dir = tree(&[("members.json", members), ("graph.json", graph)]);
    script(
        &dir.join("cargo"),
        "#!/bin/sh\nhere=$(dirname \"$0\")\ncase \"$*\" in\n  *--no-deps*) cat \"$here/members.json\" ;;\n  *) cat \"$here/graph.json\" ;;\nesac\n",
    );
    let path = dir.display().to_string();
    (dir, path)
}

/// Packages, each named with its dependencies' names.
#[cfg(unix)]
type Listed<'a> = &'a [(&'a str, &'a [&'a str])];

/// The metadata of a workspace at `/w`, its packages each named with its dependencies' names.
#[cfg(unix)]
fn listing(packages: Listed<'_>) -> String {
    let packages: Vec<Value> = packages
        .iter()
        .map(|(name, dependencies)| {
            let dependencies: Vec<Value> = dependencies
                .iter()
                .map(|name| serde_json::json!({ "name": name }))
                .collect();
            let manifest = format!("/w/{name}/Cargo.toml");
            serde_json::json!({
                "name": name,
                "manifest_path": manifest,
                "dependencies": dependencies,
            })
        })
        .collect();
    serde_json::json!({
        "packages": packages,
        "workspace_root": "/w",
        "target_directory": "/w/out",
    })
    .to_string()
}

/// A feature is on by default when `default` turns it on, or one that it does.
#[test]
fn the_features_on_by_default_are_followed_to_those_they_turn_on() {
    let package = serde_json::json!({"features": {
        "default": ["std", "props"],
        "props": ["laws", "default"],
        "laws": [],
        "std": [],
        "slow": ["laws"],
    }});
    let on: Vec<String> = defaults_of(&package).into_iter().collect();
    assert_eq!(on, ["laws", "props", "std"]);
    assert!(defaults_of(&serde_json::json!({"features": {"slow": []}})).is_empty());
}

/// The tests that start a process or wait on the clock: the end-to-end tier.
mod e2e;
