//! How long the library takes to run a property: the scenarios every edition of proptastic times
//! under the same names, each run in a process of its own. `just bench` runs it.
//!
//! `first` is a process's first check, as a test run alone pays it; `after` is the median of the
//! checks after it, as each further property in the same test binary pays it. Both are at each
//! property's own number of tries, or at `PROPTASTIC_TRIES`.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

mod scenarios;

use scenarios::{SCENARIOS, Scenario};

/// How long a scenario is timed for, once its first check has run.
const TIMED: Duration = Duration::from_millis(1_000);

/// The fewest checks timed after the first, however long one takes.
const FEWEST: usize = 5;

fn main() {
    let asked: Vec<String> = std::env::args().skip(1).collect();
    if let [one, name] = asked.as_slice()
        && one == "--one"
    {
        return time(name);
    }
    let slow = asked.iter().any(|word| word == "--slow");
    let named = |scenario: &Scenario| {
        let mut names = asked.iter().filter(|word| *word != "--slow").peekable();
        names.peek().is_none() || names.any(|name| scenario.name.contains(name.as_str()))
    };
    println!("{:<16} {:>12} {:>12}", "scenario", "first ms", "after ms");
    for scenario in SCENARIOS.iter().filter(|scenario| slow || !scenario.slow) {
        if named(scenario) {
            alone(scenario.name);
        }
    }
}

/// Times the scenario called `name` in a process of its own, writing its files to a directory of
/// its own, and prints its line. What the properties print as they pass is dropped.
fn alone(name: &str) {
    let files = std::env::temp_dir().join(format!("proptastic-bench-{}", std::process::id()));
    let ran = std::env::current_exe().and_then(|bench| {
        Command::new(bench)
            .args(["--one", name])
            .env("PROPTASTIC_DIR", &files)
            .env("PROPTASTIC_CORPUS", files.join("corpus"))
            .stderr(Stdio::inherit())
            .output()
    });
    let _ = std::fs::remove_dir_all(&files);
    let printed = ran
        .ok()
        .filter(|ran| ran.status.success())
        .map(|ran| String::from_utf8_lossy(&ran.stdout).into_owned());
    let Some(line) = printed.as_deref().and_then(|all| all.lines().last()) else {
        eprintln!("bench: {name} couldn't be timed");
        std::process::exit(1);
    };
    println!("{line}");
}

/// Prints the line of the scenario called `name`, timed here.
fn time(name: &str) {
    let Some(scenario) = SCENARIOS.iter().find(|scenario| scenario.name == name) else {
        eprintln!("bench: no scenario is called {name}");
        std::process::exit(2);
    };
    // A failure's report is timed as it's written, but not shown.
    std::panic::set_hook(Box::new(|_| ()));
    let first = once(scenario);
    let started = Instant::now();
    let mut after = Vec::new();
    while !scenario.slow && (after.len() < FEWEST || started.elapsed() < TIMED) {
        after.push(once(scenario));
    }
    after.sort();
    let median = after.get(after.len() / 2).copied().unwrap_or(first);
    println!("{name:<16} {:>12.3} {:>12.3}", ms(first), ms(median));
}

fn ms(took: Duration) -> f64 {
    took.as_secs_f64() * 1_000.0
}

/// How long one check of `scenario` takes, which must end as the scenario says: a benchmark of a
/// property that stopped failing, or started to, times something else. What it saved is deleted
/// after, so the next check finds the failure again rather than replaying it.
fn once(scenario: &Scenario) -> Duration {
    let started = Instant::now();
    let ended = catch_unwind(AssertUnwindSafe(scenario.check));
    let took = started.elapsed();
    if ended.is_err() != scenario.fails {
        eprintln!("bench: {} didn't end as it should", scenario.name);
        std::process::exit(1);
    }
    if let Some(files) = std::env::var_os("PROPTASTIC_DIR") {
        let _ = std::fs::remove_dir_all(Path::new(&files).join("counterexamples"));
    }
    took
}
