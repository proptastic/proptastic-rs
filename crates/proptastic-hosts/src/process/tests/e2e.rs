//! The tests here that start a process or wait on the clock: the end-to-end tier, which the
//! unit tier skips (`cargo xtask tiers`).

use super::*;

#[test]
fn a_kept_output_holds_its_last_lines_from_both_streams() {
    let ran = run(
        // The streams are read at once, so the line on stderr comes after a pause, once
        // stdout's are read: the tail is in the order the lines were read.
        &sh(
            "i=0; while [ $i -lt 30 ]; do echo out $i; i=$((i+1)); done; sleep 1; \
                 echo err >&2; exit 3",
        ),
        &[],
        Output::Kept,
    )
    .unwrap();
    assert_eq!(ran.exit, Some(3));
    assert!(!ran.passed());
    assert_eq!(ran.tail.len(), TAIL);
    assert!(ran.tail.contains(&"err".to_string()));
    assert!(ran.tail.contains(&"out 29".to_string()));
    assert!(!ran.tail.contains(&"out 0".to_string()));
}

#[test]
fn the_tail_is_read_to_the_end_of_the_output() {
    // A process the build starts in the background can write after the build has exited:
    // the output ends when the last writer closes it, and the tail waits for that.
    let ran = run(&sh("(sleep 1; echo last) & exit 0"), &[], Output::Kept).unwrap();
    assert!(ran.passed());
    assert_eq!(ran.tail, vec!["last".to_string()]);
}

#[test]
fn the_variables_are_set_and_taken_away() {
    let variables = [
        Variable::Set("PROPTASTIC_COMMANDS".into(), "proptastic".into()),
        Variable::Removed("HOME".into()),
    ];
    let ran = run(
        &sh("echo \"$PROPTASTIC_COMMANDS:${HOME:-none}\""),
        &variables,
        Output::Kept,
    )
    .unwrap();
    assert!(ran.passed());
    assert_eq!(ran.tail, vec!["proptastic:none".to_string()]);
}

#[test]
fn a_shown_output_ends_with_the_exit_and_no_lines_held() {
    let ran = run(&sh("exit 0"), &[], Output::Shown).unwrap();
    assert_eq!(
        ran,
        Ran {
            exit: Some(0),
            tail: vec![]
        }
    );
}

#[test]
fn a_read_output_is_returned_whole_beside_its_errors_tail() {
    let (ran, said) = read(
        &sh("echo '{\"a\":1}'; echo compiling >&2; echo '{\"b\":2}'; exit 4"),
        &[Variable::Set("SAID".into(), "x".into())],
        Output::Kept,
    )
    .unwrap();
    assert_eq!(said, "{\"a\":1}\n{\"b\":2}\n");
    assert_eq!(ran.exit, Some(4));
    assert_eq!(ran.tail, vec!["compiling".to_string()]);
    let (ran, said) = read(&sh("echo \"$SAID\" >&2; echo out"), &[], Output::Shown).unwrap();
    assert_eq!(
        (ran.exit, ran.tail, said.as_str()),
        (Some(0), vec![], "out\n")
    );
    let none = Invocation {
        program: vec![],
        args: vec![],
        dir: PathBuf::from("."),
        elsewhere: "-p",
    };
    assert!(read(&none, &[], Output::Kept).is_err());
    let missing = Invocation {
        program: vec!["/no/such/cargo".into()],
        ..none
    };
    assert!(read(&missing, &[], Output::Kept).is_err());
}

#[test]
fn a_read_errors_tail_is_its_last_lines_once_the_last_writer_is_done() {
    // stdout closes at once, and the program exits, but a process it started writes to stderr
    // a second later: the tail waits for it, and holds the last lines.
    let (ran, said) = read(
        &sh(
            "exec 1>&-; (i=0; while [ $i -lt 25 ]; do echo e$i >&2; i=$((i+1)); done; \
                 sleep 1; echo late >&2) & exit 0",
        ),
        &[],
        Output::Kept,
    )
    .unwrap();
    let mut last: Vec<String> = (6..25).map(|i| format!("e{i}")).collect();
    last.push("late".to_string());
    assert_eq!((said.as_str(), ran.tail), ("", last));
}

#[test]
fn a_started_command_ends_as_it_exits_with_its_last_lines() {
    let mut running = start(&sh("echo said; exit 2"), &[]).unwrap();
    let began = std::time::Instant::now();
    while !running.ended() {
        assert!(began.elapsed().as_secs() < 30, "it never ended");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let ran = running.finish();
    assert_eq!((ran.exit, ran.tail), (Some(2), vec!["said".to_string()]));
    assert!(start(&sh(""), &[Variable::Removed("HOME".into())]).is_ok());
    let none = Invocation {
        program: vec![],
        ..sh("")
    };
    assert!(start(&none, &[]).is_err());
    let missing = Invocation {
        program: vec!["/no/such/cargo".into()],
        ..sh("")
    };
    assert!(start(&missing, &[]).is_err());
    assert!(run(&missing, &[], Output::Kept).is_err());
}

#[test]
fn a_started_command_stopped_ends_at_once_though_its_child_holds_its_output() {
    let began = std::time::Instant::now();
    let mut running = start(&sh("sleep 30 & echo waiting; wait"), &[]).unwrap();
    // Long enough for the shell to start `sleep`, which holds the output open.
    std::thread::sleep(std::time::Duration::from_millis(500));
    assert!(!running.ended());
    running.stop();
    let ran = running.finish();
    assert_eq!(ran.exit, None);
    assert!(began.elapsed().as_secs() < 20, "{:?}", began.elapsed());
}

#[test]
fn a_program_that_isnt_there_is_an_error() {
    let missing = Invocation {
        program: vec!["/no/such/gradlew".into()],
        args: vec![],
        dir: PathBuf::from("."),
        elsewhere: "-p",
    };
    assert!(run(&missing, &[], Output::Shown).is_err());
    let none = Invocation {
        program: vec![],
        args: vec![],
        dir: PathBuf::from("."),
        elsewhere: "-p",
    };
    assert!(run(&none, &[], Output::Kept).is_err());
}

#[test]
fn a_kept_output_keeps_a_compilers_errors_under_its_warnings() {
    let script = "echo 'A.cs(3,1): error CS0103: no Write'; i=0; while [ $i -lt 40 ]; do echo \"A.cs($i,1): warning CA1000: noise\"; i=$((i+1)); done";
    let ran = run(&sh(script), &[], Output::Kept).unwrap();
    assert_eq!(ran.tail.len(), TAIL);
    assert_eq!(ran.tail[0], "A.cs(3,1): error CS0103: no Write");
    assert_eq!(ran.tail[TAIL - 1], "A.cs(39,1): warning CA1000: noise");
}
