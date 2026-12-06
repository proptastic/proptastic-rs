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

#[test]
fn a_package_that_depends_on_nothing_has_no_library() {
    let dir = packages(&[package("app", "app", "")]);
    let found = workspace(&dir.join("app/src"), Some(&cargo_path())).unwrap();
    assert_eq!(found.root, dir.join("app"));
    assert!(!found.proptastic);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn the_library_in_the_graph_is_found_directly_or_through_another_package() {
    let dir = packages(&[
        package("direct", "direct", "proptastic = { path = \"../library\" }"),
        package("through", "through", "middle = { path = \"../middle\" }"),
        package("middle", "middle", "proptastic = { path = \"../library\" }"),
        package("other", "other", "plain = { path = \"../plain\" }"),
        package("plain", "plain", ""),
        package("library", "proptastic", ""),
    ]);
    let path = cargo_path();
    for (member, proptastic) in [
        ("direct", true),
        ("through", true),
        ("other", false),
        ("library", true),
    ] {
        let found = workspace(&dir.join(member), Some(&path)).unwrap();
        assert_eq!(found.proptastic, proptastic, "{member}");
    }
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_member_reads_as_its_workspace() {
    let mut files = vec![(
        "Cargo.toml".to_string(),
        "[workspace]\nmembers = [\"app\"]\nresolver = \"2\"\n".to_string(),
    )];
    files.extend(package("app", "app", ""));
    let files: Vec<(&str, &str)> = files
        .iter()
        .map(|(f, t)| (f.as_str(), t.as_str()))
        .collect();
    let dir = tree(&files);
    let found = workspace(&dir.join("app"), Some(&cargo_path())).unwrap();
    assert_eq!(found.root, dir);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_manifest_cargo_cant_read_is_said_in_cargos_words() {
    let dir = tree(&[("Cargo.toml", "[package\n")]);
    let Err(Unread::Failed(said)) = workspace(&dir, Some(&cargo_path())) else {
        panic!("cargo read a broken manifest");
    };
    assert!(said.starts_with("error:"), "{said}");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn no_cargo_on_the_path_is_said() {
    let dir = tree(&[]);
    let empty = dir.display().to_string();
    assert_eq!(workspace(&dir, Some(&empty)), Err(Unread::NoCargo));
    assert_eq!(workspace(&dir, None), Err(Unread::NoCargo));
    std::fs::remove_dir_all(dir).ok();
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

#[cfg(unix)]
#[test]
fn the_whole_graph_is_read_only_when_the_members_cant_settle_it() {
    // The graph says the opposite of the members, so the answer shows which was read.
    let cases: [(Listed<'_>, Listed<'_>, bool); 7] = [
        (&[("app", &[LIBRARY])], &[], true),
        (&[("app", &["serde", LIBRARY])], &[], true),
        (&[("app", &[LIBRARY]), ("other", &["serde"])], &[], true),
        (
            &[("app", &[]), ("other", &["serde"])],
            &[(LIBRARY, &[])],
            true,
        ),
        (&[(LIBRARY, &[])], &[], true),
        (&[("app", &[])], &[(LIBRARY, &[])], false),
        (
            &[("app", &["serde"])],
            &[("app", &[]), (LIBRARY, &[])],
            true,
        ),
    ];
    for (members, graph, proptastic) in cases {
        let (dir, path) = stand_in(&listing(members), &listing(graph));
        let found = workspace(&dir, Some(&path)).unwrap();
        assert_eq!(
            found,
            Workspace {
                root: PathBuf::from("/w"),
                target: PathBuf::from("/w/out"),
                proptastic,
                packages: members
                    .iter()
                    .map(|(name, _)| Package {
                        name: name.to_string(),
                        dir: PathBuf::from(format!("/w/{name}")),
                        targets: Vec::new(),
                    })
                    .collect(),
            },
            "{members:?}"
        );
        std::fs::remove_dir_all(dir).ok();
    }
}

#[cfg(unix)]
#[test]
fn a_member_cargo_doesnt_name_or_place_isnt_one() {
    let members = serde_json::json!({
        "workspace_root": "/w",
        "target_directory": "/w/target",
        "packages": [
            {
                "name": "bank",
                "manifest_path": "/w/bank/Cargo.toml",
                "dependencies": [],
                "targets": [
                    { "kind": ["test"], "name": "tests", "src_path": "/w/bank/tests/it/main.rs" },
                    { "kind": [], "name": "kindless", "src_path": "/w/bank/src/k.rs" },
                    { "kind": ["bin"], "src_path": "/w/bank/src/main.rs" },
                    { "kind": ["bin"], "name": "rootless" },
                ],
            },
            { "manifest_path": "/w/nameless/Cargo.toml", "dependencies": [] },
            { "name": "placeless", "dependencies": [] },
            { "name": "rootless", "manifest_path": "/", "dependencies": [] },
        ],
    });
    let (dir, path) = stand_in(&members.to_string(), "{}");
    let found = workspace(&dir, Some(&path)).unwrap();
    assert_eq!(
        found.packages,
        [Package {
            name: "bank".to_string(),
            dir: PathBuf::from("/w/bank"),
            targets: vec![Target {
                kind: "test".to_string(),
                name: "tests".to_string(),
                root: PathBuf::from("/w/bank/tests/it/main.rs"),
            }],
        }]
    );
    std::fs::remove_dir_all(dir).ok();
}

#[cfg(unix)]
#[test]
fn metadata_without_its_places_or_json_is_said() {
    let cases = [
        (
            "{\"packages\": []}",
            "cargo metadata named no workspace root",
        ),
        (
            "{\"workspace_root\": \"/w\", \"packages\": []}",
            "cargo metadata named no workspace root",
        ),
        ("not json", "cargo metadata wrote no JSON"),
    ];
    for (members, said) in cases {
        let (dir, path) = stand_in(members, "{}");
        let Err(Unread::Failed(message)) = workspace(&dir, Some(&path)) else {
            panic!("{members} was read");
        };
        assert!(message.starts_with(said), "{members}: {message}");
        std::fs::remove_dir_all(dir).ok();
    }
}

#[cfg(unix)]
#[test]
fn a_graph_cargo_cant_read_is_said() {
    let (dir, path) = stand_in(&listing(&[("app", &["serde"])]), "not json");
    let Err(Unread::Failed(message)) = workspace(&dir, Some(&path)) else {
        panic!("a graph that isn't JSON was read");
    };
    assert!(
        message.starts_with("cargo metadata wrote no JSON"),
        "{message}"
    );
    std::fs::remove_dir_all(dir).ok();
}

#[cfg(unix)]
#[test]
fn a_cargo_that_cant_start_is_said() {
    let dir = tree(&[]);
    script(&dir.join("cargo"), "#!/nowhere/sh\n");
    let path = dir.display().to_string();
    let Err(Unread::Failed(message)) = workspace(&dir, Some(&path)) else {
        panic!("a cargo that can't start ran");
    };
    assert!(message.starts_with("couldn't run "), "{message}");
    std::fs::remove_dir_all(dir).ok();
}
