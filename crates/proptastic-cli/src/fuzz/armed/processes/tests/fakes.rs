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
        armed: vec!["--nocapture".into()],
        runner: binaries::as_cargo_runs(Path::new("/w/bank"), "bank::transfers").to_vec(),
    }
}

fn slot(share: Option<Duration>, timing: Timing) -> Slot<'static> {
    Slot {
        index: 0,
        jobs: Vec::new(),
        share,
        tries: None,
        once: share.is_some(),
        seeds: Mutex::new(Stream::of(0x5eed, 0)),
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
        &variables(&target, Some(Duration::from_secs(2)), None, 0x5eed),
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
        Some(share),
    )
}

const SEARCHED: &str = "printf 'running 1 test\\nSTARTED\\tx\\t40\\nPROGRESS\\t5\\t4\\t1\\t3\\t2\\t40\\n\
                        SEARCHED\\t9\\t8\\t2\\t3\\t40\\n'";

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

fn plan(workers: usize, budget: Option<Duration>) -> Plan<'static> {
    Plan {
        chosen: Vec::new(),
        budget,
        tries: None,
        workers,
        seed: 0x5eed,
        cover: "bank".to_string(),
        live: crate::fuzz::live::Style::None,
        tab: false,
    }
}

#[test]
fn the_first_line_says_the_crates_and_the_workers() {
    assert_eq!(
        said_first(&plan(1, None), 1, false),
        "fuzz: coverage-guided, counting branches in bank: 1 worker, a test binary built with \
         coverage counters · seed 0x5eed"
    );
    assert!(
        said_first(&plan(2, None), 2, false).ends_with(
            ": 2 workers, each a test binary built with coverage counters · seed 0x5eed"
        )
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

/// A binary that says what it was armed with in `log`, then searches as many tries as the last
/// three hex digits of its seed say, plus one: a search the seed decides, as the library's is.
fn seeded(log: &Path) -> String {
    format!(
        "s=${{PROPTASTIC_FUZZ_SEED#0x}}; t=$((0x$(printf %s \"$s\" | tail -c 3) + 1)); \
         echo \"$PROPTASTIC_FUZZ $PROPTASTIC_FUZZ_SEED ${{PROPTASTIC_BUDGET:-untimed}} \
         $PROPTASTIC_TRIES\" >> '{}'; \
         printf 'STARTED\\tx\\t40\\nSEARCHED\\t%d\\t%d\\t1\\t3\\t40\\n' $t $t",
        log.display()
    )
}

/// `plan`'s search of three properties, each a [`seeded`] binary: the tries it counted, and what
/// each binary was armed with, in order.
fn searched_seeded(plan: &Plan<'_>, log: &Path) -> (u64, Vec<String>) {
    std::fs::remove_file(log).ok();
    let module = module();
    let properties = ["a", "b", "c"].map(|path| property(&format!("bank::transfers {path}")));
    let script = seeded(log);
    let targets: Vec<Target<'_>> = properties
        .iter()
        .map(|property| scripted(&module, property, &script))
        .collect();
    let Guided::Searched(searched) =
        searching(plan, &targets, Searched::default(), &talk(), quiet())
    else {
        panic!("rounds")
    };
    let mut armed: Vec<String> = std::fs::read_to_string(log)
        .unwrap()
        .lines()
        .map(str::to_string)
        .collect();
    armed.sort();
    (searched.tries, armed)
}

/// The tests that start a process or wait on the clock: the end-to-end tier.
#[path = "fakes/e2e.rs"]
mod e2e;
