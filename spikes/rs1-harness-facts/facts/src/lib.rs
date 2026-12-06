//! Probes for RS1. Each test calls [`record`], which appends one line to `$FACTS_DIR/facts.tsv`
//! (a file, as the harness captures what a passing test prints) saying where the test ran: its
//! thread's name, whether stdout and stderr are terminals, the binary, and the environment a
//! library could read its colour and runner from.
//!
//! ```
//! harness_facts::record("doctest_2024", "");
//! ```

use std::cell::Cell;
use std::fs::OpenOptions;
use std::io::{IsTerminal, Write};
use std::panic::{Location, UnwindSafe};
use std::sync::Once;

/// The variables a library might read to name the test, the runner or the colour.
const READ: [&str; 8] = [
    "CARGO_TERM_COLOR",
    "CLICOLOR",
    "CLICOLOR_FORCE",
    "NO_COLOR",
    "TERM",
    "RUST_TEST_THREADS",
    "NEXTEST",
    "CARGO_PKG_NAME",
];

/// Appends one line about the calling thread, labelled, with `extra` at the end.
///
/// ```
/// harness_facts::record("doctest_2024_second", "");
/// ```
pub fn record(label: &str, extra: &str) {
    let Some(dir) = std::env::var_os("FACTS_DIR") else {
        return;
    };
    let scenario = std::env::var("FACTS_SCENARIO").unwrap_or_default();
    let thread = std::thread::current();
    let name = thread.name().unwrap_or("<unnamed>");
    let terminals = format!(
        "out={} err={}",
        std::io::stdout().is_terminal(),
        std::io::stderr().is_terminal()
    );
    let line = format!(
        "{scenario}\t{label}\t{name}\t{terminals}\t{}\t{}\t{extra}\n",
        binary(),
        environment()
    );
    let path = std::path::Path::new(&dir).join("facts.tsv");
    let file = OpenOptions::new().create(true).append(true).open(path);
    if let Ok(mut file) = file {
        let _ = file.write_all(line.as_bytes());
    }
}

fn binary() -> String {
    let exe = std::env::current_exe().ok();
    let name = exe.as_deref().and_then(std::path::Path::file_name);
    name.map_or_else(String::new, |name| name.to_string_lossy().into_owned())
}

fn environment() -> String {
    let mut said: Vec<String> = READ
        .iter()
        .filter_map(|key| {
            std::env::var(key)
                .ok()
                .map(|value| format!("{key}={value}"))
        })
        .collect();
    let nextest = std::env::vars().filter(|(key, _)| key.starts_with("NEXTEST_"));
    said.extend(nextest.map(|(key, value)| format!("{key}={value}")));
    said.join(" ")
}

thread_local! {
    static INSIDE_A_TRY: Cell<bool> = const { Cell::new(false) };
}

static QUIET_HOOK: Once = Once::new();

/// Runs `body`, catching its panic, and says nothing of it: the hook is installed once for the
/// process and stays quiet only on a thread that is inside a try, so a test running beside this
/// one on another thread still has its panic printed.
pub fn quietly<R>(body: impl FnOnce() -> R + UnwindSafe) -> std::thread::Result<R> {
    QUIET_HOOK.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if !INSIDE_A_TRY.with(Cell::get) {
                previous(info);
            }
        }));
    });
    INSIDE_A_TRY.with(|inside| inside.set(true));
    let result = std::panic::catch_unwind(body);
    INSIDE_A_TRY.with(|inside| inside.set(false));
    result
}

/// A property as the library will build one: where it was made, then where it was checked.
pub struct Property {
    made: &'static Location<'static>,
}

/// Starts a property, keeping the caller's place.
#[track_caller]
pub fn property() -> Property {
    Property {
        made: Location::caller(),
    }
}

impl Property {
    /// A setting in the chain, which must pass the caller's place through.
    #[track_caller]
    #[must_use]
    pub fn tries(self, _tries: u32) -> Self {
        self
    }

    /// Checks the property, answering where it was made and where `check` was called.
    #[track_caller]
    pub fn check(
        self,
        body: impl Fn(u32),
    ) -> (&'static Location<'static>, &'static Location<'static>) {
        body(0);
        (self.made, Location::caller())
    }

    /// `check` reached through a generic helper of the library's own.
    #[track_caller]
    pub fn check_through_helper(
        self,
        body: impl Fn(u32),
    ) -> (&'static Location<'static>, &'static Location<'static>) {
        helper(self, body)
    }
}

#[track_caller]
fn helper(
    property: Property,
    body: impl Fn(u32),
) -> (&'static Location<'static>, &'static Location<'static>) {
    property.check(body)
}

/// A check called through a trait, as `Arbitrary` or a step machine might be.
pub trait Checks {
    /// Where the call came from.
    #[track_caller]
    fn checked_at(&self) -> &'static Location<'static>;
}

impl Checks for Property {
    #[track_caller]
    fn checked_at(&self) -> &'static Location<'static> {
        Location::caller()
    }
}

/// Where a place is, as `file:line`.
pub fn place(location: &Location<'_>) -> String {
    format!("{}:{}", location.file(), location.line())
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_unit_test() {
        super::record("unit_test", "");
    }
}
