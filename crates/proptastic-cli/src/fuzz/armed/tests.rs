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

/// The tests that start a process or wait on the clock: the end-to-end tier.
mod e2e;
