use regex::Regex;

use super::*;

/// A `java` of a test's own, a script that runs `body` with the arguments TLC is given, so a
/// test of what's done with TLC's answer needn't start a JVM.
#[cfg(unix)]
pub(crate) fn fake_java(body: &str) -> (Work, PathBuf) {
    fake_program("java", body)
}

/// A program of a test's own, `name` in a directory of its own, a script that runs `body`.
#[cfg(unix)]
pub(crate) fn fake_program(name: &str, body: &str) -> (Work, PathBuf) {
    use std::os::unix::fs::PermissionsExt;
    let bin = Work::new().unwrap();
    let java = bin.path.join(name);
    let script = format!("#!/bin/sh\n[ -n \"$PROPTASTIC_FAKE_PROBE\" ] && exit 0\n{body}\n");
    std::fs::write(&java, script).unwrap();
    std::fs::set_permissions(&java, std::fs::Permissions::from_mode(0o755)).unwrap();
    // A process another test's thread forked while the script was open for writing holds it
    // open until it execs, and Linux won't run a file open for writing: wait until it will.
    let probe = || {
        Command::new(&java)
            .env("PROPTASTIC_FAKE_PROBE", "1")
            .status()
    };
    while probe().is_err_and(|error| error.raw_os_error() == Some(26)) {
        std::thread::sleep(Duration::from_millis(5));
    }
    (bin, java)
}

#[test]
fn tlc_runs_on_java_home_s_java_else_the_path_s() {
    let home = java(Some("/opt/jdk"));
    assert_eq!(home, Path::new("/opt/jdk").join("bin").join("java"));
    assert_eq!(java(Some(" ")), PathBuf::from("java"));
    assert_eq!(java(None), PathBuf::from("java"));
}

#[cfg(unix)]
#[test]
fn its_directory_is_its_own_and_no_one_elses() {
    use std::os::unix::fs::PermissionsExt;
    let work = Work::new().unwrap();
    let mode = std::fs::metadata(&work.path).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o700);
    // One that's there already is never taken as its own.
    let nowhere = Work::under(&work.path.join("nowhere")).err().unwrap();
    assert!(nowhere.starts_with("couldn't make "), "{nowhere}");
    let taken = created(&work.path).unwrap_err();
    assert_eq!(taken.kind(), std::io::ErrorKind::AlreadyExists);
}

#[test]
fn tlc_s_first_word_on_what_went_wrong_is_said() {
    let parsed =
        "Parsing file X\n*** Errors: 1\n\n  line 3, col 1 of module X\n\nUnknown operator\nmore";
    assert_eq!(
        error(parsed, "nothing"),
        "line 3, col 1 of module X: Unknown operator"
    );
    let failed = "Starting\n  Error: the value is not a number\nError: later";
    assert_eq!(error(failed, "nothing"), "Error: the value is not a number");
    assert_eq!(error("Unknown module Y", "nothing"), "Unknown module Y");
    assert_eq!(
        error("Attempted to apply a function", "nothing"),
        "Attempted to apply a function"
    );
    assert_eq!(error("all fine\n", "nothing of them"), "nothing of them");
}

#[test]
fn a_work_directory_is_its_own_and_gone_once_dropped() {
    let one = Work::new().unwrap();
    let other = Work::new().unwrap();
    assert_ne!(one.path, other.path);
    one.write("A.tla", "text").unwrap();
    assert_eq!(
        std::fs::read_to_string(one.path.join("A.tla")).unwrap(),
        "text"
    );
    let refused = one.write("missing/A.tla", "text").unwrap_err();
    assert!(refused.starts_with("couldn't write "), "{refused}");
    let path = one.path.clone();
    drop(one);
    assert!(!path.exists());
    assert!(absolute(Path::new("a")).is_absolute());
}

/// Why `command` couldn't say.
fn printed_or(command: Command, out: &Path, limit: Duration) -> String {
    printed(command, out, limit).unwrap_err()
}

/// The tests that start a process or wait on the clock: the end-to-end tier.
mod e2e;
