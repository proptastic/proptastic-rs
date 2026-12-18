//! The tests here that start a process or wait on the clock: the end-to-end tier, which the
//! unit tier skips (`cargo xtask tiers`).

use super::*;

#[test]
#[cfg(unix)]
fn a_scheme_given_is_kept_and_the_next_without_one_takes_it_unlisted() {
    let root = tree(&[("Ledger.xcodeproj/", ""), ("bin/xcodebuild", "")]);
    let program = root.join("bin/xcodebuild");
    let mut mode = std::fs::metadata(&program).unwrap().permissions();
    std::os::unix::fs::PermissionsExt::set_mode(&mut mode, 0o755);
    std::fs::set_permissions(&program, mode).unwrap();
    let path = root.join("bin").display().to_string();
    let given = Xcode::at(&root, Some(&path), None, &words("-scheme LedgerKit")).unwrap();
    assert_eq!(given.scheme, None);
    assert_eq!(
        given.container,
        Container::Project("Ledger.xcodeproj".into())
    );
    let later = Xcode::at(&root, Some(&path), Some("out"), &[]).unwrap();
    assert_eq!(later.scheme.as_deref(), Some("LedgerKit"));
    assert_eq!(later.files(), root.join("out"));
    assert_eq!(
        Xcode::at(&root, None, None, &[]),
        Err(Unchosen::NoXcodebuild)
    );
    let empty = tree(&[]);
    assert_eq!(
        Xcode::at(&empty, Some(&path), None, &[]),
        Err(Unchosen::NoContainer)
    );
    std::fs::remove_dir_all(root).ok();
    std::fs::remove_dir_all(empty).ok();
}

/// A project in a directory of its own, `Ledger.xcodeproj`, with a stand-in `xcodebuild` in its
/// `bin` that says `listing` on stdout and exits with `exit`: the directory and the `bin`.
fn listing(listing: &str, exit: u8) -> (PathBuf, String) {
    let root = tree(&[("Ledger.xcodeproj/", "")]);
    std::fs::create_dir_all(root.join("bin")).unwrap();
    let said = format!(
        "#!/bin/sh\necho \"$*\" > called.txt\necho 'xcodebuild: a note' >&2\necho '{listing}'\nexit {exit}\n"
    );
    crate::script::script(&root.join("bin/xcodebuild"), &said);
    let bin = root.join("bin").display().to_string();
    (root, bin)
}

#[test]
fn the_scheme_is_chosen_from_what_xcodebuild_lists() {
    let schemes = r#"{"project":{"name":"Ledger","schemes":["LedgerKit","Ledger"]}}"#;
    let (root, bin) = listing(schemes, 0);
    let xcode = Xcode::at(&root, Some(&bin), None, &[]).unwrap();
    assert_eq!(xcode.scheme.as_deref(), Some("Ledger"));
    assert_eq!(
        std::fs::read_to_string(root.join("called.txt")).unwrap(),
        "-list -json -project Ledger.xcodeproj\n"
    );
    std::fs::remove_dir_all(root).ok();
    let unnamed = r#"{"project":{"name":"Ledger","schemes":["LedgerKit","LedgerApp"]}}"#;
    let (root, bin) = listing(unnamed, 0);
    let names = vec!["LedgerKit".to_string(), "LedgerApp".to_string()];
    assert_eq!(
        Xcode::at(&root, Some(&bin), None, &[]),
        Err(Unchosen::Schemes(names))
    );
    std::fs::remove_dir_all(root).ok();
    let (root, bin) = listing("", 0);
    crate::script::script(&root.join("bin/xcodebuild"), "#!/nonexistent/sh\n");
    let unstarted = Xcode::at(&root, Some(&bin), None, &[]);
    assert!(
        matches!(&unstarted, Err(Unchosen::Unlisted(said)) if said.len() == 1),
        "{unstarted:?}"
    );
    std::fs::remove_dir_all(root).ok();
    let (root, bin) = listing("xcodebuild: error: no project", 66);
    assert_eq!(
        Xcode::at(&root, Some(&bin), None, &[]),
        Err(Unchosen::Unlisted(vec!["xcodebuild: a note".to_string()]))
    );
    std::fs::remove_dir_all(root).ok();
}

#[test]
fn a_run_under_xcode_hands_each_setting_to_the_test_runner() {
    let ran = |elsewhere: &'static str| {
        let echo = Invocation {
            program: vec!["sh".into(), "-c".into()],
            args: vec!["echo \"${TEST_RUNNER_PROPTASTIC_SEED:-none}\"".into()],
            dir: PathBuf::from("."),
            elsewhere,
        };
        let seed = [Variable::Set("PROPTASTIC_SEED".into(), "0x5eed".into())];
        process::run(&echo, &seed, Output::Kept).unwrap().tail
    };
    assert_eq!(ran(IN), ["0x5eed"]);
    assert_eq!(ran("-p"), ["none"]);
}
