//! The search over fake test binaries: `sh -c` scripts that answer as a binary would, or don't,
//! so each way a search ends is tried in milliseconds, with no build.

use std::path::{Path, PathBuf};

use super::*;

/// A target whose binary is `script`, run by `sh` in this directory.
fn scripted<'a>(module: &'a Module, property: &'a Property, script: &str) -> Target<'a> {
    Target {
        module,
        property,
        invocation: Invocation {
            program: vec!["sh".into(), "-c".into(), script.into()],
            args: vec!["keeps".into(), "--exact".into()],
            dir: PathBuf::from("."),
            elsewhere: "",
        },
        binary: "bank::transfers".into(),
    }
}

fn slot(share: Option<Duration>, timing: Timing) -> Slot<'static> {
    Slot {
        index: 0,
        jobs: Vec::new(),
        share,
        tries: None,
        timing,
    }
}

fn talk() -> Talk {
    Talk {
        streams: true,
        cwd: PathBuf::from("."),
        dir: String::new(),
    }
}

/// `script` run as `property`'s binary, searched once with `share` and `timing`: whether it's to
/// be searched again, what the search came to, and how long it took.
fn searched_once(
    script: &str,
    covered: &Covered,
    share: Duration,
    timing: Timing,
) -> (bool, Duration) {
    let (module, property) = (module(), property("bank::transfers keeps"));
    let target = scripted(&module, &property, script);
    let job = job(&target, 0);
    let began = Instant::now();
    let again = searched_one(&job, &target, &slot(Some(share), timing), covered, &talk());
    (again, began.elapsed())
}

/// `script` started as an armed binary.
fn started(script: &str) -> Running {
    let (module, property) = (module(), property("bank::transfers keeps"));
    let target = scripted(&module, &property, script);
    Running::start(
        &armed(&target),
        &variables(&target, Duration::from_secs(2), None),
    )
    .unwrap()
}

/// `running` heard to its end with `share`, and its `Ran` once it's finished.
fn heard_out(running: &mut Running, covered: &Covered, share: Duration) -> Heard {
    let (module, property) = (module(), property("bank::transfers keeps"));
    let target = scripted(&module, &property, "");
    heard(
        running,
        &job(&target, 0),
        &slot(Some(share), QUICK),
        covered,
        share,
    )
}

const SEARCHED: &str = "printf 'running 1 test\\nSTARTED\\tx\\t40\\nPROGRESS\\t5\\t4\\t1\\t3\\t2\\t40\\n\
                        SEARCHED\\t9\\t8\\t2\\t3\\t40\\n'";

#[test]
fn a_binary_that_searches_is_searched_again_and_its_counts_kept() {
    let covered = covered(1);
    let (again, took) = searched_once(SEARCHED, &covered, Duration::from_secs(2), QUICK);
    assert!(again);
    assert!(took < Duration::from_secs(1), "{took:?}");
    assert!(covered.started.load(Ordering::Relaxed));
    let searched = take(&covered.shared.searched);
    assert_eq!(
        (searched.tries, searched.valid, searched.kept),
        (9, Some(8), 2)
    );
    assert_eq!((searched.reached, searched.loaded), (Some(3), Some(40)));
    assert!(searched.notes.is_empty() && searched.host_failed.is_none());
    assert_eq!(take(&covered.shared.now)[0].searching, "");
}

#[test]
fn what_a_binary_says_after_its_answer_is_read_to_its_end() {
    let covered = covered(1);
    let mut running = started(&format!("{SEARCHED}; sleep 0.2; echo late >&2"));
    assert_eq!(
        heard_out(&mut running, &covered, Duration::from_secs(2)),
        Heard::Answered
    );
    assert_eq!(
        running.finish(QUICK.ending).tail,
        ["running 1 test", "late"]
    );
}

#[test]
fn a_binary_armed_runs_its_property_with_its_variables_and_a_failure_ends_the_search() {
    let covered = covered(1);
    let script =
        "echo \"$PROPTASTIC_FUZZ|$0 $1 $2|$PROPTASTIC_BUDGET|$PROPTASTIC_DIR\" >&2; exit 3";
    let (again, _) = searched_once(script, &covered, Duration::from_secs(2), QUICK);
    assert!(!again);
    let searched = take(&covered.shared.searched);
    let said = "bank::transfers keeps|keeps --exact --nocapture|2000ms|/w/target/proptastic";
    let failed = (
        "the test binary of keeps failed".to_string(),
        vec![said.to_string()],
    );
    assert_eq!(searched.host_failed, Some(failed));
    let ran = "'sh -c echo \"$PROPTASTIC_FUZZ|$0 $1 $2|$PROPTASTIC_BUDGET|$PROPTASTIC_DIR\" >&2; \
               exit 3' keeps --exact --nocapture";
    assert_eq!(searched.ran, ran);
    assert!(covered.shared.stop.load(Ordering::Relaxed));
}

#[test]
fn a_failed_binary_keeps_its_last_lines() {
    let covered = covered(1);
    let script = "i=0; while [ $i -lt 25 ]; do echo out $i; i=$((i+1)); done; exit 1";
    searched_once(script, &covered, Duration::from_secs(2), QUICK);
    let (_, tail) = take(&covered.shared.searched).host_failed.unwrap();
    let last: Vec<String> = (5..25).map(|i| format!("out {i}")).collect();
    assert_eq!(tail, last);
}

#[test]
fn a_binary_that_passes_saying_nothing_is_said_and_searched_no_more() {
    let covered = covered(1);
    let (again, _) = searched_once("exit 0", &covered, Duration::from_secs(2), QUICK);
    assert!(!again);
    let searched = take(&covered.shared.searched);
    assert_eq!(searched.notes.len(), 1, "{:?}", searched.notes);
    assert!(searched.notes[0].starts_with("keeps didn't run when its test binary ran"));
    assert!(searched.host_failed.is_none());
    assert!(!covered.shared.stop.load(Ordering::Relaxed));
}

#[test]
fn a_binary_that_cant_search_is_stopped_at_once() {
    let covered = covered(1);
    let script = "printf 'NOT-READY\\tno counters\\n'; exec sleep 30";
    let (again, took) = searched_once(script, &covered, Duration::from_secs(5), QUICK);
    assert!(!again);
    assert!(took < Duration::from_millis(1500), "{took:?}");
    assert_eq!(take(&covered.not_ready).as_deref(), Some("no counters"));
}

#[test]
fn a_binary_that_cant_start_is_said() {
    let covered = covered(1);
    let (module, property) = (module(), property("bank::transfers keeps"));
    let mut target = scripted(&module, &property, "");
    target.invocation.program = vec!["/no/such/binary".into()];
    let job = job(&target, 0);
    let slot = slot(Some(Duration::from_secs(1)), QUICK);
    assert!(!searched_one(&job, &target, &slot, &covered, &talk()));
    let notes = take(&covered.shared.searched).notes;
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(
        notes[0].starts_with("keeps wasn't searched: couldn't run /no/such/binary keeps --exact"),
        "{notes:?}"
    );
    target.invocation.program = Vec::new();
    assert!(Running::start(&target.invocation, &[]).is_err());
}

#[test]
fn a_search_that_should_stop_is_told_once_and_given_time_to_end() {
    let covered = covered(1);
    covered.shared.stop.store(true, Ordering::Relaxed);
    // It takes a moment to end once told, and then echoes whatever else it was sent.
    let script = "printf 'STARTED\\tx\\t40\\n'; read stop; sleep 0.3; \
                  [ \"$stop\" = STOP ] && printf 'SEARCHED\\t3\\t3\\t0\\t1\\t40\\n'; cat >&2; \
                  echo done >&2";
    let mut running = started(script);
    assert_eq!(
        heard_out(&mut running, &covered, Duration::from_secs(5)),
        Heard::Answered
    );
    // Only the one STOP was sent, and its stdin closed once it answered.
    assert_eq!(running.finish(QUICK.ending).tail, ["done"]);
    assert_eq!(take(&covered.shared.searched).tries, 3);
}

#[test]
fn a_binary_that_doesnt_end_once_told_is_given_up_on() {
    let covered = covered(1);
    covered.shared.stop.store(true, Ordering::Relaxed);
    let timing = Timing {
        ending: Duration::from_millis(300),
        ..QUICK
    };
    let script = "printf 'STARTED\\tx\\t40\\n'; exec sleep 30";
    let (again, took) = searched_once(script, &covered, Duration::from_secs(5), timing);
    assert!(!again);
    assert!(took < Duration::from_secs(2), "{took:?}");
    let notes = take(&covered.shared.searched).notes;
    assert!(
        notes[0].starts_with("keeps ran 10s past its share of a round, 5.0s"),
        "{notes:?}"
    );
}

#[test]
fn a_binary_past_its_share_and_more_is_given_up_on() {
    let covered = covered(1);
    let mut running = started("exec sleep 30");
    let began = Instant::now();
    // A share of 100ms, and as long again past it, as that's more than the 50ms overrun.
    let heard = heard_out(&mut running, &covered, Duration::from_millis(100));
    let took = began.elapsed();
    assert_eq!(heard, Heard::Overran);
    assert!((180..1_500).contains(&took.as_millis()), "{took:?}");
    running.kill();
    assert_eq!(running.finish(QUICK.ending).exit, None);
}

#[test]
fn a_binary_that_holds_on_past_its_output_is_stopped() {
    let running = started("exec >&-; exec sleep 30");
    let began = Instant::now();
    let ran = running.finish(Duration::from_millis(200));
    assert!(
        began.elapsed() < Duration::from_secs(2),
        "{:?}",
        began.elapsed()
    );
    assert_eq!(ran.exit, None);
}

/// A script that searches the first time it's run, and finds the second, counting its runs in
/// `count`.
fn second_finds(count: &Path) -> String {
    format!(
        "echo run >> '{0}'; if [ $(wc -l < '{0}') -ge 2 ]; then printf 'FOUND\\tc0123abcd\\t7\\n'; \
         exit 101; fi; {SEARCHED}",
        count.display()
    )
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "proptastic-processes-{}-{name}",
        std::process::id()
    ));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn until_stopped_each_target_is_searched_round_and_round() {
    let dir = scratch("rounds");
    let module = module();
    let (found, silent) = (
        property("bank::transfers keeps"),
        property("bank::transfers adds"),
    );
    let finding = scripted(&module, &found, &second_finds(&dir.join("count")));
    let quiet = scripted(&module, &silent, "exit 0");
    let mut slot = slot(None, QUICK);
    slot.jobs = vec![(job(&quiet, 0), &quiet), (job(&finding, 1), &finding)];
    let covered = covered(1);
    run_slot(&slot, &covered, &talk());
    let searched = take(&covered.shared.searched);
    assert_eq!(
        searched.found,
        Some(("bank::transfers keeps".into(), Some("c0123abcd".into())))
    );
    assert_eq!(searched.tries, 16);
    assert_eq!(
        searched.notes.len(),
        1,
        "the silent one searched once: {:?}",
        searched.notes
    );
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn with_a_share_each_target_is_searched_once_and_none_once_stopped() {
    let (module, property) = (module(), property("bank::transfers keeps"));
    let target = scripted(&module, &property, SEARCHED);
    let mut slot = slot(Some(Duration::from_secs(1)), QUICK);
    slot.jobs = vec![(job(&target, 0), &target)];
    let covered = covered(1);
    run_slot(&slot, &covered, &talk());
    assert_eq!(take(&covered.shared.searched).tries, 9);
    covered.shared.stop.store(true, Ordering::Relaxed);
    run_slot(&slot, &covered, &talk());
    assert_eq!(take(&covered.shared.searched).tries, 0);
}

fn plan(workers: usize, budget: Option<Duration>) -> Plan<'static> {
    Plan {
        chosen: Vec::new(),
        budget,
        tries: None,
        workers,
        cover: "bank".to_string(),
        live: crate::fuzz::live::Style::None,
        tab: false,
    }
}

#[test]
fn the_workers_search_their_targets_at_once_and_their_counts_add_up() {
    let module = module();
    let properties = [
        property("bank::transfers keeps"),
        property("bank::transfers adds"),
    ];
    let targets: Vec<Target<'_>> = properties
        .iter()
        .map(|property| scripted(&module, property, &format!("sleep 0.3; {SEARCHED}")))
        .collect();
    let began = Instant::now();
    let guided = searching(
        &plan(2, Some(Duration::from_secs(2))),
        &targets,
        Searched::default(),
        &talk(),
        quiet(),
    );
    let took = began.elapsed();
    let Guided::Searched(searched) = guided else {
        panic!("rounds")
    };
    assert_eq!(searched.tries, 18);
    assert!(took < Duration::from_millis(550), "at once: {took:?}");
    assert!(
        searched.elapsed >= Duration::from_millis(300),
        "{:?}",
        searched.elapsed
    );
}

#[test]
fn a_first_binary_that_cant_search_has_fuzz_run_rounds_unless_one_found() {
    let module = module();
    let property = property("bank::transfers keeps");
    let unready = [scripted(
        &module,
        &property,
        "printf 'NOT-READY\\tno counters\\n'",
    )];
    let guided = searching(
        &plan(1, None),
        &unready,
        Searched::default(),
        &talk(),
        quiet(),
    );
    assert!(matches!(guided, Guided::Rounds(why) if why == "no counters"));
    let found = Searched {
        found: Some(("x".into(), None)),
        ..Searched::default()
    };
    let guided = searching(&plan(1, None), &unready, found, &talk(), quiet());
    assert!(matches!(guided, Guided::Searched(_)));
    let before = Searched {
        before: Some(("x".into(), "no".into())),
        ..Searched::default()
    };
    let guided = searching(&plan(1, None), &unready, before, &talk(), quiet());
    assert!(matches!(guided, Guided::Searched(_)));
}

#[test]
fn the_first_line_says_the_crates_and_the_workers() {
    assert_eq!(
        said_first(&plan(1, None), 1, false),
        "fuzz: coverage-guided, counting branches in bank: 1 worker, a test binary built with \
         coverage counters"
    );
    assert!(
        said_first(&plan(2, None), 2, false)
            .ends_with(": 2 workers, each a test binary built with coverage counters")
    );
    // Where the binaries can't tell proptastic's branches apart, the count is theirs.
    assert!(
        said_first(&plan(1, None), 1, true)
            .starts_with("fuzz: coverage-guided, counting branches in bank's test binary: ")
    );
}

/// No line drawn, with the test's timing.
fn quiet() -> (Live, Timing) {
    (Live::new(crate::fuzz::live::Style::None, None), QUICK)
}

#[test]
fn the_first_line_is_said_once_as_the_search_goes_and_the_line_says_what_it_searches() {
    let (module, property) = (module(), property("bank::transfers keeps"));
    let script = format!("printf 'STARTED\\tx\\t40\\n'; sleep 0.4; {SEARCHED}");
    let targets = [scripted(&module, &property, &script)];
    let drawn = crate::fuzz::live::Captured::default();
    let beat = crate::fuzz::live::Style::Heartbeat(Duration::ZERO);
    let live = Live::new(beat, None).drawn_to(Box::new(drawn.clone()));
    let aloud = Talk {
        streams: false,
        ..talk()
    };
    searching(
        &plan(1, Some(Duration::from_secs(5))),
        &targets,
        Searched::default(),
        &aloud,
        (live, QUICK),
    );
    let text = drawn.text();
    let first = "fuzz: coverage-guided, counting branches in bank: 1 worker";
    assert_eq!(text.matches(first).count(), 1, "{text}");
    let said = text.find(first).unwrap_or_default();
    let shown = text.rfind(" · keeps\n").unwrap_or_default();
    assert!(said < shown, "said as it searched: {text}");
    let streamed = Live::new(beat, None).drawn_to(Box::new(drawn.clone()));
    let before = drawn.text().matches(first).count();
    searching(
        &plan(1, Some(Duration::from_secs(5))),
        &targets,
        Searched::default(),
        &talk(),
        (streamed, QUICK),
    );
    assert_eq!(drawn.text().matches(first).count(), before);
}

#[test]
fn a_binary_that_cant_tell_proptastics_branches_apart_has_its_count_said_to_be_its_own() {
    let (module, property) = (module(), property("bank::transfers keeps"));
    let targets = [scripted(&module, &property, SEARCHED)];
    let drawn = crate::fuzz::live::Captured::default();
    let beat = crate::fuzz::live::Style::Heartbeat(Duration::ZERO);
    let live = Live::new(beat, None).drawn_to(Box::new(drawn.clone()));
    let aloud = Talk {
        streams: false,
        ..talk()
    };
    let whole = Searched {
        whole_binaries: true,
        ..Searched::default()
    };
    let guided = searching(
        &plan(1, Some(Duration::from_millis(500))),
        &targets,
        whole,
        &aloud,
        (live, QUICK),
    );

    let text = drawn.text();
    assert!(
        text.contains("fuzz: coverage-guided, counting branches in bank's test binary: 1 worker"),
        "{text}"
    );
    let Guided::Searched(searched) = guided else {
        panic!("it searched");
    };
    assert!(searched.whole_binaries);
}

#[test]
fn a_binary_that_ends_unanswered_failed_once_it_started_a_search() {
    for (script, failed) in [
        ("printf 'NOISE\\tx\\n'; exit 0", false),
        ("printf 'STARTED\\tx\\t40\\n'; exit 0", true),
    ] {
        let covered = covered(1);
        searched_once(script, &covered, Duration::from_secs(2), QUICK);
        let searched = take(&covered.shared.searched);
        assert_eq!(searched.host_failed.is_some(), failed, "{script}");
        assert_eq!(searched.notes.len(), usize::from(!failed), "{script}");
    }
}

#[test]
fn a_binary_that_answered_is_let_end_of_itself() {
    let dir = scratch("answered");
    let ended = dir.join("ended");
    let script = format!("{SEARCHED}; sleep 0.2; touch '{}'", ended.display());
    let covered = covered(1);
    let (again, _) = searched_once(&script, &covered, Duration::from_secs(2), QUICK);
    assert!(again);
    assert!(ended.exists(), "it was stopped as it ended");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn the_line_is_drawn_until_the_last_worker_is_done_then_taken_away() {
    let module = module();
    let (quick, slow) = (
        property("bank::transfers keeps"),
        property("bank::transfers adds"),
    );
    let targets = [
        scripted(&module, &quick, SEARCHED),
        scripted(&module, &slow, &format!("sleep 0.4; {SEARCHED}")),
    ];
    let drawn = crate::fuzz::live::Captured::default();
    let beat = crate::fuzz::live::Style::Heartbeat(Duration::ZERO);
    let live = Live::new(beat, None).drawn_to(Box::new(drawn.clone()));
    let plan = plan(2, Some(Duration::from_secs(5)));
    searching(&plan, &targets, Searched::default(), &talk(), (live, QUICK));
    let beats = drawn.text().matches("fuzz: searching").count();
    assert!(beats >= 30, "drawn as the slow one searched: {beats}");

    let drawn = crate::fuzz::live::Captured::default();
    let counter = crate::fuzz::live::Style::Counter;
    let live = Live::new(counter, None).drawn_to(Box::new(drawn.clone()));
    searching(
        &plan,
        &targets[1..],
        Searched::default(),
        &talk(),
        (live, QUICK),
    );
    assert!(drawn.text().ends_with("\r\x1b[2K"), "{:?}", drawn.text());
}

#[test]
fn a_binary_that_ended_of_itself_has_its_stderr_read_to_its_end() {
    let covered = covered(1);
    // What it started writes to stderr after it's gone, its stdout already closed.
    let script = "(exec >&-; sleep 0.3; echo late >&2) & exit 3";
    searched_once(script, &covered, Duration::from_secs(2), QUICK);
    let (_, tail) = take(&covered.shared.searched).host_failed.unwrap();
    assert_eq!(tail, ["late"]);
}

#[test]
fn a_binary_that_finds_inside_its_first_second_has_its_branches_counted() {
    let module = module();
    let (finds, waits) = (
        property("bank::transfers keeps"),
        property("bank::transfers adds"),
    );
    // As a binary says it: no PROGRESS in its first second, but how far it got just before FOUND.
    let found = "printf 'STARTED\\tx\\t40\\nPROGRESS\\t7\\t7\\t1\\t12\\t9\\t40\\n\
                 FOUND\\tc0123abcd\\t7\\n'; exit 101";
    let stopped = "printf 'STARTED\\tx\\t40\\n'; read stop; \
                   printf 'SEARCHED\\t3\\t3\\t0\\t2\\t40\\n'";
    let targets = [
        scripted(&module, &finds, found),
        scripted(&module, &waits, stopped),
    ];
    let plan = plan(2, Some(Duration::from_secs(5)));
    let guided = searching(&plan, &targets, Searched::default(), &talk(), quiet());
    let Guided::Searched(searched) = guided else {
        panic!("rounds")
    };
    assert_eq!((searched.reached, searched.loaded), (Some(9), Some(40)));
    let said = crate::fuzz::said(&searched, &plan);
    let counted = " · 9 of 40 branches in bank · found c0123abcd";
    assert!(said.contains(counted), "{said}");
}
