use super::*;
use proptastic_files::manifest::{Profile, Seeded};

static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// A directory with `files`, each with its text.
fn tree(files: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "proptastic-swiftpm-{}-{}",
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

/// A property of the manifest's, by its id.
fn property(id: &str) -> Property {
    Property {
        id: id.into(),
        class: id.rsplit_once('/').unwrap().0.into(),
        method: id.rsplit_once('/').unwrap().1.into(),
        signature: id.rsplit_once('/').unwrap().1.into(),
        key: id.into(),
        domains: String::new(),
        seed: "0x1".into(),
        seeded: Seeded::Random,
        tries: 100,
        budget: None,
        profile: Profile::Local,
        at: None,
        task: None,
    }
}

/// The package at `/work/ledger`, its files where `files` says.
fn ledger(files: Option<&str>) -> SwiftPM {
    SwiftPM {
        root: PathBuf::from("/work/ledger"),
        files: files.map(str::to_string),
    }
}

#[test]
fn a_filter_is_the_rerun_lines_anchored_at_the_names_bracket_or_end() {
    assert_eq!(
        filter("LedgerTests.Balances/sharesAreFair()"),
        r"LedgerTests.Balances/sharesAreFair\("
    );
    assert_eq!(
        filter("LedgerTests.Balances/labelled(amount:)"),
        r"LedgerTests.Balances/labelled\("
    );
    assert_eq!(
        filter("LedgerTests.LedgerCase/testTotalOfOne"),
        "LedgerTests.LedgerCase/testTotalOfOne$"
    );
    assert_eq!(
        filter("Ledger.Outer/Inner/odd$name()"),
        r"Ledger.Outer/Inner/odd\$name\("
    );
    assert_eq!(filter("own-id"), "own-id$");
    assert_eq!(filter("a+b[c]{d}|e?f*g^h"), r"a\+b\[c\]\{d\}\|e\?f\*g\^h$");
}

#[test]
fn a_package_depends_on_the_library_by_its_product_or_its_package() {
    assert!(depends(
        r#".product(name: "Proptastic", package: "proptastic")"#
    ));
    assert!(depends(
        r#".package(url: "https://github.com/proptastic/proptastic-swift.git", from: "1.2.0")"#
    ));
    assert!(!depends(""));
    assert!(!depends(
        r#".product(name: "ProptasticMacros", package: "x")"#
    ));
}

#[test]
fn every_test_runs_on_a_first_run_and_each_property_by_its_filter_after() {
    let swift = ledger(None);
    let everything = swift.everything(&["-c".into(), "release".into()]);
    assert_eq!(everything.program, ["swift"]);
    assert_eq!(everything.args, ["test", "-c", "release"]);
    assert_eq!(everything.dir, PathBuf::from("/work/ledger"));
    assert_eq!(everything.elsewhere, PACKAGE_PATH);
    let module = swift.module();
    let shares = property("LedgerTests.Balances/sharesAreFair()");
    let total = property("LedgerTests.LedgerCase/testTotalOfOne");
    let whole = Whole {
        module: module.clone(),
        class: "MoreTests".into(),
        task: None,
    };
    let only = swift.only(
        &[(&module, &shares), (&module, &total), (&module, &shares)],
        &[whole],
        &["--parallel".into()],
    );
    assert_eq!(
        only.args,
        [
            "test",
            "--filter",
            r"LedgerTests.Balances/sharesAreFair\(",
            "--filter",
            "LedgerTests.LedgerCase/testTotalOfOne$",
            "--filter",
            r"^MoreTests\.",
            "--parallel"
        ]
    );
    let compile = swift.compile(&[(&module, &shares)]).unwrap();
    assert_eq!(compile.args, ["build", "--build-tests"]);
    assert_eq!(
        only.shown(Path::new("/work")),
        r"swift test --package-path ledger --filter 'LedgerTests.Balances/sharesAreFair\(' \
         --filter 'LedgerTests.LedgerCase/testTotalOfOne$' --filter '^MoreTests\.' --parallel"
            .replace("\\\n         ", "")
    );
}

#[test]
fn the_files_are_the_packages_unless_proptastic_dir_says() {
    assert_eq!(
        ledger(None).files(),
        PathBuf::from("/work/ledger/.build/proptastic")
    );
    assert_eq!(
        ledger(Some("out/props")).files(),
        PathBuf::from("/work/ledger/out/props")
    );
    assert_eq!(ledger(Some("/tmp/p")).files(), PathBuf::from("/tmp/p"));
    assert_eq!(ledger(None).name(), "SwiftPM");
    assert!(
        ledger(None)
            .test_runtime(&ledger(None).module(), None, Path::new("/"))
            .is_err()
    );
}

#[test]
fn the_package_is_registered_once_its_manifest_is_written() {
    let dir = tree(&[("Package.swift", "")]);
    let swift = SwiftPM {
        root: dir.clone(),
        files: None,
    };
    assert!(swift.registered().is_empty());
    std::fs::create_dir_all(dir.join(FILES)).unwrap();
    std::fs::write(dir.join(FILES).join(manifest::FILE), "{}").unwrap();
    let registered = swift.registered();
    assert_eq!(registered.len(), 1);
    assert_eq!(registered[0].dir, dir);
    assert_eq!(registered[0].files, dir.join(FILES));
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn swift_is_found_on_the_path_or_theres_no_host() {
    let dir = tree(&[("bin/swift", "")]);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let executable = std::fs::Permissions::from_mode(0o755);
        std::fs::set_permissions(dir.join("bin/swift"), executable).unwrap();
    }
    let path = std::env::join_paths([dir.join("nowhere"), dir.join("bin")]).unwrap();
    let swift = SwiftPM::at(&dir, path.to_str(), Some("p")).unwrap();
    assert_eq!(swift.root, dir);
    assert_eq!(swift.files.as_deref(), Some("p"));
    assert_eq!(SwiftPM::at(&dir, Some(""), None), None);
    assert_eq!(SwiftPM::at(&dir, None, None), None);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_file_id_is_found_in_its_modules_tests_or_sources_or_below() {
    let dir = tree(&[
        ("Tests/LedgerTests/Balances.swift", ""),
        ("Tests/LedgerTests/b/Deep.swift", ""),
        ("Tests/LedgerTests/a/Deep.swift", ""),
        ("Sources/Ledger/Ledger.swift", ""),
    ]);
    let found = |at: &str| source(&dir, at);
    assert_eq!(
        found("LedgerTests/Balances.swift"),
        Some(dir.join("Tests/LedgerTests/Balances.swift"))
    );
    assert_eq!(
        found("LedgerTests/Deep.swift"),
        Some(dir.join("Tests/LedgerTests/a/Deep.swift"))
    );
    assert_eq!(
        found("Ledger/Ledger.swift"),
        Some(dir.join("Sources/Ledger/Ledger.swift"))
    );
    assert_eq!(found("LedgerTests/Gone.swift"), None);
    assert_eq!(found("Nowhere/Balances.swift"), None);
    assert_eq!(found("Balances.swift"), None);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_test_target_with_a_property_written_since_is_run_whole() {
    let dir = tree(&[
        (
            "Tests/LedgerTests/Balances.swift",
            "await forAll(integers())",
        ),
        ("Tests/LedgerTests/Plain.swift", "#expect(true)"),
        ("Tests/PlainTests/Plain.swift", "#expect(true)"),
        ("Tests/DeepTests/sub/Deep.swift", "await forAll(integers())"),
        ("Tests/NotSwiftTests/notes.txt", "forAll(integers())"),
        ("Tests/README.md", "forAll("),
    ]);
    let swift = SwiftPM {
        root: dir.clone(),
        files: None,
    };
    let since = std::time::SystemTime::UNIX_EPOCH;
    let added = swift.added(&swift.module(), since);
    assert_eq!(
        added,
        [
            ("DeepTests".to_string(), String::new()),
            ("LedgerTests".to_string(), String::new())
        ]
    );
    let later = std::time::SystemTime::now() + std::time::Duration::from_secs(3600);
    assert!(swift.added(&swift.module(), later).is_empty());
    let written = |file: &str| {
        let metadata = std::fs::metadata(dir.join(file)).unwrap();
        metadata.modified().unwrap()
    };
    let deep = written("Tests/DeepTests/sub/Deep.swift");
    let ledger = written("Tests/LedgerTests/Balances.swift");
    let at_last = swift.added(&swift.module(), deep.max(ledger));
    assert!(
        at_last.is_empty(),
        "a file written at `since` isn't since: {at_last:?}"
    );
    let empty = SwiftPM {
        root: dir.join("Tests/LedgerTests"),
        files: None,
    };
    assert!(empty.added(&empty.module(), since).is_empty());
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_try_that_trapped_since_is_found_by_its_running_files_mark() {
    let dir = tree(&[
        (
            "running/b.txt",
            "at=LedgerTests/Days.swift:11\nseed=0x1\ntry=0\ncrashed\n",
        ),
        (
            "running/a.txt",
            "at=LedgerTests/Balances.swift:7\nexample=1\ncrashed\n",
        ),
        (
            "running/c.txt",
            "at=LedgerTests/Balances.swift:12\nseed=0x1\ntry=3\n",
        ),
        ("running/d.txt", "seed=0x1\ntry=3\ncrashed\n"),
        (
            "running/e.child",
            "at=LedgerTests/Days.swift:11\nchoices=7/1000\ncrashed\n",
        ),
        ("running/f.txt", ""),
    ]);
    let since = std::time::SystemTime::UNIX_EPOCH;
    assert_eq!(
        crashed(&dir, since),
        ["LedgerTests/Balances.swift:7", "LedgerTests/Days.swift:11"]
    );
    let swift = SwiftPM {
        root: dir.clone(),
        files: Some(".".into()),
    };
    assert_eq!(swift.crashed(since).len(), 2);
    let later = std::time::SystemTime::now() + std::time::Duration::from_secs(3600);
    assert!(crashed(&dir, later).is_empty());
    let written = |file: &str| {
        let metadata = std::fs::metadata(dir.join("running").join(file)).unwrap();
        metadata.modified().unwrap()
    };
    let at_last = written("a.txt").max(written("b.txt"));
    let (first, last) = (written("a.txt"), written("b.txt"));
    let both = crashed(&dir, first.min(last));
    assert_eq!(both.len(), 2, "a file written at `since` is since");
    assert!(!crashed(&dir, at_last).is_empty());
    let tick = std::time::Duration::from_millis(4);
    assert_eq!(
        crashed(&dir, first.max(last) + tick).len(),
        2,
        "a file stamped a tick before `since` by a coarse clock is since"
    );
    assert!(
        !crashed(&dir, at_last + STAMPED_EARLY).is_empty(),
        "a file stamped the whole lag before `since` is since"
    );
    let past_lag = STAMPED_EARLY + std::time::Duration::from_millis(1);
    assert!(crashed(&dir, first.max(last) + past_lag).is_empty());
    assert!(crashed(&dir.join("nowhere"), since).is_empty());
    std::fs::remove_dir_all(dir).ok();
}

/// Swift Build, SwiftPM's build from Swift 6.4, makes a program for each test target on Linux,
/// `<Target>-test-runner`, beside the target's library, and no `….xctest`.
#[test]
fn fuzz_starts_the_test_runner_of_each_propertys_own_target() {
    let dir = tree(&[
        (
            ".build/proptastic-coverage/debug/LedgerTests-test-runner",
            "",
        ),
        (".build/proptastic-coverage/debug/LedgerTests.so", ""),
        (
            ".build/proptastic-coverage/debug/OtherTests-test-runner",
            "",
        ),
        (".build/proptastic-coverage/debug/OtherTests.so", ""),
        (
            ".build/proptastic-coverage/debug/LedgerTests_test_runner.swiftmodule/x",
            "",
        ),
        (".build/proptastic-coverage/release/Gone-test-runner", ""),
        (".build/proptastic-coverage/debug/Dir-test-runner/x", ""),
    ]);
    let swift = SwiftPM {
        root: dir.clone(),
        files: None,
    };
    let debug = dir.join(".build/proptastic-coverage/debug");
    assert_eq!(
        swift.covered_binary("LedgerTests"),
        Some(debug.join("LedgerTests-test-runner"))
    );
    assert_eq!(
        swift.covered_binary("OtherTests"),
        Some(debug.join("OtherTests-test-runner"))
    );
    assert_eq!(
        swift.covered_binary("Gone"),
        Some(dir.join(".build/proptastic-coverage/release/Gone-test-runner"))
    );
    assert_eq!(swift.covered_binary("Dir"), None, "a directory isn't one");
    assert_eq!(swift.covered_binary("Missing"), None);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn fuzz_builds_the_tests_with_counters_in_a_scratch_path_and_runs_each_alone() {
    let dir = tree(&[
        (
            ".build/proptastic-coverage/debug/ledgerPackageTests.xctest",
            "",
        ),
        (".build/proptastic-coverage/debug/Ledger.build/x.o", ""),
        (".build/proptastic-coverage/debug/description.json", ""),
        (".build/proptastic-coverage/release/other.xctest", ""),
        (
            ".build/proptastic-coverage/release/Bundle.xctest/Contents/MacOS/x",
            "",
        ),
    ]);
    let swift = SwiftPM {
        root: dir.clone(),
        files: None,
    };
    let scratch = dir.join(COVERAGE).display().to_string();
    let build = swift.covered_build(&["-j".into(), "2".into()]);
    assert_eq!(
        build.args[..4],
        ["build", "--build-tests", "--scratch-path", scratch.as_str()]
    );
    assert_eq!(build.args[4..12], *COVERAGE_FLAGS);
    assert_eq!(build.args[12..], ["-j", "2"]);
    assert_eq!(
        swift.covered_binary("LedgerTests"),
        Some(dir.join(".build/proptastic-coverage/debug/ledgerPackageTests.xctest"))
    );
    std::fs::remove_dir_all(dir.join(".build/proptastic-coverage/debug")).unwrap();
    assert_eq!(
        swift.covered_binary("LedgerTests"),
        Some(dir.join(".build/proptastic-coverage/release/other.xctest"))
    );
    std::fs::remove_dir_all(dir.join(".build")).unwrap();
    assert_eq!(swift.covered_binary("LedgerTests"), None);
    assert_eq!(
        alone("LedgerTests.Balances/sharesAreFair()"),
        [
            "--testing-library",
            "swift-testing",
            "--filter",
            r"LedgerTests.Balances/sharesAreFair\("
        ]
    );
    assert_eq!(
        alone("LedgerTests.LedgerCase/testTotalOfOne"),
        ["LedgerTests.LedgerCase/testTotalOfOne"]
    );
    std::fs::remove_dir_all(dir).ok();
}
