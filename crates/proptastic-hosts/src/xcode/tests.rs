use super::*;
use proptastic_files::manifest::{Profile, Seeded};

static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// A directory with `files`, each with its text; a name ending `/` is a directory.
fn tree(files: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "proptastic-xcode-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    for (file, text) in files {
        let path = dir.join(file);
        if file.ends_with('/') {
            std::fs::create_dir_all(path).unwrap();
        } else {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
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
        display_name: None,
    }
}

/// The project `Ledger.xcodeproj` in `/work/ledger`, its scheme `Ledger`, its files where `files`
/// says.
fn ledger(files: Option<&str>) -> Xcode {
    Xcode {
        root: PathBuf::from("/work/ledger"),
        files: files.map(str::to_string),
        container: Container::Project("Ledger.xcodeproj".into()),
        scheme: Some("Ledger".into()),
    }
}

fn words(text: &str) -> Vec<String> {
    text.split(' ').map(str::to_string).collect()
}

#[test]
fn a_test_is_named_by_its_module_then_its_suites_as_only_testing_takes_it() {
    assert_eq!(
        only_testing("LedgerTests.Balances/sharesAreFair()"),
        "LedgerTests/Balances/sharesAreFair()"
    );
    assert_eq!(
        only_testing("LedgerTests.Outer/Inner/labelled(amount:)"),
        "LedgerTests/Outer/Inner/labelled(amount:)"
    );
    assert_eq!(
        only_testing("LedgerTests.LedgerCase/testTotalOfOne"),
        "LedgerTests/LedgerCase/testTotalOfOne"
    );
    assert_eq!(only_testing("top()"), "top()");
}

#[test]
fn every_test_runs_on_this_mac_built_in_the_projects_own_folder() {
    let xcode = ledger(None);
    let run = xcode.everything(&[]);
    assert_eq!(
        run.program,
        [
            "env",
            "TEST_RUNNER_PROPTASTIC_DIR=/work/ledger/.build/proptastic",
            "xcodebuild"
        ]
    );
    assert_eq!(
        run.args,
        words(
            "test -project Ledger.xcodeproj -scheme Ledger -destination platform=macOS \
             -derivedDataPath .build/proptastic-xcode"
        )
    );
    assert_eq!(run.dir, PathBuf::from("/work/ledger"));
    assert_eq!(
        run.shown(Path::new("/work/ledger")),
        "env TEST_RUNNER_PROPTASTIC_DIR=/work/ledger/.build/proptastic xcodebuild test -project \
         Ledger.xcodeproj -scheme Ledger -destination platform=macOS -derivedDataPath \
         .build/proptastic-xcode"
    );
    assert_eq!(
        run.shown(Path::new("/work")),
        "cd ledger && env TEST_RUNNER_PROPTASTIC_DIR=/work/ledger/.build/proptastic xcodebuild \
         test -project Ledger.xcodeproj -scheme Ledger -destination platform=macOS \
         -derivedDataPath .build/proptastic-xcode"
    );
    let workspace = Xcode {
        container: Container::Workspace("Shop.xcworkspace".into()),
        ..ledger(None)
    };
    assert_eq!(
        workspace
            .everything(&words("-project Other.xcodeproj"))
            .args[..3],
        words("test -scheme Ledger")
    );
    assert_eq!(
        workspace.everything(&[]).args[..3],
        words("test -workspace Shop.xcworkspace")
    );
    let relative = ledger(Some("out/files")).everything(&[]);
    assert_eq!(
        relative.program[1],
        "TEST_RUNNER_PROPTASTIC_DIR=/work/ledger/out/files"
    );
    let whole = ledger(Some("/elsewhere")).everything(&[]);
    assert_eq!(whole.program[1], "TEST_RUNNER_PROPTASTIC_DIR=/elsewhere");
}

#[test]
fn the_builds_own_words_replace_what_they_name_and_come_last() {
    let xcode = ledger(None);
    let build = words(
        "-workspace Shop.xcworkspace -scheme=Shop -destination platform=iOS -derivedDataPath /d \
         -jobs 2",
    );
    let run = xcode.everything(&build);
    assert_eq!(run.args, [vec!["test".to_string()], build].concat());
    let package = Xcode {
        container: Container::Package,
        scheme: None,
        ..ledger(None)
    };
    assert_eq!(
        package.everything(&words("-scheme ledger")).args,
        words(
            "test -destination platform=macOS -derivedDataPath .build/proptastic-xcode -scheme ledger"
        )
    );
}

#[test]
fn a_later_run_names_each_property_once_or_runs_every_test_for_a_source_changed() {
    let xcode = ledger(None);
    let module = xcode.module();
    let (shares, total) = (
        property("LedgerTests.Balances/sharesAreFair()"),
        property("LedgerTests.LedgerCase/testTotalOfOne"),
    );
    let chosen = [(&module, &shares), (&module, &total), (&module, &shares)];
    let run = xcode.only(&chosen, &[], &words("-jobs 2"));
    assert_eq!(
        run.args[run.args.len() - 4..],
        words(
            "-only-testing:LedgerTests/Balances/sharesAreFair() \
             -only-testing:LedgerTests/LedgerCase/testTotalOfOne -jobs 2"
        )
    );
    assert_eq!(
        run.shown(Path::new("/work/ledger"))
            .rsplit_once(" -derivedDataPath ")
            .unwrap()
            .1,
        ".build/proptastic-xcode '-only-testing:LedgerTests/Balances/sharesAreFair()' \
         -only-testing:LedgerTests/LedgerCase/testTotalOfOne -jobs 2"
    );
    let whole = Whole {
        module: module.clone(),
        class: String::new(),
        task: None,
    };
    assert_eq!(xcode.only(&chosen, &[whole], &[]), xcode.everything(&[]));
    let compiled = xcode.compile(&chosen).unwrap();
    assert_eq!(compiled.args[0], "build-for-testing");
}

#[test]
fn the_workspace_is_built_before_the_project_and_the_project_before_the_package() {
    let all = tree(&[
        ("Shop.xcworkspace/", ""),
        ("Shop.xcodeproj/", ""),
        ("Package.swift", ""),
    ]);
    assert_eq!(
        container(&all),
        Ok(Container::Workspace("Shop.xcworkspace".into()))
    );
    let project = tree(&[("Shop.xcodeproj/", ""), ("Package.swift", "")]);
    assert_eq!(
        container(&project),
        Ok(Container::Project("Shop.xcodeproj".into()))
    );
    let package = tree(&[("Package.swift", "")]);
    assert_eq!(container(&package), Ok(Container::Package));
    let two = tree(&[("B.xcodeproj/", ""), ("A.xcodeproj/", "")]);
    assert_eq!(
        container(&two),
        Err(Unchosen::Containers(vec![
            "A.xcodeproj".into(),
            "B.xcodeproj".into()
        ]))
    );
    assert_eq!(container(&tree(&[])), Err(Unchosen::NoContainer));
    let bare = tree(&[(".xcodeproj/", ""), (".xcworkspace/", "")]);
    assert_eq!(container(&bare), Err(Unchosen::NoContainer));
    std::fs::remove_dir_all(bare).ok();
    for dir in [all, project, package, two] {
        std::fs::remove_dir_all(dir).ok();
    }
}

#[test]
fn the_scheme_is_the_only_one_or_the_one_named_as_what_is_built() {
    let project = Container::Project("Ledger.xcodeproj".into());
    let listed = r#"{"project":{"configurations":["Debug"],"name":"Ledger",
        "schemes":["Ledger","LedgerKit"],"targets":["LedgerTests"]}}"#;
    let schemes = schemes(listed);
    assert_eq!(schemes, ["Ledger", "LedgerKit"]);
    assert_eq!(chosen(&project, &schemes), Ok("Ledger".to_string()));
    let other = Container::Project("Shop.xcodeproj".into());
    assert_eq!(
        chosen(&other, &schemes),
        Err(Unchosen::Schemes(schemes.clone()))
    );
    assert_eq!(chosen(&other, &schemes[1..]), Ok("LedgerKit".to_string()));
    assert_eq!(chosen(&other, &[]), Err(Unchosen::NoSchemes));
    let workspace = Container::Workspace("LedgerKit.xcworkspace".into());
    assert_eq!(chosen(&workspace, &schemes), Ok("LedgerKit".to_string()));
    let package = r#"{"workspace":{"name":"ledger","schemes":["Ledger","ledger-Package"]}}"#;
    assert_eq!(
        chosen(&Container::Package, &super::schemes(package)),
        Ok("ledger-Package".to_string())
    );
    assert_eq!(super::schemes("xcodebuild: error"), Vec::<String>::new());
}

#[test]
fn an_option_is_given_spaced_or_after_an_equals() {
    let build = words("-jobs 2 -scheme Ledger -destination=id=AB");
    assert_eq!(given(&build, "-scheme").as_deref(), Some("Ledger"));
    assert_eq!(given(&build, "-destination").as_deref(), Some("id=AB"));
    assert_eq!(given(&build, "-project"), None);
    assert_eq!(given(&words("-scheme"), "-scheme"), None);
}

#[test]
fn a_scheme_given_is_kept_for_the_commands_that_take_no_build_words() {
    let root = tree(&[]);
    assert_eq!(kept(&root), None);
    keep(&root, "LedgerKit");
    assert_eq!(kept(&root).as_deref(), Some("LedgerKit"));
    std::fs::remove_dir_all(root).ok();
}

#[test]
fn each_proptastic_variable_reaches_the_test_as_xcodebuild_hands_it_on() {
    let set = |name: &str, value: &str| Variable::Set(name.into(), value.into());
    let variables = [
        set("PROPTASTIC_SEED", "0x5eed"),
        Variable::Removed("PROPTASTIC_EVENTS".into()),
        set("OTHER", "1"),
        Variable::Removed("HOME".into()),
    ];
    let inherited = [
        ("PROPTASTIC_TRIES".to_string(), "7".to_string()),
        ("PROPTASTIC_CORPUS".to_string(), "off".to_string()),
        (
            "TEST_RUNNER_PROPTASTIC_CORPUS".to_string(),
            "on".to_string(),
        ),
        ("HOME".to_string(), "/home".to_string()),
    ];
    assert_eq!(
        for_runner(&variables, &inherited),
        [
            set("TEST_RUNNER_PROPTASTIC_TRIES", "7"),
            set("PROPTASTIC_SEED", "0x5eed"),
            set("TEST_RUNNER_PROPTASTIC_SEED", "0x5eed"),
            Variable::Removed("PROPTASTIC_EVENTS".into()),
            Variable::Removed("TEST_RUNNER_PROPTASTIC_EVENTS".into()),
            set("OTHER", "1"),
            Variable::Removed("HOME".into()),
        ]
    );
}

#[test]
fn a_project_depends_on_the_library_by_its_package_or_product() {
    let pbxproj = "XCRemoteSwiftPackageReference \"proptastic-swift\" */ = {";
    assert!(depends(pbxproj));
    assert!(depends("\t\t\tproductName = Proptastic;\n"));
    assert!(!depends("\t\t\tproductName = ProptasticModels;\n"));
    let with = tree(&[("Ledger.xcodeproj/project.pbxproj", pbxproj)]);
    let without = tree(&[("Ledger.xcodeproj/project.pbxproj", "{}")]);
    let workspace = tree(&[("Shop.xcworkspace/", "")]);
    let manifest = ".product(name: \"Proptastic\", package: \"proptastic-swift\")";
    let package = tree(&[("Package.swift", manifest)]);
    let other = tree(&[("Package.swift", "let package = Package(name: \"tools\")")]);
    assert!(library(&with));
    assert!(!library(&without));
    assert!(library(&workspace));
    assert!(library(&package));
    assert!(!library(&other));
    assert!(!library(&tree(&[])));
    for dir in [with, without, workspace, package, other] {
        std::fs::remove_dir_all(dir).ok();
    }
}

#[test]
fn a_file_id_is_found_in_its_modules_folder_anywhere_in_the_project() {
    let root = tree(&[
        ("App/Balances.swift", ""),
        ("Tests/LedgerTests/Unit/Balances.swift", ""),
        (".build/LedgerTests/Balances.swift", ""),
        ("Ledger.xcodeproj/LedgerTests/Balances.swift", ""),
    ]);
    assert_eq!(
        source(&root, "LedgerTests/Balances.swift"),
        Some(root.join("Tests/LedgerTests/Unit/Balances.swift"))
    );
    assert_eq!(
        source(&root, "Other/Balances.swift"),
        Some(root.join("App/Balances.swift"))
    );
    assert_eq!(source(&root, "LedgerTests/Days.swift"), None);
    assert_eq!(source(&root, "Balances.swift"), None);
    std::fs::remove_dir_all(root).ok();
    let mut files = vec![
        ("AAA/Cases.swift", ""),
        ("App/LedgerTests/Cases.swift", ""),
        ("Tests/LedgerTests/Totals.swift", ""),
        ("AAA/LedgerTests/Totals.swift", ""),
    ];
    let named: Vec<String> = "zyxwvutsrqponmlkjihgfedcb"
        .chars()
        .map(|letter| format!("{letter}/Other/Mixed.swift"))
        .collect();
    files.extend(named.iter().map(|file| (file.as_str(), "")));
    let project = tree(&files);
    assert_eq!(
        source(&project, "LedgerTests/Cases.swift"),
        Some(project.join("App/LedgerTests/Cases.swift"))
    );
    assert_eq!(
        source(&project, "LedgerTests/Totals.swift"),
        Some(project.join("Tests/LedgerTests/Totals.swift")),
        "the package's own, as SwiftPM finds it, first"
    );
    assert_eq!(
        source(&project, "Other/Mixed.swift"),
        Some(project.join("b/Other/Mixed.swift"))
    );
    std::fs::remove_dir_all(project).ok();
}

#[test]
fn a_property_written_since_the_manifest_runs_every_test() {
    let root = tree(&[
        ("LedgerTests/Balances.swift", "forAll(integers())"),
        ("LedgerTests/Plain.swift", "#expect(true)"),
    ]);
    let xcode = Xcode {
        root: root.clone(),
        ..ledger(None)
    };
    let module = xcode.module();
    let before = std::time::SystemTime::UNIX_EPOCH;
    assert_eq!(xcode.added(&module, before).len(), 1);
    let after = std::time::SystemTime::now() + std::time::Duration::from_secs(60);
    assert!(xcode.added(&module, after).is_empty());
    let written = std::fs::metadata(root.join("LedgerTests/Balances.swift"))
        .and_then(|metadata| metadata.modified())
        .unwrap();
    assert!(
        !calls_since(&root, written),
        "not changed since it was written"
    );
    assert!(!calls_since(&root.join("missing"), before));
    std::fs::remove_dir_all(root).ok();
    let skipped = [
        ".build/LedgerTests/Balances.swift",
        "build/Balances.swift",
        "DerivedData/Balances.swift",
        "Ledger.xcodeproj/Balances.swift",
        "Shop.xcworkspace/Balances.swift",
        "LedgerTests/Balances.txt",
    ];
    let files: Vec<(&str, &str)> = skipped.iter().map(|file| (*file, "forAll(")).collect();
    let elsewhere = tree(&files);
    assert!(!calls_since(&elsewhere, before));
    let mut found = Vec::new();
    files_named(&elsewhere, "Balances.swift", &mut found);
    assert!(found.is_empty(), "{found:?}");
    std::fs::remove_dir_all(elsewhere).ok();
}

#[test]
fn the_project_is_registered_once_its_manifest_is_there_and_its_crashes_read() {
    let root = tree(&[]);
    let xcode = Xcode {
        root: root.clone(),
        ..ledger(None)
    };
    assert_eq!(xcode.name(), "Xcode");
    assert!(xcode.registered().is_empty());
    let running = "at=LedgerTests/Days.swift:11\ncrashed\n";
    let files = root.join(".build/proptastic");
    std::fs::create_dir_all(files.join("running")).unwrap();
    std::fs::write(files.join("properties.json"), "{}").unwrap();
    std::fs::write(files.join("running/1.txt"), running).unwrap();
    assert_eq!(xcode.registered(), [xcode.module()]);
    let before = std::time::SystemTime::UNIX_EPOCH;
    assert_eq!(xcode.crashed(before), ["LedgerTests/Days.swift:11"]);
    std::fs::remove_dir_all(root).ok();
}

/// The tests that start a process or wait on the clock: the end-to-end tier.
mod e2e;
