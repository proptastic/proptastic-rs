use super::*;

/// A package `bank` in a workspace at a fresh directory, with a library when `library` says.
fn package(name: &str, library: bool) -> PathBuf {
    let root =
        std::env::temp_dir().join(format!("proptastic-binary-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let dir = root.join("crates/bank");
    std::fs::create_dir_all(dir.join("src")).unwrap();
    if library {
        std::fs::write(dir.join("src/lib.rs"), "").unwrap();
    }
    dir
}

fn under_cargo(dir: &Path, binary: &str) -> Seen {
    Seen {
        nextest: None,
        package: Some("bank".into()),
        manifest_dir: Some(dir.to_path_buf()),
        binary: Some(dir.join("../../target/debug/deps").join(binary)),
    }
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
fn each_target_s_place_names_its_binary() {
    let dir = package("places", true);
    let seen = under_cargo(&dir, "bank-0123456789abcdef");
    for (file, id) in [
        ("crates/bank/tests/transfers.rs", "bank::transfers"),
        ("crates/bank/tests/ledger/checks.rs", "bank::ledger"),
        ("crates/bank/tests/ledger/deep/more.rs", "bank::ledger"),
        (
            "crates/bank/examples/statement.rs",
            "bank::example/statement",
        ),
        ("crates/bank/examples/big/main.rs", "bank::example/big"),
        ("crates/bank/benches/interest.rs", "bank::bench/interest"),
        ("crates/bank/src/bin/teller.rs", "bank::bin/teller"),
        (
            "crates/bank/src/bin/night-audit/main.rs",
            "bank::bin/night-audit",
        ),
        ("crates/bank/src/main.rs", "bank::bin/bank"),
        ("crates/bank/src/lib.rs", "bank"),
        ("crates/bank/src/tests/accounts.rs", "bank"),
        ("crates/bank/src/account.rs", "bank"),
    ] {
        assert_eq!(binary_id(&seen, file).as_deref(), Some(id), "{file}");
    }
    std::fs::remove_dir_all(dir.join("../..")).unwrap();
}

#[test]
fn a_whole_path_is_read_within_the_package() {
    let dir = package("whole", true);
    let seen = under_cargo(&dir, "bank-0123456789abcdef");
    let file = dir.join("tests/transfers.rs");
    assert_eq!(
        binary_id(&seen, file.to_str().unwrap()).as_deref(),
        Some("bank::transfers")
    );
    std::fs::remove_dir_all(dir.join("../..")).unwrap();
}

#[test]
fn a_package_alone_in_its_workspace_starts_the_path() {
    let dir = package("alone", true);
    let seen = under_cargo(&dir, "bank-0123456789abcdef");
    assert_eq!(
        binary_id(&seen, "tests/transfers.rs").as_deref(),
        Some("bank::transfers")
    );
    assert_eq!(binary_id(&seen, "src/tests/x.rs").as_deref(), Some("bank"));
    std::fs::remove_dir_all(dir.join("../..")).unwrap();
}

#[test]
fn a_package_inside_a_tests_directory_is_found_by_its_own_directory() {
    let seen = Seen {
        package: Some("bank".into()),
        manifest_dir: Some(PathBuf::from("/ws/tests/fixtures/bank")),
        ..Seen::default()
    };
    assert_eq!(
        binary_id(&seen, "tests/fixtures/bank/tests/transfers.rs").as_deref(),
        Some("bank::transfers")
    );
}

#[test]
fn without_the_package_s_directory_the_first_place_for_targets_starts_it() {
    let seen = Seen {
        package: Some("bank".into()),
        ..Seen::default()
    };
    assert_eq!(
        binary_id(&seen, "crates/bank/tests/src/x.rs").as_deref(),
        Some("bank::src")
    );
}

#[test]
fn without_a_library_a_module_is_the_test_binary_s() {
    let dir = package("binary", false);
    let own = under_cargo(&dir, "bank-0123456789abcdef");
    assert_eq!(
        binary_id(&own, "crates/bank/src/account.rs").as_deref(),
        Some("bank::bin/bank")
    );
    let other = under_cargo(&dir, "night_audit-0123456789abcdef");
    assert_eq!(
        binary_id(&other, "crates/bank/src/audit.rs").as_deref(),
        Some("bank::bin/night_audit")
    );
    let unknown = Seen {
        binary: None,
        ..under_cargo(&dir, "")
    };
    assert_eq!(
        binary_id(&unknown, "crates/bank/src/audit.rs").as_deref(),
        Some("bank")
    );
    std::fs::remove_dir_all(dir.join("../..")).unwrap();
}

#[test]
fn a_package_with_a_dash_names_its_own_binary_as_cargo_toml_spells_it() {
    let seen = Seen {
        package: Some("night-bank".into()),
        manifest_dir: None,
        binary: Some(PathBuf::from(
            "target/debug/deps/night_bank-0123456789abcdef",
        )),
        nextest: None,
    };
    assert_eq!(
        binary_id(&seen, "src/account.rs").as_deref(),
        Some("night-bank::bin/night-bank")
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
fn a_file_with_no_target_s_name_is_the_package_s() {
    let seen = Seen {
        package: Some("bank".into()),
        ..Seen::default()
    };
    assert_eq!(binary_id(&seen, "tests").as_deref(), Some("bank"));
    assert_eq!(target_named(&[]), None);
    assert_eq!(target_named(&["notes.txt"]), None);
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
    let dir = package("manifest", true);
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
