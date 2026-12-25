//! The tests here that start a process or wait on the clock: the end-to-end tier, which the
//! unit tier skips (`cargo xtask tiers`).

use super::*;

#[test]
fn a_search_ends_when_its_budget_is_spent_and_says_how_it_goes_each_second() {
    let dir = scratch();
    let settings = settings(&dir, &[("PROPTASTIC_BUDGET", "1500ms")]);
    fake::said();
    fake::stop(false);
    let armed = fake::armed("a search", 3, &settings, fake::COUNTERS, dir.join("fuzz"));
    assert_eq!(armed.most, None);
    let ended = searched(&armed, &[], |_| {
        fake::hit(0);
        std::thread::sleep(Duration::from_millis(5));
    });
    let said = fake::said();
    assert_eq!(said.len(), 1, "{said:?}");
    let counts: Vec<&str> = said[0].split('\t').collect();
    assert_eq!(counts[0], "PROGRESS");
    assert_eq!(counts[2], counts[1], "every try was valid");
    assert_eq!(counts[3..], ["1", "1", "1", "60"]);
    // A sleep runs long on some systems, so only that it ran on, not how far.
    assert!(ended.progress.tries > 10, "{:?}", ended.progress);
}

#[test]
fn stdio_stops_on_a_stop_line_its_thread_reads_and_starts_its_first_answer_on_a_line() {
    let stdio = armed::Stdio::listening_to(std::io::Cursor::new(b"STOP\n".to_vec()));
    let clock = std::time::Instant::now();
    while !stdio.stopping() && clock.elapsed() < Duration::from_secs(10) {
        std::thread::yield_now();
    }
    assert!(stdio.stopping());
    let unstopped = armed::Stdio::listening_to(std::io::Cursor::new(Vec::new()));
    std::thread::sleep(Duration::from_millis(20));
    assert!(!unstopped.stopping());
    assert_eq!(armed::answer(true, &["A", "b"]), "\nA\tb\n");
    assert_eq!(armed::answer(false, &["A", "b"]), "A\tb\n");
}

#[test]
fn the_search_taken_from_the_environment_is_for_its_property_once() {
    let dir = scratch();
    let identity = crate::identity::Identity::of(
        Some("tests::armed"),
        None,
        Some("bank"),
        std::panic::Location::caller(),
    )
    .unwrap();
    let elsewhere = settings(&dir, &[("PROPTASTIC_FUZZ", "bank other")]);
    assert!(Armed::taken(&elsewhere, &identity).is_none());
    assert!(Armed::taken(&settings(&dir, &[]), &identity).is_none());
    let here = settings(
        &dir,
        &[
            ("PROPTASTIC_FUZZ", &identity.id),
            ("PROPTASTIC_BUDGET", "2s"),
        ],
    );
    let armed = Armed::taken(&here, &identity).unwrap();
    assert_eq!(armed.property, identity.id);
    assert_eq!(armed.budget, Some(Duration::from_secs(2)));
    assert_eq!((armed.most, armed.keep), (None, 1_000));
    assert_eq!(armed.root, PathBuf::from(".proptastic/fuzz"));
    // This test binary has no counters, as no coverage wrapper built it.
    assert_eq!(armed.probes.counters(), 0);
    assert!(!armed.answers.stopping());
    assert!(Armed::taken(&here, &identity).is_none(), "taken twice");
}

/// Where the case below writes its hang.
const HANG_IN: &str = "PROPTASTIC_TEST_HANG_IN";

#[test]
#[ignore = "a hang, run by the test below in a child process"]
fn an_input_that_never_returns() {
    let dir = std::env::var_os(HANG_IN).unwrap();
    let watched = hang::watching(PathBuf::from(dir), Duration::from_millis(100));
    watched.starts(hang::Held::Choices(Choices::parse("7/9").unwrap()));
    // Longer than any look, so only the watchdog ends it with 3.
    std::thread::sleep(Duration::from_secs(20));
}

#[test]
fn a_late_input_is_written_and_ends_the_process_with_3() {
    let dir = scratch();
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["search::tests::e2e::an_input_that_never_returns", "--exact"])
        .args(["--ignored", "--nocapture"])
        .env(HANG_IN, &dir)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(3), "{output:?}");
    let written: Vec<PathBuf> = std::fs::read_dir(dir.join("fuzz"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    let [file] = &written[..] else {
        panic!("{written:?}")
    };
    assert_eq!(std::fs::read_to_string(file).unwrap(), "7/9\n");
}
