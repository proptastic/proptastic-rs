use std::path::PathBuf;

use proptastic_files::manifest::{Profile, Property, Seeded};
use proptastic_hosts::{Invocation, Module};

use super::*;

fn property(id: &str) -> Property {
    Property {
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
    }
}

fn module() -> Module {
    Module {
        dir: PathBuf::from("/w"),
        files: PathBuf::from("/w/target/proptastic"),
        path: String::new(),
    }
}

fn target<'a>(module: &'a Module, property: &'a Property) -> Target<'a> {
    Target {
        module,
        property,
        invocation: Invocation {
            program: vec!["/w/target/debug/deps/transfers-0123".into()],
            args: vec!["keeps".into(), "--exact".into()],
            dir: PathBuf::from("/w/bank"),
            elsewhere: "",
        },
        binary: "bank::transfers".into(),
    }
}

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
    let shared = variables(&target, Duration::from_millis(1_500), None);
    let fuzz = set(&shared, "PROPTASTIC_FUZZ");
    assert_eq!(fuzz.as_deref(), Some("bank::transfers keeps"));
    let seed = set(&shared, "PROPTASTIC_FUZZ_SEED").unwrap_or_default();
    assert!(seed.starts_with("0x"), "{seed}");
    let budget = set(&shared, "PROPTASTIC_BUDGET");
    assert_eq!(budget.as_deref(), Some("1500ms"));
    let files = set(&shared, "PROPTASTIC_DIR");
    assert_eq!(files.as_deref(), Some("/w/target/proptastic"));
    let binary = set(&shared, "NEXTEST_BINARY_ID");
    assert_eq!(binary.as_deref(), Some("bank::transfers"));
    assert!(removed(&shared, "PROPTASTIC_TRIES"));
    assert!(removed(&shared, "PROPTASTIC_EVENTS"));
    let short = variables(&target, Duration::from_millis(5), Some(u64::MAX));
    assert_eq!(set(&short, "PROPTASTIC_BUDGET").as_deref(), Some("100ms"));
    let tries = set(&short, "PROPTASTIC_TRIES");
    assert_eq!(tries.as_deref(), Some("4294967295"));
}

#[test]
fn the_targets_are_dealt_to_the_workers_in_turn_each_with_its_share() {
    let module = module();
    let properties: Vec<Property> = ["a", "b", "c"]
        .iter()
        .map(|path| property(&format!("bank::transfers {path}")))
        .collect();
    let targets: Vec<Target<'_>> = properties.iter().map(|p| target(&module, p)).collect();
    let plan = Plan {
        chosen: Vec::new(),
        budget: Some(Duration::from_secs(4)),
        tries: Some(9),
        workers: 2,
        cover: String::new(),
        live: super::super::live::Style::None,
        tab: false,
    };
    let slots = slots(&plan, &targets, 2);
    let tests: Vec<Vec<&str>> = slots
        .iter()
        .map(|slot| slot.jobs.iter().map(|(job, _)| job.test.as_str()).collect())
        .collect();
    assert_eq!(tests, [vec!["a", "c"], vec!["b"]]);
    assert_eq!(slots[0].share, Some(Duration::from_secs(2)));
    assert_eq!(slots[1].share, Some(Duration::from_secs(4)));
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
    Covered {
        shared: Shared {
            searched: Mutex::new(Searched::default()),
            now: Mutex::new(vec![Now::default(); workers]),
            stop: AtomicBool::new(false),
        },
        started: AtomicBool::new(false),
        not_ready: Mutex::new(None),
    }
}

#[test]
fn not_ready_before_any_search_ends_them_all_and_after_one_is_said() {
    let (module, property) = (module(), property("bank::transfers keeps"));
    let target = target(&module, &property);
    let job = job(&target, 0);
    let slot = Slot {
        index: 0,
        jobs: Vec::new(),
        share: None,
        tries: None,
    };
    let first = covered(1);
    let said = answer(&["NOT-READY", "no", "counters"], &job, &slot, &first);
    assert!(matches!(said, Some(Heard::NotReady(why)) if why == "no counters"));
    assert!(!not_ready(&first, &job, "no counters".into()));
    assert!(!not_ready(&first, &job, "again".into()));
    assert_eq!(take(&first.not_ready).as_deref(), Some("no counters"));
    assert!(first.shared.stop.load(Ordering::Relaxed));

    let later = covered(1);
    let started = ["STARTED", "bank::transfers keeps", "40"];
    assert!(answer(&started, &job, &slot, &later).is_none());
    assert!(later.started.load(Ordering::Relaxed));
    assert!(!not_ready(&later, &job, "no counters".into()));
    assert_eq!(take(&later.not_ready), None);
    let notes = take(&later.shared.searched).notes;
    assert_eq!(notes, ["keeps wasn't searched: no counters"]);
    let progress = ["PROGRESS", "1", "1", "1", "1", "1", "40"];
    assert!(answer(&progress, &job, &slot, &later).is_none());
    let searched = ["SEARCHED", "5", "4", "1", "2", "40"];
    let answered = answer(&searched, &job, &slot, &later);
    assert!(matches!(answered, Some(Heard::Answered)));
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
    assert!(!ended(
        &quiet,
        &target,
        passed.clone(),
        false,
        "shown".into()
    ));
    let searched = take(&quiet.shared.searched);
    assert_eq!(searched.notes.len(), 1);
    assert!(searched.host_failed.is_none());

    let started = covered(1);
    assert!(!ended(&started, &target, passed, true, "shown".into()));
    let searched = take(&started.shared.searched);
    let failed = ("the test binary of keeps failed".to_string(), Vec::new());
    assert_eq!(searched.host_failed, Some(failed));
    assert_eq!(searched.ran, "shown");
    assert!(started.shared.stop.load(Ordering::Relaxed));
}

#[cfg(unix)]
#[test]
fn as_the_wrapper_it_runs_rustc_with_the_flags_and_rustcs_exit() {
    // `sh -c` stands in for rustc: it exits as its script says, whatever words follow.
    let rustc = |script: &str, words: &str| -> Vec<OsString> {
        ["sh", "-c", script]
            .into_iter()
            .chain(words.split_whitespace())
            .map(OsString::from)
            .collect()
    };
    let binary = "--crate-name magic --crate-type bin";
    assert_eq!(wrap(&rustc("exit 0", binary), OsStr::new("")), 0);
    // The flags and the probes' rlib come after the crate's own words: the script sees them.
    let linked = r#"case "$*" in *sancov-module*-Clink-arg=/p.rlib*) exit 3 ;; esac; exit 9"#;
    assert_eq!(wrap(&rustc(linked, binary), OsStr::new("/p.rlib")), 3);
    assert_eq!(wrap(&rustc("kill -9 $$", binary), OsStr::new("")), 1);
    assert_eq!(wrap(&[], OsStr::new("")), 2);
    assert_eq!(wrap(&[OsString::from("/no/such/rustc")], OsStr::new("")), 2);
}
