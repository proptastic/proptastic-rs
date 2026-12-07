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

#[cfg(unix)]
#[test]
fn a_command_s_exit_and_what_it_printed_are_kept() {
    let work = Work::new().unwrap();
    let out = work.path.join("out");
    let mut said = Command::new("sh");
    said.args(["-c", "echo out; echo err >&2; exit 3"]);
    let (exit, printed) = printed(said, &out, Duration::from_secs(30)).unwrap();
    assert_eq!(exit, Some(3));
    assert!(
        printed.contains("out\n") && printed.contains("err\n"),
        "{printed}"
    );
    let mut slow = Command::new("sh");
    slow.args(["-c", "sleep 30"]);
    let late = printed_or(slow, &out, Duration::from_millis(100));
    assert_eq!(late, "nothing in 0s");
    let missing = Command::new("/nowhere/java");
    let refused = printed_or(missing, &out, Duration::from_secs(1));
    assert!(
        refused.starts_with("couldn't start /nowhere/java: "),
        "{refused}"
    );
    let nowhere = printed_or(
        Command::new("sh"),
        &work.path.join("none/out"),
        Duration::from_secs(1),
    );
    assert!(!nowhere.is_empty());
}

/// Why `command` couldn't say.
fn printed_or(command: Command, out: &Path, limit: Duration) -> String {
    printed(command, out, limit).unwrap_err()
}

#[cfg(unix)]
#[test]
fn a_job_runs_tlc_on_its_modules_in_a_directory_of_their_own() {
    // A `java` that says what it was given, and the config it found where it ran.
    let (_bin, java) = fake_java("echo \"$@\"; cat Said.cfg; ls");
    let job = Job {
        module: "Said".into(),
        modules: vec![("Said".into(), "---- MODULE Said ----".into())],
        config: "INIT Init\n".into(),
    };
    let printed = run(
        &java,
        Path::new("tla2tools.jar"),
        Path::new("specs"),
        &job,
        Duration::from_secs(30),
    )
    .unwrap();
    let library = format!("-DTLA-Library={}", absolute(Path::new("specs")).display());
    let temporary = Regex::new(&format!(
        "^-XX:\\+UseParallelGC -Djava\\.io\\.tmpdir=(?<work>\\S+) {} -cp tla2tools\\.jar tlc2\\.TLC \
         -deadlock -workers 1 -metadir (?<metadir>\\S+)/states ",
        regex::escape(&library)
    ))
    .unwrap();
    let given = temporary
        .captures(&printed)
        .unwrap_or_else(|| panic!("{printed}"));
    assert_eq!(given["work"], given["metadir"], "{printed}");
    assert!(
        printed.contains("/states -config Said.cfg Said\nINIT Init\n"),
        "{printed}"
    );
    assert!(printed.contains("Said.tla\n"), "{printed}");
}

#[test]
fn a_job_whose_modules_can_t_be_written_is_refused() {
    let job = Job {
        module: "Said".into(),
        modules: vec![("in/no/directory".into(), String::new())],
        config: String::new(),
    };
    let refused = run(
        Path::new("java"),
        Path::new("tlc.jar"),
        Path::new("."),
        &job,
        Duration::from_secs(1),
    )
    .unwrap_err();
    assert!(refused.starts_with("couldn't write "), "{refused}");
    let unconfigured = Job {
        module: "in/no/directory".into(),
        modules: Vec::new(),
        config: String::new(),
    };
    let refused = run(
        Path::new("java"),
        Path::new("tlc.jar"),
        Path::new("."),
        &unconfigured,
        Duration::from_secs(1),
    );
    assert!(refused.unwrap_err().starts_with("couldn't write "));
}
