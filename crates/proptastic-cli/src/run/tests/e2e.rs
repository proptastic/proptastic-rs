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
