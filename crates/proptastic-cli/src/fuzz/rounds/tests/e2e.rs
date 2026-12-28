//! Rounds of a fake build, `sh -c` a script that leaves the events a real one would, or doesn't:
//! how each round leaves the search. They start a process, so they're of the end-to-end tier,
//! which the unit tier skips (`cargo xtask tiers`).

use std::path::Path;

use proptastic_files::manifest::At;
use proptastic_hosts::runtime::TestRuntime;
use proptastic_hosts::{Invocation, Whole};

use super::*;

/// A build that runs `script`, `$1` on being the properties it's asked for, and says the
/// properties at `crashed` ended its process.
struct Fake {
    dir: PathBuf,
    script: String,
    crashed: Vec<String>,
}

impl Fake {
    fn runs(&self, args: Vec<String>) -> Invocation {
        Invocation {
            program: ["sh", "-c", &self.script, "build"]
                .map(str::to_string)
                .to_vec(),
            args,
            dir: self.dir.clone(),
            elsewhere: "",
        }
    }
}

impl Host for Fake {
    fn name(&self) -> &'static str {
        "Fake"
    }
    fn registered(&self) -> Vec<Module> {
        Vec::new()
    }
    fn files(&self) -> PathBuf {
        self.dir.clone()
    }
    fn everything(&self, _build: &[String]) -> Invocation {
        self.runs(Vec::new())
    }
    fn only(
        &self,
        chosen: &[(&Module, &Property)],
        _whole: &[Whole],
        _build: &[String],
    ) -> Invocation {
        self.runs(chosen.iter().map(|(_, p)| p.method.clone()).collect())
    }
    fn test_runtime(
        &self,
        _module: &Module,
        _task: Option<&str>,
        _scratch: &Path,
    ) -> Result<TestRuntime, String> {
        Err("rounds ask for no runtime".to_string())
    }
    fn crashed(&self, _since: SystemTime) -> Vec<String> {
        self.crashed.clone()
    }
}

/// How a round went: whether the search is over, the properties left in it, and what it came to.
struct Came {
    over: bool,
    left: Vec<String>,
    searched: Searched,
}

/// A round of `plan`, of `keeps`, at line 1, and `adds`, at line 2, on a build that runs `script`
/// and has the property at line `crashed` crash its process. In `script`, `$PASS` and `$FAIL`
/// before a property's name are its event left where a run leaves it.
fn round(name: &str, plan: &Plan<'_>, script: &str, crashed: Option<u32>) -> Came {
    let dir = std::env::temp_dir().join(format!("proptastic-round-{}-{name}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    let module = Module {
        dir: dir.clone(),
        files: dir.clone(),
        path: String::new(),
    };
    let known = [("keeps", 1), ("adds", 2)].map(|(method, line)| {
        let mut named = property();
        named.property.id = format!("bank::transfers {method}");
        named.property.method = method.to_string();
        named.property.at = Some(At {
            path: "bank.rs".into(),
            line,
        });
        let event = events::file(&dir, &named.id);
        std::fs::create_dir_all(event.parent().unwrap()).unwrap();
        std::fs::write(
            dir.join(format!("{method}.to")),
            event.display().to_string(),
        )
        .unwrap();
        let late = "2999-01-01T00:00:00.000Z";
        let fails = failed(late, &format!(r#","tries":3,"id":"c{method}""#));
        std::fs::write(dir.join(format!("{method}.fail")), fails).unwrap();
        std::fs::write(dir.join(format!("{method}.pass")), passed(late)).unwrap();
        (module.clone(), named)
    });
    let host = Fake {
        dir: dir.clone(),
        script: format!(
            "echo \"$@\" >> ran.txt; leave() {{ cp \"$2.$1\" \"$(cat \"$2.to\")\"; }}; {script}"
        ),
        crashed: crashed
            .map(|line| format!("bank.rs:{line}"))
            .into_iter()
            .collect(),
    };
    let (mut left, mut searched) = (known.iter().collect(), Searched::default());
    let round = Round {
        began: SystemTime::now(),
        time: None,
        seed: 1,
    };
    let over = one_round(
        plan,
        (&host, Path::new("/")),
        round,
        &mut left,
        &mut searched,
    );
    let came = Came {
        over: over.unwrap_or_else(|_| panic!("{name}: the round didn't run")),
        left: left.iter().map(|(_, p)| p.method.clone()).collect(),
        searched,
    };
    std::fs::remove_dir_all(dir).ok();
    came
}

/// A pass's event, started at `started`.
fn passed(started: &str) -> String {
    format!(
        r#"{{"schema":"proptastic.events/v1","edition":"rust","reason":"property-passed","property":"keeps","run":"0123456789abcdef","started":"{started}","tries":5,"discarded":0,"seed":"0x1","corpus":0,"profile":"local","statistics":{{}},"durationMs":1}}"#
    )
}

/// The ids of what `searched` found.
fn finds(searched: &Searched) -> Vec<&str> {
    searched
        .found
        .iter()
        .filter_map(|(_, id)| id.as_deref())
        .collect()
}

#[test]
fn a_clock_before_1970_is_said_and_nothing_runs() {
    let host = Fake {
        dir: PathBuf::from("/no/such/dir"),
        script: String::new(),
        crashed: Vec::new(),
    };
    let round = Round {
        began: std::time::UNIX_EPOCH - Duration::from_secs(1),
        time: None,
        seed: 1,
    };
    let mut searched = Searched::default();
    let said = one_round(
        &plan(None, None),
        (&host, Path::new("/")),
        round,
        &mut Vec::new(),
        &mut searched,
    );
    assert_eq!(
        said.unwrap_err().message,
        "this computer's clock is before 1970."
    );
}

#[test]
fn a_find_ends_a_search_with_no_end_and_under_for_only_its_propertys() {
    let script = "leave fail keeps; leave pass adds; exit 1";
    let watched = round("watched", &plan(None, None), script, None);
    assert!(watched.over);
    assert_eq!(finds(&watched.searched), ["ckeeps"]);
    let timed = round("timed", &plan(Some(HOUR), None), script, None);
    assert!(!timed.over);
    assert_eq!(finds(&timed.searched), ["ckeeps"]);
    assert_eq!(timed.left, ["adds"]);
    assert_eq!(timed.searched.tries, 8);
}

#[test]
fn with_no_end_rounds_that_find_nothing_go_on() {
    let script = "leave pass keeps; leave pass adds";
    let none = round("none", &plan(None, None), script, None);
    assert!(!none.over);
    assert_eq!(none.left, ["keeps", "adds"]);
}

#[test]
fn a_build_that_failed_with_nothing_heard_ends_the_search() {
    let failed = round(
        "failed",
        &plan(Some(HOUR), None),
        "echo no space; exit 1",
        None,
    );
    assert!(failed.over);
    let (what, tail) = failed.searched.host_failed.unwrap();
    assert_eq!(what, "the build failed in a round");
    assert_eq!(tail, ["no space"]);
}

#[test]
fn a_build_that_failed_once_a_property_was_heard_goes_on_with_those_that_werent() {
    for (name, script, left) in [
        (
            "one-passed",
            "leave pass keeps; exit 1",
            vec!["keeps", "adds"],
        ),
        ("one-failed", "leave fail keeps; exit 1", vec!["adds"]),
    ] {
        let came = round(name, &plan(Some(HOUR), None), script, None);
        assert!(!came.over, "{name}");
        assert_eq!(came.searched.host_failed, None, "{name}");
        assert_eq!(came.left, left, "{name}");
    }
}

#[test]
fn a_crash_the_replay_reports_is_a_find_and_not_the_builds_failure() {
    // The first run says nothing; the second, of the test that crashed alone, reports it.
    let script = "[ \"$*\" = keeps ] && leave fail keeps; exit 1";
    let timed = round("crash", &plan(Some(HOUR), None), script, Some(1));
    assert!(!timed.over);
    assert_eq!(timed.searched.host_failed, None);
    assert_eq!(finds(&timed.searched), ["ckeeps"]);
    assert_eq!(timed.left, ["adds"]);
    assert_eq!(timed.searched.notes.len(), 1);
    assert!(timed.searched.notes[0].starts_with("keeps crashed its test's process in a round"));
    // Under --tries alone, the test it kept from running has a round of its own.
    let counted = round("crash-counted", &plan(None, Some(5)), script, Some(1));
    assert!(!counted.over);
    assert_eq!(counted.left, ["adds"]);
}

#[test]
fn a_crash_the_replay_doesnt_report_is_the_builds_failure_and_no_find() {
    let silent = round("no-crash", &plan(Some(HOUR), None), "exit 1", Some(1));
    assert!(silent.over);
    assert!(silent.searched.host_failed.is_some());
    assert_eq!(finds(&silent.searched), [""; 0]);
    assert_eq!(silent.searched.notes, [""; 0]);
}

#[test]
fn under_tries_alone_a_round_is_the_last_unless_a_failure_kept_some_from_running() {
    let counted = plan(None, Some(5));
    let both = "leave pass keeps; leave pass adds";
    let all = round("counted", &counted, both, None);
    assert!(all.over);
    assert_eq!(all.left, [""; 0]);
    // A test that's gone says nothing round after round, so it isn't waited for.
    let gone = round("counted-gone", &counted, "leave pass keeps", None);
    assert!(gone.over);
    let cut = round("counted-cut", &counted, "leave fail keeps; exit 1", None);
    assert!(!cut.over);
    assert_eq!(cut.left, ["adds"]);
}
