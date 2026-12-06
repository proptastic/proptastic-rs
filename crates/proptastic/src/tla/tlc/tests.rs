use super::*;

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

#[test]
fn tlc_runs_a_job_on_its_modules() {
    let Some(tlc) = for_tests() else {
        return;
    };
    let module = "---- MODULE Said ----\nEXTENDS TLC\nVARIABLE x\nInit == x = 1 /\\ PrintT(<<\"x\", x>>)\nNext == UNCHANGED x\n====\n";
    let job = Job {
        module: "Said".into(),
        modules: vec![("Said".into(), module.into())],
        config: "INIT Init\nNEXT Next\n".into(),
    };
    let library = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/models/tla");
    let printed = run(&tlc, &library, &job, Duration::from_secs(120)).unwrap();
    assert!(printed.contains("<<\"x\", 1>>"), "{printed}");
}

#[test]
fn a_job_whose_modules_can_t_be_written_is_refused() {
    let job = Job {
        module: "Said".into(),
        modules: vec![("in/no/directory".into(), String::new())],
        config: String::new(),
    };
    let refused = run(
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
        Path::new("tlc.jar"),
        Path::new("."),
        &unconfigured,
        Duration::from_secs(1),
    );
    assert!(refused.unwrap_err().starts_with("couldn't write "));
}
