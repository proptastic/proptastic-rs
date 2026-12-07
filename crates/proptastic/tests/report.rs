//! What a failure says, word for word, held against Java's layout (decisions 13 to 15, 19 to 21,
//! 30, 31 and 35, R6): each case in `report/cases.rs` fails in a child process, as `cargo test` runs it, and its
//! panic message is compared with `tests/goldens/<case>.txt`, so a change to the report is a diff
//! a reviewer reads. The cases in `report/counted.rs` do the same for what `classify`, `require`
//! and the health checks say (decisions 23, 45, 46 and 107), on a failure and on a pass, and those
//! in `report/explored.rs` for what `.exhaustively()` and the explain phase say (decisions 47 and
//! 60), and those in `report/threads.rs` for what steps on threads say (decisions 39, 40 and 109), and those in
//! `report/follows.rs` for what following a model says (decisions 33, 37 and 77), and those in
//! `report/named.rs` for draws named by `#[proptastic::property]` and `.named(…)` (E8, decision
//! 141). The proptastic
//! directory, a fresh one in the system's temporary directory, reads `$DIR` there.
//!
//! `BLESS=1 cargo test -p proptastic --test report` writes the goldens again from what the cases
//! print.

use std::path::{MAIN_SEPARATOR, Path, PathBuf};
use std::process::Command;

#[path = "report/asynchronous.rs"]
mod asynchronous;

#[path = "report/cases.rs"]
mod cases;

#[path = "report/counted.rs"]
mod counted;

#[path = "report/explored.rs"]
mod explored;

#[cfg(unix)]
#[path = "report/follows.rs"]
mod follows;

#[path = "report/foreign.rs"]
mod foreign;

#[path = "report/named.rs"]
mod named;

#[path = "report/rerun.rs"]
mod rerun;

#[path = "report/stateful.rs"]
mod stateful;

#[path = "report/threads.rs"]
mod threads;

/// The variables that would change what a case prints, beyond its own: the settings, the width,
/// backtraces, colour, and nextest's, which change the rerun line's host.
const UNSET: [&str; 7] = [
    "COLUMNS",
    "RUST_BACKTRACE",
    "NO_COLOR",
    "FORCE_COLOR",
    "CLICOLOR_FORCE",
    "CARGO_TERM_COLOR",
    "TERM",
];

/// The test binary itself, to run the ignored test `case` alone in a child process, its files in
/// `dir`, under `variables` and none of the others that change what it prints. It's run as cargo
/// runs it, so the rerun line is cargo's however the tests are run.
#[cfg(test)]
fn case_alone(case: &str, dir: &Path, variables: &[(&str, &str)]) -> Command {
    let mut command = this_binary(dir, variables);
    command.args([case, "--exact", "--ignored", "--test-threads=1"]);
    command
}

/// The test binary itself, its files in `dir`, under `variables` and none of the others that
/// change what a case prints.
#[cfg(test)]
fn this_binary(dir: &Path, variables: &[(&str, &str)]) -> Command {
    let mut command = Command::new(std::env::current_exe().unwrap());
    for (key, _) in std::env::vars_os() {
        let key = key.to_string_lossy().into_owned();
        if key.starts_with("PROPTASTIC_") || key.starts_with("NEXTEST") || UNSET.contains(&&*key) {
            command.env_remove(key);
        }
    }
    command
        .env("CARGO_PKG_NAME", env!("CARGO_PKG_NAME"))
        .env("PROPTASTIC_DIR", dir)
        .env("PROPTASTIC_CORPUS", "off")
        .env("PROPTASTIC_REPLAY", "false")
        .envs(variables.iter().copied());
    command
}

/// Runs the ignored test `case` alone in a child process, its files in `dir`, under `variables`
/// and none of the others that change what it prints, and gives its panic's message.
// `cfg(test)` marks a helper as a test's, where clippy lets `unwrap` stand as its assertion.
#[cfg(test)]
fn failed(case: &str, dir: &Path, variables: &[(&str, &str)]) -> String {
    let output = case_alone(case, dir, variables).output().unwrap();
    message_of(&String::from_utf8_lossy(&output.stdout), dir)
}

/// The panic's message in what a test binary `printed`, its files in `dir`.
#[cfg(test)]
fn message_of(printed: &str, dir: &Path) -> String {
    let after = printed.split_once("panicked at ").unwrap().1;
    let message = after.split_once(":\n").unwrap().1;
    let message = message
        .split_once("\nnote: run with `RUST_BACKTRACE=1`")
        .unwrap()
        .0;
    // The same text on every system: the events' directory as `$DIR/events/`, and the cases'
    // file with `/` between its parts, where Windows writes `\`.
    let events = format!("{}{MAIN_SEPARATOR}", dir.join("events").display());
    message
        .replace(&events, "$DIR/events/")
        .replace(asynchronous::FILE, &asynchronous::FILE.replace('\\', "/"))
        .replace(cases::FILE, &cases::FILE.replace('\\', "/"))
        .replace(counted::FILE, &counted::FILE.replace('\\', "/"))
        .replace(explored::FILE, &explored::FILE.replace('\\', "/"))
        .replace(foreign::FILE, &foreign::FILE.replace('\\', "/"))
        .replace(named::FILE, &named::FILE.replace('\\', "/"))
        .replace(rerun::FILE, &rerun::FILE.replace('\\', "/"))
        .replace(stateful::FILE, &stateful::FILE.replace('\\', "/"))
        .replace(threads::FILE, &threads::FILE.replace('\\', "/"))
}

/// Runs the ignored test `case`, which passes, alone in a child process, with its files in `dir`
/// and its output not captured, under `variables`: what it printed of its own to stdout and to
/// stderr.
#[cfg(test)]
fn printed(case: &str, dir: &Path, variables: &[(&str, &str)]) -> (String, String) {
    let output = case_alone(case, dir, variables)
        .arg("--nocapture")
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    // libtest says the test's name before its output, and `ok` after.
    let name = format!("test {case} ... ");
    let after = stdout.split_once(&name).unwrap().1;
    let own = after.split_once("ok\n").unwrap().0;
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    (own.to_string(), stderr)
}

/// A fresh proptastic directory for `case`.
#[cfg(test)]
fn scratch(case: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("proptastic-report-{case}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// Holds what `case` prints under `variables` against its golden, or writes it with `BLESS=1`.
#[cfg(test)]
fn golden(case: &str, variables: &[(&str, &str)]) {
    let name = case.rsplit("::").next().unwrap();
    let dir = scratch(name);
    let message = failed(case, &dir, variables);
    held(name, &message);
    let _ = std::fs::remove_dir_all(&dir);
}

/// `message` held against `case`'s golden, or written to it with `BLESS=1`.
#[cfg(test)]
fn held(case: &str, message: &str) {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/goldens")
        .join(format!("{case}.txt"));
    if std::env::var_os("BLESS").is_some() {
        std::fs::write(&file, format!("{message}\n")).unwrap();
        return;
    }
    let golden = std::fs::read_to_string(&file).unwrap();
    assert_eq!(message, golden.trim_end_matches('\n'), "{case}");
}

/// Holds what the passing `case` prints to stdout under `variables` against its golden, or writes
/// it with `BLESS=1`; and gives what it printed to stderr.
#[cfg(test)]
fn printed_golden(case: &str, golden: &str, variables: &[(&str, &str)]) -> String {
    let dir = scratch(golden);
    let (stdout, stderr) = printed(case, &dir, variables);
    held(golden, stdout.trim_end_matches('\n'));
    let _ = std::fs::remove_dir_all(&dir);
    stderr
}

/// `text` without its colour.
#[cfg(test)]
fn strip(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('\u{1b}') {
        out.push_str(before);
        rest = after.split_once('m').unwrap().1;
    }
    out + rest
}

/// What the property in `module` says from seed 0x5eed, the module's name as `returning`, and
/// without the line naming the file its event is saved in, whose name is keyed on the test's path.
#[cfg(test)]
fn as_returning(module: &str) -> String {
    let dir = scratch(module);
    let case = format!("asynchronous::{module}::totals");
    let message = failed(&case, &dir, &[("PROPTASTIC_SEED", "0x5eed")]);
    let _ = std::fs::remove_dir_all(&dir);
    let lines = message.lines().filter(|line| !line.contains("saved:"));
    lines
        .collect::<Vec<_>>()
        .join("\n")
        .replace(&case, "asynchronous::returning::totals")
}

/// What the stateful test in `module` of `stepping` says from seed 0x5eed, the module's name as
/// `returning`, and without the lines naming the file its event is saved in, whose name is keyed
/// on the test's path.
#[cfg(test)]
fn steps_as_returning(module: &str) -> String {
    let dir = scratch(&format!("stepping-{module}"));
    let case = format!("asynchronous::stepping::{module}::ledger");
    let message = failed(&case, &dir, &[("PROPTASTIC_SEED", "0x5eed")]);
    let _ = std::fs::remove_dir_all(&dir);
    // Laid out in a column, the file is on the line under `saved:`.
    let lines = message
        .lines()
        .filter(|line| !line.contains("saved:") && !line.contains("$DIR/events/"));
    lines
        .collect::<Vec<_>>()
        .join("\n")
        .replace(&case, "asynchronous::stepping::returning::ledger")
}

/// The events' files a run in `dir` wrote, as JSON.
#[cfg(test)]
fn events(dir: &Path) -> Vec<serde_json::Value> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir.join("events"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    files.sort();
    files
        .iter()
        .map(|file| serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap())
        .collect()
}

/// What a named case says and the event it wrote: the event's counterexample, by name.
#[cfg(test)]
fn named_case(case: &str) -> (String, serde_json::Value) {
    let name = case.rsplit("::").next().unwrap();
    let dir = scratch(name);
    let message = failed(case, &dir, &[]);
    held(name, &message);
    let event = events(&dir).pop().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    (message, event)
}

/// The tests that start a process or wait on the clock: the end-to-end tier.
#[path = "report/e2e.rs"]
mod e2e;
