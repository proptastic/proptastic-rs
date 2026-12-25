//! The tests here that start a process or wait on the clock: the end-to-end tier, which the
//! unit tier skips (`cargo xtask tiers`).

use super::*;

#[test]
fn a_binary_that_searches_is_searched_again_and_its_counts_kept() {
    let covered = covered(1);
    let (went, took) = searched_once(SEARCHED, &covered, Duration::from_secs(2), QUICK);
    assert_eq!(went, Went::ToItsEnd);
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
        Heard::Answered(Went::ToItsEnd)
    );
    assert_eq!(
        running.finish(QUICK.ending).0.tail,
        ["running 1 test", "late"]
    );
}

#[test]
fn a_binary_armed_runs_its_property_with_its_variables_and_a_failure_ends_the_search() {
    let covered = covered(1);
    let script =
        "echo \"$PROPTASTIC_FUZZ|$0 $1 $2|$PROPTASTIC_BUDGET|$PROPTASTIC_DIR\" >&2; exit 3";
    let (went, _) = searched_once(script, &covered, Duration::from_secs(2), QUICK);
    assert_eq!(went, Went::Over);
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

/// `script` run as a binary whose files are in a scratch directory, `name`, with a hang left there
/// an hour ago: what was searched.
fn left_a_hang(name: &str, script: &str) -> Searched {
    let dir = scratch(name);
    let old = dir.join("fuzz/hang-01d01d01");
    std::fs::create_dir_all(dir.join("fuzz")).unwrap();
    std::fs::write(&old, "1/1\n").unwrap();
    let hour_ago = SystemTime::now() - Duration::from_secs(3_600);
    let file = std::fs::File::options().write(true).open(&old).unwrap();
    file.set_modified(hour_ago).unwrap();
    let (module, property) = (
        Module {
            files: dir.clone(),
            ..module()
        },
        property("bank::transfers keeps"),
    );
    let target = scripted(&module, &property, script);
    let covered = covered(1);
    let slot = slot(Some(Duration::from_secs(2)), QUICK);
    let share = Some(Duration::from_secs(2));
    let went = searched_one((&job(&target, 0), &target), &slot, share, &covered, &talk());
    assert_eq!(went, Went::Over);
    assert_eq!(take(&covered.shared.now)[0].searching, "");
    std::fs::remove_dir_all(dir).ok();
    take(&covered.shared.searched)
}

#[test]
fn a_binary_that_ends_with_3_and_leaves_its_input_hung() {
    let script = "printf 'STARTED\\tx\\t40\\n'; echo 7/9 > \"$PROPTASTIC_DIR/fuzz/hang-1a2b3c4d\"; \
                  exit 3";
    let searched = left_a_hang("hung", script);
    let [(property, file)] = &searched.hangs[..] else {
        panic!("{:?}", searched.hangs)
    };
    assert_eq!(property, "bank::transfers keeps");
    assert_eq!(file.file_name().unwrap(), "hang-1a2b3c4d");
    assert!(searched.host_failed.is_none(), "{:?}", searched.host_failed);
}

#[test]
fn only_an_input_written_since_and_an_exit_of_3_are_a_hang() {
    let older = "printf 'STARTED\\tx\\t40\\n'; exit 3";
    let failed = "printf 'STARTED\\tx\\t40\\n'; echo 7/9 > \"$PROPTASTIC_DIR/fuzz/hang-1a2b3c4d\"; \
                  exit 1";
    let unstarted =
        "printf 'running 1\\n'; echo 7/9 > \"$PROPTASTIC_DIR/fuzz/hang-1a2b3c4d\"; exit 3";
    for (name, script) in [
        ("older", older),
        ("failed", failed),
        ("unstarted", unstarted),
    ] {
        let searched = left_a_hang(name, script);
        assert!(searched.hangs.is_empty(), "{name}: {:?}", searched.hangs);
        assert!(searched.host_failed.is_some(), "{name}");
    }
}

#[test]
fn a_binary_that_crashed_and_left_its_input_names_it() {
    let left = "echo 7/9 > \"$PROPTASTIC_DIR/fuzz/crash-1a2b3c4d\"; echo why >&2; exit 134";
    let searched = left_a_hang("crashed", &format!("printf 'STARTED\\tx\\t40\\n'; {left}"));
    let [file] = &searched.crashes[..] else {
        panic!("{:?}", searched.crashes)
    };
    assert_eq!(file.file_name().unwrap(), "crash-1a2b3c4d");
    let (what, tail) = searched.host_failed.unwrap();
    let start = "the test binary of keeps failed on an input of its search, which is in ";
    let end = "crash-1a2b3c4d, its choices in the corpus's form";
    assert!(what.starts_with(start) && what.ends_with(end), "{what}");
    assert_eq!(tail, ["why"]);
    // One that never started its search ran no input of it.
    let searched = left_a_hang("unsearched", &format!("printf 'running 1\\n'; {left}"));
    assert!(searched.crashes.is_empty(), "{:?}", searched.crashes);
    let (what, _) = searched.host_failed.unwrap();
    assert_eq!(what, "the test binary of keeps failed");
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
    let (went, _) = searched_once("exit 0", &covered, Duration::from_secs(2), QUICK);
    assert_eq!(went, Went::Over);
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
    let (went, took) = searched_once(script, &covered, Duration::from_secs(5), QUICK);
    assert_eq!(went, Went::Over);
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
    let went = searched_one((&job, &target), &slot, None, &covered, &talk());
    assert_eq!(went, Went::Over);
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
        Heard::Answered(Went::ToItsEnd)
    );
    // Only the one STOP was sent, and its stdin closed once it answered.
    assert_eq!(running.finish(QUICK.ending).0.tail, ["done"]);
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
    let (went, took) = searched_once(script, &covered, Duration::from_secs(5), timing);
    assert_eq!(went, Went::Over);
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
    assert_eq!(running.finish(QUICK.ending).0.exit, None);
}

#[test]
fn a_binary_that_holds_on_past_its_output_is_stopped() {
    let running = started("exec >&-; exec sleep 30");
    let began = Instant::now();
    let (ran, _) = running.finish(Duration::from_millis(200));
    assert!(
        began.elapsed() < Duration::from_secs(2),
        "{:?}",
        began.elapsed()
    );
    assert_eq!(ran.exit, None);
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
        [("bank::transfers keeps".into(), Some("c0123abcd".into()))]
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
        found: vec![("x".into(), None)],
        ..Searched::default()
    };
    let guided = searching(&plan(1, None), &unready, found, &talk(), quiet());
    assert!(matches!(guided, Guided::Searched(_)));
    let failing = Searched {
        already: vec![crate::fuzz::already::Already {
            id: "x".into(),
            name: "x".into(),
            said: "no".into(),
        }],
        ..Searched::default()
    };
    let guided = searching(&plan(1, None), &unready, failing, &talk(), quiet());
    assert!(matches!(guided, Guided::Searched(_)));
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
    let (went, _) = searched_once(&script, &covered, Duration::from_secs(2), QUICK);
    assert_eq!(went, Went::ToItsEnd);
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
    let counted = " · 9 of 40 branches in bank · seed 0x5eed · found c0123abcd";
    assert!(said.contains(counted), "{said}");
}

#[test]
fn with_tries_each_target_is_searched_once_untimed_its_seed_its_workers_next() {
    let dir = scratch("seeded");
    let log = dir.join("armed");
    let mut plan = plan(2, None);
    plan.tries = Some(500);
    let (tries, armed) = searched_seeded(&plan, &log);
    // Worker 0 has a and c, worker 1 has b, each search's seed the next of its worker's stream.
    let mut first = Stream::of(0x5eed, 0);
    let (a, c) = (first.next_seed(), first.next_seed());
    let b = Stream::of(0x5eed, 1).next_seed();
    let said = |path: &str, seed: u64| format!("bank::transfers {path} {seed:#x} untimed 500");
    assert_eq!(armed, [said("a", a), said("b", b), said("c", c)]);
    let counted = |seed: u64| (seed & 0xfff) + 1;
    assert_eq!(tries, counted(a) + counted(b) + counted(c));
    assert_eq!(
        searched_seeded(&plan, &log),
        (tries, armed.clone()),
        "again"
    );
    plan.seed = 0x5eee;
    let (_, other) = searched_seeded(&plan, &log);
    assert!(
        other.iter().zip(&armed).all(|(one, two)| one != two),
        "{other:?}"
    );
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_seeded_search_finds_the_same_input_again() {
    let dir = scratch("found-again");
    let module = module();
    let property = property("bank::transfers keeps");
    // It finds an input named by its seed, as a search from that seed finds the same one.
    let script = "printf 'STARTED\\tx\\t40\\nFOUND\\tc%s\\t7\\n' \
                  \"$(printf %s \"${PROPTASTIC_FUZZ_SEED#0x}\" | head -c 8)\"; exit 101";
    let targets = [scripted(&module, &property, script)];
    let mut plan = plan(1, None);
    plan.tries = Some(10);
    let found = |plan: &Plan<'_>| {
        let Guided::Searched(searched) =
            searching(plan, &targets, Searched::default(), &talk(), quiet())
        else {
            panic!("rounds")
        };
        searched.found
    };
    let first = found(&plan);
    let seed = Stream::of(0x5eed, 0).next_seed();
    let id = format!("c{}", &format!("{seed:x}")[..8]);
    assert_eq!(first, [("bank::transfers keeps".into(), Some(id))]);
    assert_eq!(found(&plan), first);
    plan.seed = 1;
    assert_ne!(found(&plan), first);
    std::fs::remove_dir_all(dir).ok();
}

/// A binary whose search crashes on its ninth try, as a Swift binary's trap does: it says how far
/// it got, writes its running file marked `crashed` when `marks`, and is killed by `SIGILL`. Run
/// again unarmed, it reports the crash as the library does when `reports`, writing `event`.
fn crashing(event: &Path, marks: bool, reports: bool) -> String {
    let mark = if marks { "\\ncrashed" } else { "" };
    let failed = r#"{"schema":"proptastic.events/v1","edition":"swift","reason":"property-failed","property":"keeps()","run":"6bc3ab779dec2ae6","started":"2999-01-01T00:00:00.000Z","id":"c0123abcd","tries":9,"shrunk":true,"flaky":false,"counterexample":{"text":"","values":[]},"assertion":"Swift/x.swift:9: Fatal error: Division by zero","rendered":"keeps() crashed"}"#;
    let report = if reports {
        format!(
            "mkdir -p '{dir}'; printf '%s' '{failed}' > '{file}'; ",
            dir = event.parent().unwrap().display(),
            file = event.display()
        )
    } else {
        String::new()
    };
    format!(
        "if [ -n \"$PROPTASTIC_FUZZ\" ]; then \
           printf 'STARTED\\tx\\t40\\nPROGRESS\\t5\\t5\\t1\\t3\\t2\\t40\\n'; \
           mkdir -p \"$PROPTASTIC_DIR/running\"; \
           printf 'at=BankTests/Keeps.swift:7\\nsearch=0x1\\ntry=9\\nchoices=1/9{mark}\\n' \
             > \"$PROPTASTIC_DIR/running/keeps.txt\"; \
           kill -ILL $$; \
         fi; \
         {report}exit 1"
    )
}

/// `script` searched once as the property `keeps()` at `BankTests/Keeps.swift:7`, its files in
/// `dir`: what the search came to.
fn searched_in(dir: &Path, script: &str) -> Searched {
    let module = Module {
        dir: dir.to_path_buf(),
        files: dir.join("files"),
        path: String::new(),
    };
    let mut property = property("BankTests.Keeps/keeps()");
    property.at = Some(proptastic_files::manifest::At {
        path: "BankTests/Keeps.swift".into(),
        line: 7,
    });
    let target = scripted(&module, &property, script);
    let covered = covered(1);
    let slot = slot(Some(Duration::from_secs(5)), QUICK);
    let share = Some(Duration::from_secs(5));
    let went = searched_one((&job(&target, 0), &target), &slot, share, &covered, &talk());
    assert_eq!(went, Went::Over);
    assert!(covered.shared.stop.load(Ordering::Relaxed));
    take(&covered.shared.searched)
}

#[test]
fn a_try_that_crashes_the_binary_is_replayed_unarmed_and_found() {
    let dir = scratch("crashed");
    let event = proptastic_files::events::file(&dir.join("files"), "BankTests.Keeps/keeps()");
    let searched = searched_in(&dir, &crashing(&event, true, true));
    assert_eq!(
        searched.found,
        [("BankTests.Keeps/keeps()".into(), Some("c0123abcd".into()))]
    );
    assert_eq!(searched.tries, 9);
    assert_eq!((searched.reached, searched.loaded), (Some(2), Some(40)));
    assert_eq!(
        searched.notes,
        [
            "keeps crashed its test binary with SIGILL on try 9 of its search: Swift/x.swift:9: Fatal \
          error: Division by zero. proptastic ran it once more, and the library replayed the crash \
          in child processes."
        ]
    );
    assert!(searched.host_failed.is_none());
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_crash_no_running_file_marks_or_the_replay_doesnt_report_is_the_binarys_failure() {
    for (marks, reports) in [(false, true), (true, false)] {
        let dir = scratch(&format!("unreplayed-{marks}-{reports}"));
        let event = proptastic_files::events::file(&dir.join("files"), "BankTests.Keeps/keeps()");
        let searched = searched_in(&dir, &crashing(&event, marks, reports));
        assert_eq!(searched.found, []);
        let (what, _) = searched.host_failed.unwrap();
        assert_eq!(what, "the test binary of keeps failed");
        std::fs::remove_dir_all(dir).ok();
    }
}

/// What `searching` comes to on `scripts`, each a property's binary, its worker one, until `plan`
/// ends it.
fn searched_by(plan: &Plan<'_>, scripts: &[(&str, &str)]) -> Searched {
    let module = module();
    let properties: Vec<Named> = scripts
        .iter()
        .map(|(path, _)| property(&format!("bank::transfers {path}")))
        .collect();
    let targets: Vec<Target<'_>> = properties
        .iter()
        .zip(scripts)
        .map(|(property, (_, script))| scripted(&module, property, script))
        .collect();
    let Guided::Searched(searched) =
        searching(plan, &targets, Searched::default(), &talk(), quiet())
    else {
        panic!("rounds")
    };
    *searched
}

const FINDS: &str = "printf 'STARTED\\tx\\t40\\nFOUND\\tc0123abcd\\t7\\n'; exit 101";

const FAILED_BEFORE: &str = "printf 'STARTED\\tx\\t40\\n\
                             ERROR\\tkeeps failed before its search: no\\n'; exit 101";

#[test]
fn a_find_ends_its_own_propertys_search_and_the_others_go_on() {
    let scripts = [
        ("a", FINDS),
        ("b", FAILED_BEFORE),
        ("c", SEARCHED),
        ("d", FINDS),
    ];
    let mut counted = plan(1, None);
    counted.tries = Some(9);
    for plan in [plan(1, Some(Duration::from_secs(4))), counted] {
        let searched = searched_by(&plan, &scripts);
        let found = |path: &str| (format!("bank::transfers {path}"), Some("c0123abcd".into()));
        assert_eq!(searched.found, [found("a"), found("d")]);
        assert_eq!(searched.already.len(), 1);
        assert_eq!(searched.already[0].id, "bank::transfers b");
        assert_eq!(searched.already[0].said, "no");
        assert_eq!(searched.tries % 9, 14 % 9, "both finds' tries, and c's");
        assert!(searched.tries >= 23, "c was searched: {}", searched.tries);
    }
}

#[test]
fn without_an_end_the_first_find_ends_every_search_but_a_known_failure_ends_only_its_own() {
    let scripts = [("a", FAILED_BEFORE), ("b", FINDS), ("c", SEARCHED)];
    let searched = searched_by(&plan(1, None), &scripts);
    assert_eq!(searched.already.len(), 1);
    assert_eq!(searched.found.len(), 1);
    assert_eq!(searched.tries, 7, "c wasn't searched");
}

#[test]
fn a_find_is_recorded_unless_the_environment_says_whether_to() {
    let dir = scratch("records");
    let said = dir.join("said");
    let script = format!(
        "echo \"$PROPTASTIC_CORPUS_RECORD\" >> '{}'; {SEARCHED}",
        said.display()
    );
    for (records, wrote) in [(true, "true"), (false, "")] {
        std::fs::remove_file(&said).ok();
        let mut plan = plan(1, Some(Duration::from_secs(1)));
        plan.records = records;
        searched_by(&plan, &[("a", &script)]);
        assert_eq!(std::fs::read_to_string(&said).unwrap().trim(), wrote);
    }
    std::fs::remove_dir_all(dir).ok();
}
