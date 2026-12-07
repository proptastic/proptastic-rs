use super::*;

fn lines(lines: &[&str]) -> Vec<String> {
    lines.iter().map(|line| (*line).to_string()).collect()
}

#[test]
fn a_failed_build_is_said_by_its_last_error_else_its_last_line() {
    let tail = lines(&[
        "error: linking with `cc` failed: exit status: 1",
        "  = note: undefined reference",
        "error: could not compile `magic` (bin \"magic\") due to 1 previous error  ",
        "warning: build failed, waiting for other jobs to finish...",
    ]);
    assert_eq!(
        last_error(&tail),
        "error: could not compile `magic` (bin \"magic\") due to 1 previous error"
    );
    assert_eq!(last_error(&lines(&["Compiling", " killed "])), "killed");
    assert_eq!(last_error(&[]), "it said nothing");
    let indented = lines(&["   error: indented", "warning: after"]);
    assert_eq!(last_error(&indented), "error: indented");
}

#[cfg(unix)]
#[test]
fn as_the_wrapper_it_runs_rustc_with_the_flags_and_rustcs_exit() {
    // `sh -c` stands in for rustc: it exits as its script says, whatever words follow.
    let rustc = |script: &str, words: &str| -> Vec<OsString> {
        ["sh", "-c", script]
            .into_iter()
            .chain(words.split_whitespace())
            .map(OsString::from)
            .collect()
    };
    let binary = "--crate-name magic --crate-type bin";
    assert_eq!(wrap(&rustc("exit 0", binary), OsStr::new("")), 0);
    // The flags and the probes' rlib come after the crate's own words: the script sees them.
    let linked = r#"case "$*" in *sancov-module*-Clink-arg=/p.rlib*) exit 3 ;; esac; exit 9"#;
    assert_eq!(wrap(&rustc(linked, binary), OsStr::new("/p.rlib")), 3);
    assert_eq!(wrap(&rustc("kill -9 $$", binary), OsStr::new("")), 1);
    assert_eq!(wrap(&[], OsStr::new("")), 2);
    assert_eq!(wrap(&[OsString::from("/no/such/rustc")], OsStr::new("")), 2);
}

#[test]
fn proptastic_wraps_rustc_only_when_fuzz_says() {
    let rustc: Vec<OsString> = ["sh", "-c", "exit 5"].map(OsString::from).to_vec();
    assert_eq!(wrapping(Some(OsString::new()), &rustc), Some(5));
    assert_eq!(wrapping(None, &rustc), None);
}

#[test]
fn the_branches_are_the_whole_binaries_when_any_cant_tell_proptastics_apart() {
    // This test binary links no coverage callbacks to place it by, and the manifest is no binary.
    let this = std::env::current_exe().unwrap();
    let not_a_binary = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");

    assert!(whole_binaries([this.as_path()].into_iter()));
    assert!(whole_binaries(
        [not_a_binary.as_path(), not_a_binary.as_path()].into_iter()
    ));
    assert!(!whole_binaries(std::iter::empty()));
}
