//! The tests here that start a process or wait on the clock: the end-to-end tier, which the
//! unit tier skips (`cargo xtask tiers`).

use super::*;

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
