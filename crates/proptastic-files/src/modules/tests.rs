use super::*;

/// A crate in a fresh directory, with each of `files`, a path and its text.
fn sources(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("proptastic-modules-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (file, text) in files {
        let path = dir.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    dir
}

/// `path` with `/` between its parts, on every system.
fn slashed(path: &Path) -> String {
    let parts: Vec<String> = path
        .components()
        .map(|part| part.as_os_str().to_string_lossy().into_owned())
        .collect();
    parts.join("/")
}

/// The files `reached` finds from `root`, each within `dir`, with `/` between their parts.
fn within(dir: &Path, root: &str) -> Vec<String> {
    reached(&dir.join(root))
        .iter()
        .map(|file| slashed(file.strip_prefix(dir).unwrap()))
        .collect()
}

#[test]
fn a_binary_s_root_reaches_the_modules_it_declares_and_theirs() {
    let dir = sources(
        "main",
        &[
            (
                "src/main.rs",
                "mod input;\n#[cfg(test)]\nmod tests;\nfn main() {}\n",
            ),
            ("src/input.rs", "pub(crate) mod read;\n"),
            ("src/input/read.rs", ""),
            ("src/tests/mod.rs", "mod properties;\n"),
            ("src/tests/properties.rs", ""),
            ("src/lib.rs", "pub mod colors;\n"),
            ("src/colors.rs", ""),
        ],
    );
    assert_eq!(
        within(&dir, "src/main.rs"),
        [
            "src/input/read.rs",
            "src/input.rs",
            "src/main.rs",
            "src/tests/mod.rs",
            "src/tests/properties.rs",
        ]
    );
    assert_eq!(within(&dir, "src/lib.rs"), ["src/colors.rs", "src/lib.rs"]);
    assert!(reaches(
        &dir.join("src/main.rs"),
        &dir.join("src/./tests/../tests/properties.rs")
    ));
    assert!(!reaches(
        &dir.join("src/main.rs"),
        &dir.join("src/colors.rs")
    ));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn an_integration_test_s_root_owns_its_directory_whatever_its_name() {
    let dir = sources(
        "integration",
        &[
            ("tests/integration/main.rs", "mod properties;\n"),
            ("tests/integration/properties.rs", "mod dates;\n"),
            ("tests/integration/properties/dates.rs", ""),
            ("tests/transfers.rs", "mod common;\n"),
            ("tests/common.rs", ""),
        ],
    );
    assert_eq!(
        within(&dir, "tests/integration/main.rs"),
        [
            "tests/integration/main.rs",
            "tests/integration/properties/dates.rs",
            "tests/integration/properties.rs",
        ]
    );
    assert_eq!(
        within(&dir, "tests/transfers.rs"),
        ["tests/common.rs", "tests/transfers.rs"]
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_path_attribute_names_the_file_from_the_declaring_file_s_directory() {
    let dir = sources(
        "path",
        &[
            (
                "src/main.rs",
                "#[cfg(test)] #[path = \"checks/all.rs\"] mod tests;\n\
                 #[path = \"../shared/util.rs\"]\n// the helpers\n\nmod util;\n",
            ),
            (
                "src/checks/all.rs",
                "#[path = \"more.rs\"]\npub mod more;\n",
            ),
            ("src/checks/more.rs", ""),
            ("shared/util.rs", ""),
        ],
    );
    assert_eq!(
        within(&dir, "src/main.rs"),
        [
            "shared/util.rs",
            "src/checks/all.rs",
            "src/checks/more.rs",
            "src/main.rs"
        ]
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn what_isn_t_a_module_of_its_own_file_is_passed_over() {
    let dir = sources(
        "inline",
        &[
            (
                "src/main.rs",
                "mod inline {\n}\nmod gone;\nmod r#type;\n#[path = \"x.rs\"]\nfn f() {}\nmod after;\n\
                 #[unclosed\nmod a b;\nmod a-b;\nmod my_mod;\npub(in crate::x mod odd;\nmod ;\n\
                 #[pathless] mod plain;\n#[path = x.rs] mod bare;\n#[path = \"x.rs] mod open;\n",
            ),
            ("src/type.rs", ""),
            ("src/after.rs", ""),
            ("src/a b.rs", ""),
            ("src/a-b.rs", ""),
            ("src/my_mod.rs", ""),
            ("src/plain.rs", ""),
            ("src/bare.rs", ""),
            ("src/open.rs", ""),
            ("src/x.rs", ""),
            ("src/inline.rs", ""),
        ],
    );
    assert_eq!(
        within(&dir, "src/main.rs"),
        [
            "src/after.rs",
            "src/bare.rs",
            "src/main.rs",
            "src/my_mod.rs",
            "src/open.rs",
            "src/plain.rs",
            "src/type.rs"
        ]
    );
    assert!(reached(&dir.join("src/none.rs")).is_empty());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_module_twice_declared_or_in_a_cycle_is_read_once() {
    let dir = sources(
        "cycle",
        &[
            ("src/main.rs", "mod a;\n#[path = \"a.rs\"]\nmod again;\n"),
            ("src/a.rs", "#[path = \"main.rs\"]\nmod back;\n"),
        ],
    );
    assert_eq!(within(&dir, "src/main.rs"), ["src/a.rs", "src/main.rs"]);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_path_is_normal_without_asking_the_file_system() {
    for (path, expected) in [
        ("a/./b/../c.rs", "a/c.rs"),
        ("/w/src/../tests/x.rs", "/w/tests/x.rs"),
        ("../up.rs", "../up.rs"),
        ("../../up.rs", "../../up.rs"),
        ("a/../../b.rs", "../b.rs"),
    ] {
        assert_eq!(normal(Path::new(path)), PathBuf::from(expected), "{path}");
    }
}

#[test]
fn a_file_with_no_directory_or_no_stem_declares_nothing() {
    let declared = Declared {
        name: "tests".to_string(),
        path: None,
    };
    assert_eq!(found(Path::new("/"), true, &declared), None);
    assert_eq!(found(Path::new("src/.."), false, &declared), None);
}
