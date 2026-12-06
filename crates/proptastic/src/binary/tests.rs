use super::*;

/// A package `name`, for the test `case`, in a workspace at a fresh directory, `crates/<name>`,
/// with each of `files`, a path and its text.
fn package(case: &str, name: &str, files: &[(&str, &str)]) -> PathBuf {
    let root =
        std::env::temp_dir().join(format!("proptastic-binary-{case}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let dir = root.join("crates").join(name);
    for (file, text) in files {
        let path = dir.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    dir
}

/// What a test binary of `package`, in `dir`, built by cargo as `binary`, sees.
fn under_cargo(package: &str, dir: &Path, binary: &str) -> Seen {
    Seen {
        nextest: None,
        package: Some(package.into()),
        manifest_dir: Some(dir.to_path_buf()),
        binary: Some(dir.join("../../target/debug/deps").join(binary)),
    }
}

/// The binary id a property called from `file` has in the test binary `binary` of `package`.
fn id_in(package: &str, dir: &Path, binary: &str, file: &str) -> Option<String> {
    binary_id(&under_cargo(package, dir, binary), file)
}

fn remove(dir: &Path) {
    std::fs::remove_dir_all(dir.join("../..")).unwrap();
}

#[test]
fn under_nextest_it_is_nextest_s_binary_id() {
    let seen = Seen {
        nextest: Some("bank::transfers".into()),
        package: Some("bank".into()),
        ..Seen::default()
    };
    assert_eq!(
        binary_id(&seen, "crates/bank/src/lib.rs").as_deref(),
        Some("bank::transfers")
    );
}

#[test]
fn without_a_package_there_is_none() {
    assert_eq!(binary_id(&Seen::default(), "src/lib.rs"), None);
}

#[test]
fn each_target_s_test_binary_names_it_as_nextest_does() {
    let dir = package(
        "targets",
        "bank",
        &[
            ("Cargo.toml", "[package]\nname = \"bank\"\n"),
            ("src/lib.rs", ""),
            ("tests/transfers.rs", ""),
            ("tests/ledger/main.rs", ""),
            ("tests/notes.txt", ""),
            ("examples/statement.rs", ""),
            ("examples/big/main.rs", ""),
            ("benches/interest.rs", ""),
            ("src/bin/teller.rs", ""),
            ("src/bin/night-audit/main.rs", ""),
        ],
    );
    for (binary, id) in [
        ("bank-0123456789abcdef", "bank"),
        ("transfers-0123456789abcdef", "bank::transfers"),
        ("ledger-0123456789abcdef", "bank::ledger"),
        ("statement-0123456789abcdef", "bank::example/statement"),
        ("big-0123456789abcdef", "bank::example/big"),
        ("interest-0123456789abcdef", "bank::bench/interest"),
        ("teller-0123456789abcdef", "bank::bin/teller"),
        ("night_audit-0123456789abcdef", "bank::bin/night-audit"),
    ] {
        let file = "crates/bank/src/account.rs";
        assert_eq!(
            id_in("bank", &dir, binary, file).as_deref(),
            Some(id),
            "{binary}"
        );
    }
    remove(&dir);
}

#[test]
fn a_test_at_a_path_of_its_own_is_named_by_its_table_wherever_the_property_is() {
    let dir = package(
        "own-path",
        "time",
        &[
            (
                "Cargo.toml",
                "[package]\nname = \"time\"\n\n[lib]\nbench = false\n\n[[test]] # the one binary\n\
                 name = \"tests\"\npath = \"tests/integration/main.rs\"\n\n[[test]]\n\
                 name = \"date-parsing\"\npath = \"checks/parsing.rs\"\n",
            ),
            ("src/lib.rs", ""),
            ("tests/integration/main.rs", "mod properties;\n"),
            ("tests/integration/properties.rs", ""),
            ("checks/parsing.rs", ""),
        ],
    );
    for file in [
        "crates/time/tests/integration/properties.rs",
        "crates/time/tests/integration/main.rs",
    ] {
        let id = id_in("time", &dir, "tests-0123456789abcdef", file);
        assert_eq!(id.as_deref(), Some("time::tests"), "{file}");
    }
    let dashed = id_in(
        "time",
        &dir,
        "date_parsing-0123456789abcdef",
        "checks/parsing.rs",
    );
    assert_eq!(dashed.as_deref(), Some("time::date-parsing"));
    let library = id_in(
        "time",
        &dir,
        "time-0123456789abcdef",
        "crates/time/src/lib.rs",
    );
    assert_eq!(library.as_deref(), Some("time"));
    remove(&dir);
}

#[test]
fn a_binary_named_as_its_library_owns_the_modules_its_root_declares() {
    let dir = package(
        "alike",
        "hexyl",
        &[
            ("Cargo.toml", "[package]\nname = \"hexyl\"\n"),
            ("src/lib.rs", "mod colors;\n"),
            ("src/colors.rs", ""),
            ("src/main.rs", "#[cfg(test)]\nmod tests;\nfn main() {}\n"),
            ("src/tests.rs", "mod properties;\n"),
            ("src/tests/properties.rs", ""),
        ],
    );
    let binary = "hexyl-0123456789abcdef";
    for (file, id) in [
        ("crates/hexyl/src/main.rs", "hexyl::bin/hexyl"),
        ("crates/hexyl/src/tests.rs", "hexyl::bin/hexyl"),
        ("crates/hexyl/src/tests/properties.rs", "hexyl::bin/hexyl"),
        ("crates/hexyl/src/lib.rs", "hexyl"),
        ("crates/hexyl/src/colors.rs", "hexyl"),
    ] {
        assert_eq!(
            id_in("hexyl", &dir, binary, file).as_deref(),
            Some(id),
            "{file}"
        );
    }
    let whole = dir.join("src/tests.rs").display().to_string();
    assert_eq!(
        id_in("hexyl", &dir, binary, &whole).as_deref(),
        Some("hexyl::bin/hexyl")
    );
    remove(&dir);
}

#[test]
fn a_file_no_binary_of_its_name_holds_is_the_library_s_whatever_their_order() {
    let dir = package(
        "tabled",
        "hexyl",
        &[
            (
                "Cargo.toml",
                "[package]\nname = \"hexyl\"\n[[bin]]\nname = \"hexyl\"\npath = \"src/main.rs\"\n",
            ),
            ("src/lib.rs", "mod colors;\n"),
            ("src/colors.rs", ""),
            ("src/notes.rs", ""),
            ("src/main.rs", "fn main() {}\n"),
        ],
    );
    let binary = "hexyl-0123456789abcdef";
    for (file, id) in [
        ("crates/hexyl/src/colors.rs", "hexyl"),
        ("crates/hexyl/src/notes.rs", "hexyl"),
        ("crates/hexyl/src/main.rs", "hexyl::bin/hexyl"),
    ] {
        assert_eq!(
            id_in("hexyl", &dir, binary, file).as_deref(),
            Some(id),
            "{file}"
        );
    }
    remove(&dir);
}

#[test]
fn a_package_s_own_binary_is_spelled_as_cargo_toml_spells_the_package() {
    let dir = package(
        "own",
        "night-bank",
        &[
            ("Cargo.toml", "[package]\nname = \"night-bank\"\n"),
            ("src/main.rs", "mod account;\n"),
            ("src/account.rs", ""),
        ],
    );
    let id = id_in(
        "night-bank",
        &dir,
        "night_bank-0123456789abcdef",
        "crates/night-bank/src/account.rs",
    );
    assert_eq!(id.as_deref(), Some("night-bank::bin/night-bank"));
    remove(&dir);
}

#[test]
fn a_binary_no_target_is_named_for_is_the_library_s() {
    let dir = package(
        "unnamed",
        "bank",
        &[
            ("Cargo.toml", "[package]\nname = \"bank\"\n"),
            ("src/lib.rs", ""),
        ],
    );
    let doctest = id_in("bank", &dir, "rust_out", "crates/bank/src/lib.rs");
    assert_eq!(doctest.as_deref(), Some("bank"));
    let unseen = Seen {
        binary: None,
        ..under_cargo("bank", &dir, "")
    };
    assert_eq!(binary_id(&unseen, "src/lib.rs").as_deref(), Some("bank"));
    let nowhere = Seen {
        manifest_dir: None,
        ..under_cargo("bank", &dir, "transfers-0123456789abcdef")
    };
    assert_eq!(
        binary_id(&nowhere, "tests/transfers.rs").as_deref(),
        Some("bank")
    );
    remove(&dir);
}

#[test]
fn a_file_s_path_is_read_within_its_package() {
    for (file, dir, within) in [
        (
            "crates/bank/src/tests.rs",
            "/ws/crates/bank",
            "src/tests.rs",
        ),
        (
            "/ws/crates/bank/src/tests.rs",
            "/ws/crates/bank",
            "src/tests.rs",
        ),
        ("src/tests.rs", "/ws", "src/tests.rs"),
        (
            "tests/fixtures/bank/src/tests.rs",
            "/ws/tests/fixtures/bank",
            "src/tests.rs",
        ),
        ("other/x.rs", "/ws/bank", "other/x.rs"),
    ] {
        assert_eq!(
            in_package(Path::new(file), Path::new(dir)),
            PathBuf::from(within),
            "{file}"
        );
    }
}

#[test]
fn a_package_s_targets_are_its_tables_then_its_layout_at_roots_no_table_has() {
    let dir = package(
        "tables",
        "vault",
        &[
            ("src/lib.rs", ""),
            ("src/main.rs", ""),
            ("src/bin/audit.rs", ""),
            ("src/bin/night/main.rs", ""),
            ("src/bin/empty/notes.md", ""),
            ("tests/flows.rs", ""),
        ],
    );
    let manifest = "[package]\nname = \"vault\"\n[lib]\nname = \"vault_core\"\n\
                    [[bin]]\nname = \"night\"\n[[bin]]\nname = \"vault\"\n[[bin]]\n\
                    name = \"gone\"\n[[bin]]\nname = \"tool\"\npath = \"tools/tool.rs\"\n\
                    path = \"tools/other.rs\"\n[[test]]\npath = \"tests/nameless.rs\"\n\
                    [dependencies]\nname = \"no\"\n";
    let targets: Vec<(Kind, String, PathBuf)> = targets::targets(&dir, "vault", manifest)
        .into_iter()
        .map(|t| (t.kind, t.name, t.root))
        .collect();
    let target = |kind, name: &str, root: &str| (kind, name.to_string(), PathBuf::from(root));
    assert_eq!(
        targets,
        [
            target(Kind::Lib, "vault_core", "src/lib.rs"),
            target(Kind::Bin, "night", "src/bin/night/main.rs"),
            target(Kind::Bin, "vault", "src/main.rs"),
            target(Kind::Bin, "gone", "src/bin/gone.rs"),
            target(Kind::Bin, "tool", "tools/tool.rs"),
            target(Kind::Bin, "audit", "src/bin/audit.rs"),
            target(Kind::Test, "flows", "tests/flows.rs"),
        ]
    );
    remove(&dir);
}

#[test]
fn each_kind_of_target_s_crate_name_and_binary_id() {
    let target = |kind, name: &str| Target {
        kind,
        name: name.into(),
        root: PathBuf::new(),
    };
    assert_eq!(target(Kind::Lib, "vault-core").crate_name(), "vault_core");
    assert_eq!(target(Kind::Lib, "vault_core").binary_id("vault"), "vault");
    assert_eq!(
        target(Kind::Bench, "speed").binary_id("vault"),
        "vault::bench/speed"
    );
}

#[test]
fn only_cargo_s_hash_is_taken_off_a_binary_s_name() {
    for (binary, name) in [
        ("teller-0123456789abcdef", Some("teller")),
        ("teller-0123456789ABCDEF.exe", Some("teller")),
        ("night-audit", Some("night-audit")),
        ("night-cafe", Some("night-cafe")),
        ("teller-0123456789abcdeg", Some("teller-0123456789abcdeg")),
        ("teller-0123456789abcde", Some("teller-0123456789abcde")),
        ("teller", Some("teller")),
        ("", None),
    ] {
        assert_eq!(unhashed(Path::new(binary)), name, "{binary}");
    }
}

#[test]
fn what_this_process_sees_is_what_cargo_set() {
    let seen = Seen::here();
    assert_eq!(seen.package.as_deref(), Some(env!("CARGO_PKG_NAME")));
    assert_eq!(
        seen.manifest_dir.as_deref(),
        Some(Path::new(env!("CARGO_MANIFEST_DIR")))
    );
    assert!(seen.binary.is_some());
}

#[test]
fn a_blank_variable_counts_as_not_set() {
    let blank = Seen::read(&|_| Some(String::new()), None);
    assert_eq!(
        (blank.nextest, blank.package, blank.manifest_dir),
        (None, None, None)
    );
    let set = Seen::read(&|name| Some(format!("{name}!")), None);
    assert_eq!(set.nextest.as_deref(), Some("NEXTEST_BINARY_ID!"));
    assert_eq!(set.package.as_deref(), Some("CARGO_PKG_NAME!"));
    assert_eq!(
        set.manifest_dir.as_deref(),
        Some(Path::new("CARGO_MANIFEST_DIR!"))
    );
}

#[test]
fn without_cargo_s_package_name_it_is_read_from_cargo_toml() {
    let dir = package("manifest", "bank", &[("src/lib.rs", "")]);
    std::fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"bank\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    let manifest_dir = dir.display().to_string();
    let seen = Seen::read(
        &|name| (name == "CARGO_MANIFEST_DIR").then(|| manifest_dir.clone()),
        None,
    );
    assert_eq!(seen.package.as_deref(), Some("bank"));
    let given = Seen::read(
        &|name| match name {
            "CARGO_MANIFEST_DIR" => Some(manifest_dir.clone()),
            "CARGO_PKG_NAME" => Some("vault".into()),
            _ => None,
        },
        None,
    );
    assert_eq!(given.package.as_deref(), Some("vault"));
    let missing = Seen::read(
        &|name| (name == "CARGO_MANIFEST_DIR").then(|| "/no/such/package".into()),
        None,
    );
    assert_eq!(missing.package, None);
    std::fs::remove_dir_all(dir.join("../..")).unwrap();
}

#[test]
fn a_package_s_name_is_the_one_in_its_package_table() {
    for (manifest, name) in [
        ("[package]\nname = \"bank\"", Some("bank")),
        (
            "[package]\n  name=\"night-bank\"  # the bank",
            Some("night-bank"),
        ),
        ("[package]\nname = 'bank'", Some("bank")),
        (
            "[workspace]\nname = \"no\"\n[package]\nversion = \"1\"\nname = \"bank\"",
            Some("bank"),
        ),
        ("[package]\nnames = 1\nname = \"bank\"", Some("bank")),
        ("[package]\n[lib]\nname = \"bank_lib\"", None),
        ("[package]\nname = bank", None),
        ("[package]\nname \"bank\"", None),
        ("name = \"bank\"", None),
        ("", None),
    ] {
        assert_eq!(package_name(manifest).as_deref(), name, "{manifest}");
    }
}

#[cfg(unix)]
#[test]
fn a_binary_s_name_that_isn_t_text_has_no_name() {
    use std::os::unix::ffi::OsStrExt;
    let binary = Path::new(std::ffi::OsStr::from_bytes(b"teller\xff-0123456789abcdef"));
    assert_eq!(unhashed(binary), None);
}
