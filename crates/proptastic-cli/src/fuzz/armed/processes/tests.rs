use std::path::PathBuf;

use proptastic_files::manifest::{Profile, Property, Seeded};
use proptastic_hosts::Module;

use super::*;
use crate::fuzz::Before;
use crate::select::Named;
use crashed::Replayed;

mod fakes;

/// Timing short enough for a test: a binary that doesn't end once told is given up on at once.
const QUICK: Timing = Timing {
    poll: Duration::from_millis(5),
    ending: Duration::from_secs(2),
    overrun: Duration::from_millis(50),
};

fn property(id: &str) -> Named {
    Named::from(Property {
        id: id.into(),
        class: "bank::transfers".into(),
        method: "keeps".into(),
        signature: "keeps".into(),
        key: id.into(),
        domains: String::new(),
        seed: "0x1".into(),
        seeded: Seeded::Random,
        tries: 100,
        budget: None,
        profile: Profile::Local,
        at: None,
        task: None,
    })
}

fn module() -> Module {
    Module {
        dir: PathBuf::from("/w"),
        files: PathBuf::from("/w/target/proptastic"),
        path: String::new(),
    }
}

fn target<'a>(module: &'a Module, property: &'a Named) -> Target<'a> {
    Target {
        module,
        property,
        invocation: Invocation {
            program: vec!["/w/target/debug/deps/transfers-0123".into()],
            args: vec!["keeps".into(), "--exact".into()],
            dir: PathBuf::from("/w/bank"),
            elsewhere: "",
        },
        armed: vec!["--nocapture".into()],
        runner: binaries::as_cargo_runs(std::path::Path::new("/w/bank"), "bank::transfers")
            .to_vec(),
    }
}

/// The value `variables` sets `name` to.
fn set(variables: &[Variable], name: &str) -> Option<String> {
    variables.iter().find_map(|variable| match variable {
        Variable::Set(set, value) if set == name => Some(value.clone()),
        _ => None,
    })
}

#[test]
fn an_armed_binary_runs_its_property_alone_with_a_fresh_seed_and_its_share() {
    let (module, property) = (module(), property("bank::transfers keeps"));
    let target = target(&module, &property);
    assert_eq!(armed(&target).args, ["keeps", "--exact", "--nocapture"]);
    let removed = |variables: &[Variable], name: &str| {
        variables
            .iter()
            .any(|variable| *variable == Variable::Removed(name.to_string()))
    };
    let shared = variables(&target, Some(Duration::from_millis(1_500)), None, 0x5eed);
    let fuzz = set(&shared, "PROPTASTIC_FUZZ");
    assert_eq!(fuzz.as_deref(), Some("bank::transfers keeps"));
    let seed = set(&shared, "PROPTASTIC_FUZZ_SEED");
    assert_eq!(seed.as_deref(), Some("0x5eed"));
    let budget = set(&shared, "PROPTASTIC_BUDGET");
    assert_eq!(budget.as_deref(), Some("1500ms"));
    let files = set(&shared, "PROPTASTIC_DIR");
    assert_eq!(files.as_deref(), Some("/w/target/proptastic"));
    let binary = set(&shared, "NEXTEST_BINARY_ID");
    assert_eq!(binary.as_deref(), Some("bank::transfers"));
    assert!(removed(&shared, "PROPTASTIC_TRIES"));
    assert!(removed(&shared, "PROPTASTIC_EVENTS"));
    let short = variables(&target, Some(Duration::from_millis(5)), Some(u64::MAX), 1);
    assert_eq!(set(&short, "PROPTASTIC_BUDGET").as_deref(), Some("100ms"));
    let tries = set(&short, "PROPTASTIC_TRIES");
    assert_eq!(tries.as_deref(), Some("4294967295"));
}

#[test]
fn the_targets_are_dealt_to_the_workers_in_turn_each_with_its_share() {
    let module = module();
    let properties: Vec<Named> = ["a", "b", "c"]
        .iter()
        .map(|path| property(&format!("bank::transfers {path}")))
        .collect();
    let targets: Vec<Target<'_>> = properties.iter().map(|p| target(&module, p)).collect();
    let plan = Plan {
        chosen: Vec::new(),
        known: 0,
        budget: Some(Duration::from_secs(4)),
        tries: Some(9),
        workers: 2,
        seed: 0x5eed,
        cover: String::new(),
        records: true,
        before: Default::default(),
        live: crate::fuzz::live::Style::None,
        tab: false,
    };
    let slots = slots(&plan, &targets, 2, QUICK);
    let tests: Vec<Vec<&str>> = slots
        .iter()
        .map(|slot| slot.jobs.iter().map(|(job, _)| job.test.as_str()).collect())
        .collect();
    assert_eq!(tests, [vec!["a", "c"], vec!["b"]]);
    let share = |slot: &Slot<'_>| slot.time.share(slot.jobs.len());
    assert_eq!(share(&slots[0]), Some(Duration::from_secs(2)));
    assert_eq!(share(&slots[1]), Some(Duration::from_secs(4)));
    assert_eq!((slots[1].index, slots[1].tries), (1, Some(9)));
    let (last, _) = &slots[0].jobs[1];
    assert_eq!(
        (last.id.as_str(), last.name.as_str(), last.group),
        ("bank::transfers c", "keeps", 2)
    );
    let unpathed = property("vault");
    assert_eq!(job(&target(&module, &unpathed), 0).test, "vault");
}

fn covered(workers: usize) -> Covered {
    Covered::new(Shared::new(Searched::default(), workers, false))
}

#[test]
fn not_ready_before_any_search_ends_them_all_and_after_one_is_said() {
    let (module, property) = (module(), property("bank::transfers keeps"));
    let target = target(&module, &property);
    let job = job(&target, 0);
    let slot = Slot {
        index: 0,
        jobs: Vec::new(),
        time: Time::Endless,
        tries: None,
        records: true,
        seeds: Mutex::new(Stream::of(1, 0)),
        timing: QUICK,
    };
    let first = covered(1);
    let said = answer(&["NOT-READY", "no", "counters"], &job, &slot, &first);
    assert!(matches!(said, Some(Heard::NotReady(why)) if why == "no counters"));
    not_ready(&first, &job, "no counters".into());
    not_ready(&first, &job, "again".into());
    assert_eq!(take(&first.not_ready).as_deref(), Some("no counters"));
    assert!(first.shared.stop.load(Ordering::Relaxed));

    let later = covered(1);
    let started = ["STARTED", "bank::transfers keeps", "40"];
    assert!(answer(&started, &job, &slot, &later).is_none());
    assert!(later.started.load(Ordering::Relaxed));
    not_ready(&later, &job, "no counters".into());
    assert_eq!(take(&later.not_ready), None);
    let notes = take(&later.shared.searched).notes;
    assert_eq!(notes, ["keeps wasn't searched: no counters"]);
    let progress = ["PROGRESS", "1", "1", "1", "1", "1", "40"];
    assert!(answer(&progress, &job, &slot, &later).is_none());
    let searched = ["SEARCHED", "5", "4", "1", "2", "40"];
    let answered = answer(&searched, &job, &slot, &later);
    assert!(matches!(answered, Some(Heard::Answered(Went::ToItsEnd))));
}

#[test]
fn ending_unanswered_is_a_note_when_it_passed_unstarted_else_the_binarys_failure() {
    let (module, property) = (module(), property("bank::transfers keeps"));
    let target = target(&module, &property);
    let quiet = covered(1);
    let passed = Ran {
        exit: Some(0),
        tail: Vec::new(),
    };
    ended(
        &quiet,
        &target,
        passed.clone(),
        false,
        ("shown".into(), None),
    );
    let searched = take(&quiet.shared.searched);
    assert_eq!(searched.notes.len(), 1);
    assert!(searched.host_failed.is_none());

    let started = covered(1);
    ended(&started, &target, passed, true, ("shown".into(), None));
    let searched = take(&started.shared.searched);
    let failed = ("the test binary of keeps failed".to_string(), Vec::new());
    assert_eq!(searched.host_failed, Some(failed));
    assert_eq!(searched.ran, "shown");
    assert!(started.shared.stop.load(Ordering::Relaxed));
}

/// A directory of the test's own, empty, under the system's temporary directory.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "proptastic-processes-{}-{name}",
        std::process::id()
    ));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// When the searches of the crash tests began: `2001-09-09T01:46:40.000Z`, to the millisecond.
fn began() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_millis(1_000_000_000_000)
}

/// The library's event of `keeps()` failing, started at `started`, after `tries`, its runtime
/// having said `assertion`.
fn failed_event(started: &str, tries: u64, assertion: &str) -> String {
    format!(
        r#"{{"schema":"proptastic.events/v1","edition":"swift","reason":"property-failed","property":"keeps()","run":"6bc3ab779dec2ae6","started":"{started}","id":"c0123abcd","tries":{tries},"shrunk":true,"flaky":false,"counterexample":{{"text":"","values":[]}},"assertion":"{assertion}","rendered":"keeps() crashed"}}"#
    )
}

/// `keeps()` at `BankTests/Keeps.swift:7`, its files in `dir`'s `files`: its running file marked
/// `crashed`, and its event `event`, where there is one.
fn crashed_in(dir: &std::path::Path, event: Option<&str>) -> (Module, Named) {
    let module = Module {
        dir: dir.to_path_buf(),
        files: dir.join("files"),
        path: String::new(),
    };
    let running = module.files.join(proptastic_hosts::swiftpm::RUNNING);
    std::fs::create_dir_all(&running).unwrap();
    let marked = "at=BankTests/Keeps.swift:7\nsearch=0x1\ntry=9\ncrashed\n";
    std::fs::write(running.join("keeps.txt"), marked).unwrap();
    let mut property = property("BankTests.Keeps/keeps()");
    property.at = Some(proptastic_files::manifest::At {
        path: "BankTests/Keeps.swift".into(),
        line: 7,
    });
    if let Some(event) = event {
        let file = proptastic_files::events::file(&module.files, &property.id);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, event).unwrap();
    }
    (module, property)
}

/// What the library reported of `keeps()`'s crash, its event `event`, its search begun at `began`,
/// when the replay `ran`.
fn reported(name: &str, event: Option<&str>, began: SystemTime, ran: bool) -> Option<Replayed> {
    let dir = scratch(name);
    let (module, property) = crashed_in(&dir, event);
    let target = target(&module, &property);
    let replay = || if ran { Ok(()) } else { Err("couldn't run") };
    let reported = crashed::replayed_by(&target, began, replay);
    std::fs::remove_dir_all(dir).ok();
    reported
}

#[test]
fn a_crash_is_what_the_replay_reported_since_the_search_began() {
    let at_once = failed_event(
        "2001-09-09T01:46:40.000Z",
        9,
        "Fatal error: Division by zero",
    );
    assert_eq!(
        reported("at-once", Some(&at_once), began(), true),
        Some(Replayed {
            id: Some("c0123abcd".into()),
            tries: Some(9),
            assertion: Some("Fatal error: Division by zero".into()),
        })
    );
    let later = failed_event("2001-09-09T01:46:40.001Z", 9, "said");
    assert!(reported("later", Some(&later), began(), true).is_some());
    let before = failed_event("2001-09-09T01:46:39.999Z", 9, "said");
    assert_eq!(reported("before", Some(&before), began(), true), None);
}

#[test]
fn a_crash_names_no_try_when_its_event_counted_none_and_says_nothing_it_didnt() {
    let silent = failed_event("2001-09-09T01:46:40.000Z", 0, "");
    let reported = reported("silent", Some(&silent), began(), true).unwrap();
    assert_eq!((reported.tries, reported.assertion), (None, None));
}

#[test]
fn no_crash_is_reported_when_the_replay_couldnt_run_or_reported_nothing() {
    let event = failed_event("2999-01-01T00:00:00.000Z", 9, "said");
    assert_eq!(reported("unrun", Some(&event), began(), false), None);
    assert_eq!(reported("unreported", None, began(), true), None);
    assert_eq!(
        reported("unreadable", Some("{not an event"), began(), true),
        None
    );
    let before_time = SystemTime::UNIX_EPOCH - Duration::from_secs(1);
    assert_eq!(reported("timeless", Some(&event), before_time, true), None);
}

#[test]
fn only_a_binary_that_ended_in_the_middle_of_its_search_is_replayed() {
    assert!(Heard::Ended { started: true }.ended_mid_search());
    assert!(!Heard::Ended { started: false }.ended_mid_search());
    assert!(!Heard::Answered(Went::Over).ended_mid_search());
    assert!(!Heard::Overran.ended_mid_search());
}

/// `keeps`'s crash, killed by `SIGILL` with `last` its search's last progress, given to
/// [`found_crash`] with what `replay` reported: whether it was found, and the search so far.
fn found_with(
    covered: &Covered,
    last: Now,
    replay: impl FnOnce() -> Option<Replayed>,
) -> (bool, Searched) {
    let (module, property) = (module(), property("BankTests.Keeps/keeps()"));
    let job = job(&target(&module, &property), 0);
    let crash = Crash {
        job: &job,
        killed: Killed::Signal(4),
        last,
    };
    let found = found_crash(&crash, 0, covered, replay);
    (found, take(&covered.shared.searched))
}

fn replayed(tries: Option<u64>) -> Replayed {
    Replayed {
        id: Some("c0123abcd".into()),
        tries,
        assertion: None,
    }
}

#[test]
fn a_crash_is_not_replayed_once_the_search_is_stopping() {
    let covered = covered(1);
    covered.shared.stop.store(true, Ordering::Relaxed);
    let replayed = std::cell::Cell::new(false);
    let (found, searched) = found_with(&covered, Now::default(), || {
        replayed.set(true);
        None
    });
    assert!(!found);
    assert!(!replayed.get());
    assert!(searched.notes.is_empty());
}

#[test]
fn the_live_line_says_a_crash_is_being_replayed_from_where_the_search_got() {
    let covered = covered(1);
    let last = Now {
        tries: 5,
        ..Now::default()
    };
    let (found, searched) = found_with(&covered, last, || {
        let now = last_now(&covered.shared, 0);
        assert_eq!(now.searching, "replaying a crash of keeps");
        assert_eq!(now.tries, 5);
        None
    });
    assert!(!found);
    assert_eq!(searched.found, []);
    assert!(!covered.shared.stop.load(Ordering::Relaxed));
}

#[test]
fn a_replayed_crash_is_found_on_the_try_it_says_else_the_last_progress() {
    let progressed = |tries| Now {
        tries,
        branches: Some((2, 40)),
        ..Now::default()
    };
    let found_on = |last: Now, said: Option<u64>| {
        let covered = covered(1);
        let (found, searched) = found_with(&covered, last, || Some(replayed(said)));
        assert!(found);
        assert!(covered.shared.stop.load(Ordering::Relaxed));
        searched
    };
    let said = found_on(progressed(5), Some(9));
    assert_eq!(said.tries, 9);
    assert_eq!((said.reached, said.loaded), (Some(2), Some(40)));
    let found = [("BankTests.Keeps/keeps()".into(), Some("c0123abcd".into()))];
    assert_eq!(said.found, found);
    assert!(said.notes[0].starts_with("keeps crashed its test binary with SIGILL on try 9 "));
    let progress = found_on(progressed(5), None);
    assert_eq!(progress.tries, 5);
    assert!(progress.notes[0].contains(" on try 5 of its search."));
    let unprogressed = found_on(Now::default(), None);
    assert_eq!(unprogressed.tries, 0);
    assert!(unprogressed.notes[0].contains("SIGILL during its search."));
}

#[test]
fn a_replayed_crash_the_property_already_had_is_no_find() {
    let dir = scratch("known-crash");
    let known = failed_event("2999-01-01T00:00:00.000Z", 9, "said").replacen(
        "\"tries\":9",
        "\"tries\":9,\"fromCorpus\":true",
        1,
    );
    let file = proptastic_files::events::file(&dir, "BankTests.Keeps/keeps()");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, known).unwrap();
    let covered = Covered::new(Shared {
        before: Before::saved_in(&dir, "BankTests.Keeps/keeps()"),
        ..Shared::new(Searched::default(), 1, false)
    });
    let (reported, searched) = found_with(&covered, Now::default(), || Some(replayed(Some(9))));
    std::fs::remove_dir_all(dir).ok();
    assert!(reported);
    assert_eq!(searched.found, []);
    assert_eq!(searched.already[0].said, "said");
    assert_eq!(searched.notes, [""; 0]);
    assert!(!covered.shared.stop.load(Ordering::Relaxed));
}

#[test]
fn one_test_app_is_a_worker_and_more_are_workers() {
    assert_eq!(apps(1), ("worker", "a test app"));
    assert_eq!(apps(2), ("workers", "each a test app"));
}
