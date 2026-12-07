use std::ffi::OsString;

use std::path::Path;

use super::{FLAGS, instruments, is_proptastic, link_arg, rustc};

fn args(words: &str) -> Vec<OsString> {
    words.split_whitespace().map(OsString::from).collect()
}

#[test]
fn a_workspace_crate_is_instrumented_as_a_library_or_a_test() {
    assert!(instruments(&args(
        "--crate-name parser --edition=2024 src/lib.rs --crate-type lib"
    )));
    assert!(instruments(&args(
        "--crate-name coverage --edition=2024 tests/coverage.rs --test"
    )));
    assert!(instruments(&args(
        "--crate-name parser_cli --crate-type bin"
    )));
}

#[test]
fn the_probes_build_scripts_and_proc_macros_are_not() {
    assert!(!instruments(&args(
        "--crate-name proptastic_probes --crate-type lib"
    )));
    assert!(!instruments(&args(
        "--crate-name build_script_build build.rs --crate-type bin"
    )));
    assert!(!instruments(&args(
        "--crate-name derives --crate-type proc-macro"
    )));
}

#[test]
fn in_a_workspace_that_holds_proptastic_its_library_crates_are_not() {
    // As cargo builds them in proptastic's own workspace, where its docs' properties are searched:
    // the search runs inside them, so their branches would count as the code under test's.
    for name in [
        "proptastic",
        "proptastic_files",
        "proptastic_probes",
        "proptastic_macros",
    ] {
        let given = format!("--crate-name {name} --edition=2024 src/lib.rs --crate-type lib");
        assert!(!instruments(&args(&given)), "{name}");
    }
    // The workspace's other crates still are, the CLI's among them.
    assert!(instruments(&args("--crate-name docs --crate-type lib")));
    assert!(instruments(&args(
        "--crate-name proptastic_cli --crate-type lib"
    )));
}

#[test]
fn proptastics_crates_are_known_by_their_package_names_too() {
    assert!(is_proptastic("proptastic-probes"));
    assert!(is_proptastic("proptastic-files"));
    assert!(is_proptastic("proptastic"));
    assert!(!is_proptastic("proptastic-cli"));
    assert!(!is_proptastic("docs"));
}

#[test]
fn a_call_without_a_crate_of_the_users_is_not() {
    assert!(!instruments(&args("-vV")));
    assert!(!instruments(&args(
        "- --crate-name ___ --print=file-names --crate-type bin"
    )));
}

#[test]
fn only_the_names_themselves_are_left_out() {
    assert!(instruments(&args("--crate-name proptastic_probes_extra")));
    assert!(instruments(&args("--crate-name proptastic_extra")));
    assert!(instruments(&args("--crate-name my_build_script_build")));
    assert!(instruments(&args(
        "--crate-name proc-macro --crate-type lib"
    )));
}

#[test]
fn rustc_runs_with_the_flags_after_an_instrumented_crates_arguments() {
    let command = rustc(args("rustc --crate-name parser --crate-type lib")).unwrap();

    assert_eq!(command.get_program(), "rustc");
    let given: Vec<_> = command.get_args().collect();
    assert_eq!(
        given[..4],
        ["--crate-name", "parser", "--crate-type", "lib"]
    );
    assert_eq!(given[4..], FLAGS);
}

#[test]
fn rustc_runs_as_it_was_for_a_crate_left_out() {
    let command = rustc(args("rustc -vV")).unwrap();

    assert_eq!(command.get_args().collect::<Vec<_>>(), ["-vV"]);
}

#[test]
fn without_rustc_there_is_nothing_to_run() {
    assert!(rustc(args("")).is_none());
}

#[test]
fn an_instrumented_binary_is_handed_the_probes_rlib_to_link() {
    let rlib = Path::new("/t/debug/deps/libproptastic_probes-2.rlib");
    assert_eq!(
        link_arg(&args("--crate-name parser_cli --crate-type bin"), rlib),
        Some(OsString::from(
            "-Clink-arg=/t/debug/deps/libproptastic_probes-2.rlib"
        ))
    );
    for left in [
        "--crate-name parser --crate-type lib",
        "--crate-name coverage tests/coverage.rs --test",
        "--crate-name build_script_build build.rs --crate-type bin",
        "- --crate-name ___ --print=file-names --crate-type bin",
    ] {
        assert_eq!(link_arg(&args(left), rlib), None, "{left}");
    }
}
