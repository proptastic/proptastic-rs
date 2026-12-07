//! Decision 65's test kit, in Rust: races written the plain way, each in `races/`, over
//! `proptastic::sync`'s types where the code would take std's. Each race is found the same way
//! twice, in a child process as `cargo test` runs it, and its failure is held against
//! `captures/<case>.txt`, so a change to what it says is a diff a reviewer reads; the code written
//! as it should be passes, over 10 tries, as each try plays up to 1,000 schedules.
//!
//! `BLESS=1 cargo test -p proptastic --test races` writes the captures again from what the races
//! say.
//!
//! Java's kit has cases Rust has no use for: a variable handle's lost update is an atomic's here, a
//! blocking queue's and a park's waits have no shim, and nothing is rewritten, so no class is
//! hidden from a rewriter or loaded twice.

use std::path::{MAIN_SEPARATOR, Path, PathBuf};
use std::process::Command;

/// What the kit's code takes in place of std's, as a user's takes it by `#[cfg(proptastic)]`
/// (`proptastic::sync`'s docs say how). The kit is built without the cfg, so it takes it always.
// The races are `cfg(test)` too, where clippy lets `unwrap` stand as the code's own.
mod sync {
    pub use proptastic::sync::*;
}

#[cfg(test)]
#[path = "races/account.rs"]
mod account;
#[cfg(test)]
#[path = "races/books.rs"]
mod books;
#[cfg(test)]
#[path = "races/counter.rs"]
mod counter;
#[cfg(test)]
#[path = "races/mailbox.rs"]
mod mailbox;
#[cfg(test)]
#[path = "races/pacer.rs"]
mod pacer;
#[cfg(test)]
#[path = "races/poisoned.rs"]
mod poisoned;
#[cfg(test)]
#[path = "races/registry.rs"]
mod registry;
#[cfg(test)]
#[path = "races/setup.rs"]
mod setup;
#[cfg(test)]
#[path = "races/tallies.rs"]
mod tallies;
#[cfg(test)]
#[path = "races/tally.rs"]
mod tally;
#[cfg(test)]
#[path = "races/transfers.rs"]
mod transfers;
#[cfg(test)]
#[path = "races/wallet.rs"]
mod wallet;

/// What would change what a case says, in colour or width, unset for it as `report.rs` does.
const UNSET: [&str; 7] = [
    "COLUMNS",
    "RUST_BACKTRACE",
    "NO_COLOR",
    "FORCE_COLOR",
    "CLICOLOR_FORCE",
    "CARGO_TERM_COLOR",
    "TERM",
];

/// Runs the ignored test `case` alone in a child process, its files in `dir`, with no other
/// `PROPTASTIC_*` setting nor any that colours it, and gives its panic's message.
// `cfg(test)` marks a helper as a test's, where clippy lets `unwrap` stand as its assertion.
#[cfg(test)]
fn failed(case: &str, dir: &Path) -> String {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command.args([case, "--exact", "--ignored", "--test-threads=1"]);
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
        .env("PROPTASTIC_REPLAY", "false");
    let output = command.output().unwrap();
    let printed = String::from_utf8_lossy(&output.stdout).into_owned();
    let after = printed.split_once("panicked at ").unwrap().1;
    let message = after.split_once(":\n").unwrap().1;
    let message = message
        .split_once("\nnote: run with `RUST_BACKTRACE=1`")
        .unwrap()
        .0;
    // The same text on every system: the events' directory as `$DIR/events/`, and the file a
    // panic was in with `/` between its parts, where Windows writes `\`.
    let events = format!("{}{MAIN_SEPARATOR}", dir.join("events").display());
    message
        .replace(&events, "$DIR/events/")
        .replace(poisoned::FILE, &poisoned::FILE.replace('\\', "/"))
}

/// A fresh proptastic directory for `case`'s `run`th run.
#[cfg(test)]
fn scratch(case: &str, run: u32) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "proptastic-races-{case}-{run}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// What the race `case` fails with, the same on a second run, held against its capture, or
/// written to it with `BLESS=1`.
#[cfg(test)]
fn found(case: &str) -> String {
    let name = case.rsplit("::").next().unwrap();
    let runs: Vec<String> = (1..=2)
        .map(|run| {
            let dir = scratch(name, run);
            let message = failed(case, &dir);
            let _ = std::fs::remove_dir_all(&dir);
            message
        })
        .collect();
    assert_eq!(runs[0], runs[1], "a schedule is the same every run");
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/captures")
        .join(format!("{name}.txt"));
    if std::env::var_os("BLESS").is_some() {
        std::fs::write(&file, format!("{}\n", runs[0])).unwrap();
    } else {
        let capture = std::fs::read_to_string(&file).unwrap();
        assert_eq!(runs[0], capture.trim_end_matches('\n'), "{name}");
    }
    runs[0].clone()
}

/// The tests that start a process or wait on the clock: the end-to-end tier.
#[path = "races/e2e.rs"]
mod e2e;
