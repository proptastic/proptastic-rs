//! The tests here that start a process or wait on the clock: the end-to-end tier, which the
//! unit tier skips (`cargo xtask tiers`).

use super::*;

#[test]
fn a_rust_project_is_run_by_cargo_with_its_files_where_proptastic_dir_says() {
    let environment = Environment::with(&[("PROPTASTIC_DIR", "/files")]);
    let Ok(cargo) = host(&rust(false), &environment, true) else {
        panic!("no host for a Rust project");
    };
    assert_eq!(cargo.name(), "cargo");
    assert_eq!(cargo.files(), PathBuf::from("/files"));
}

#[test]
fn a_rust_project_is_run_by_nextest_where_the_project_says() {
    let environment = Environment::with(&[]);
    let named = |nextest| host(&rust(nextest), &environment, true).map(|host| host.name());
    assert_eq!(named(true).ok(), Some("nextest"));
    assert_eq!(named(false).ok(), Some("cargo"));
}

#[test]
fn a_swift_package_runs_on_the_swift_the_path_finds() {
    let dir = std::env::temp_dir().join(format!("proptastic-run-swift-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("bin")).unwrap();
    std::fs::write(dir.join("bin/swift"), "").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let executable = std::fs::Permissions::from_mode(0o755);
        std::fs::set_permissions(dir.join("bin/swift"), executable).unwrap();
    }
    let project = Project {
        dir: dir.clone(),
        host: project::Host::SwiftPM,
        nextest: false,
    };
    let path = dir.join("bin").display().to_string();
    let found = host(&project, &Environment::with(&[("PATH", &path)]), false).unwrap();
    assert_eq!(found.name(), "SwiftPM");
    assert_eq!(found.files(), dir.join(".build/proptastic"));
    let none = host(&project, &Environment::with(&[("PATH", "")]), false);
    assert!(none.is_err());
    std::fs::remove_dir_all(dir).ok();
}

#[test]
#[cfg(unix)]
fn an_xcode_project_runs_on_the_xcodebuild_the_path_finds() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("proptastic-run-xcode-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("bin")).unwrap();
    std::fs::create_dir_all(dir.join("Ledger.xcodeproj")).unwrap();
    std::fs::create_dir_all(dir.join(".build/proptastic-xcode")).unwrap();
    std::fs::write(dir.join(".build/proptastic-xcode/scheme"), "Ledger\n").unwrap();
    std::fs::write(dir.join("bin/xcodebuild"), "").unwrap();
    let executable = std::fs::Permissions::from_mode(0o755);
    std::fs::set_permissions(dir.join("bin/xcodebuild"), executable).unwrap();
    let project = Project {
        dir: dir.clone(),
        host: project::Host::Xcode,
        nextest: false,
    };
    let path = dir.join("bin").display().to_string();
    let found = host(&project, &Environment::with(&[("PATH", &path)]), false).unwrap();
    assert_eq!(found.name(), "Xcode");
    assert_eq!(found.files(), dir.join(".build/proptastic"));
    let none = host(&project, &Environment::with(&[("PATH", "")]), false);
    assert!(none.is_err());
    std::fs::remove_dir_all(dir).ok();
}
