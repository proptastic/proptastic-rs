//! A search whose try crashed its test binary (S18): Swift can't catch a trap (S10), so an armed
//! Swift binary whose try traps ends with no `FOUND`. Its running file names the try, marked
//! `crashed`, so fuzz runs the binary once more for that test alone, unarmed, as `run` replays a
//! crash: the library replays the try in child processes, shrinks it there, saves it and writes
//! its event, and the search reports it as its find, saying what killed the binary.

use std::time::SystemTime;

use proptastic_files::events::{self, Event};
use proptastic_hosts::Invocation;
use proptastic_hosts::process::{self, Output, Variable};
use proptastic_hosts::swiftpm;

use crate::fuzz::binaries::Target;

/// A crash the library replayed and reported: its counterexample's id, when it saved one, the
/// tries of the search up to the crash, when its running file said them, and what the runtime said
/// as it trapped.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Replayed {
    pub(super) id: Option<String>,
    pub(super) tries: Option<u64>,
    pub(super) assertion: Option<String>,
}

/// How a binary ended: the signal that killed it, or its exit status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Killed {
    Signal(i32),
    Exit(i32),
    Unknown,
}

/// The crash of `target`'s armed binary, which started its search at `began`, replayed by
/// `invocation` with `variables`: what the library reported, or `None` when no try of its property
/// was marked as crashed since, or the replay reported none, as when the try didn't crash again.
pub(super) fn replayed(
    target: &Target<'_>,
    invocation: &Invocation,
    variables: &[Variable],
    began: SystemTime,
) -> Option<Replayed> {
    replayed_by(target, began, || {
        process::read(invocation, variables, Output::Kept)
    })
}

/// The crash of `target`'s armed binary, which started its search at `began`, as `replay` replays
/// it: what the library reported, or `None` when no try was marked as crashed since, the replay
/// couldn't run, or it reported nothing since.
pub(super) fn replayed_by<T, E>(
    target: &Target<'_>,
    began: SystemTime,
    replay: impl FnOnce() -> Result<T, E>,
) -> Option<Replayed> {
    let at = target.property.at.as_ref()?;
    let place = format!("{}:{}", at.path, at.line);
    if !swiftpm::crashed(&target.module.files, began).contains(&place) {
        return None;
    }
    let since = proptastic_files::time::Instant::from_system(began)?;
    replay().ok()?;
    let event = events::read(&target.module.files, &target.property.id).ok()??;
    match event {
        Event::Failed(failed) if event_since(&failed.stamp, since) => Some(Replayed {
            id: failed.id,
            tries: failed.tries.filter(|tries| *tries > 0),
            assertion: failed.assertion.filter(|said| !said.is_empty()),
        }),
        _ => None,
    }
}

fn event_since(stamp: &events::Stamp, since: proptastic_files::time::Instant) -> bool {
    stamp.started().is_some_and(|started| started >= since)
}

/// The variables the replay runs with: the armed ones, but for the search's own, so the binary
/// runs its property's tries, the crash first, as `run` would.
pub(super) fn unarmed(armed: Vec<Variable>) -> Vec<Variable> {
    let searching = [
        "PROPTASTIC_FUZZ",
        "PROPTASTIC_FUZZ_SEED",
        "PROPTASTIC_FUZZ_COVER",
        "PROPTASTIC_BUDGET",
        "PROPTASTIC_TRIES",
    ];
    armed
        .into_iter()
        .map(|variable| match variable {
            Variable::Set(name, _) if searching.contains(&name.as_str()) => Variable::Removed(name),
            kept => kept,
        })
        .collect()
}

/// What fuzz says of the crash `replayed` of `name`'s binary, `killed` so, at `tries` into its
/// search where that's known: what killed it, on which try, and what the runtime said.
pub(super) fn said(name: &str, killed: Killed, tries: Option<u64>, replayed: &Replayed) -> String {
    let by = match killed {
        Killed::Signal(signal) => format!(" with {}", signal_name(signal)),
        Killed::Exit(status) => format!(" with exit status {status}"),
        Killed::Unknown => String::new(),
    };
    let what = replayed
        .assertion
        .as_deref()
        .map_or_else(String::new, |said| format!(": {said}"));
    let on = tries.map_or_else(
        || " during its search".to_string(),
        |tries| format!(" on try {} of its search", crate::summary::thousands(tries)),
    );
    format!(
        "{name} crashed its test binary{by}{on}{what}. proptastic ran it once more, and the \
         library replayed the crash in child processes."
    )
}

/// A signal's name, as a trap ends a process with one; else its number.
fn signal_name(signal: i32) -> String {
    let name = match signal {
        4 => "SIGILL",
        5 => "SIGTRAP",
        6 => "SIGABRT",
        8 => "SIGFPE",
        9 => "SIGKILL",
        11 => "SIGSEGV",
        _ => return format!("signal {signal}"),
    };
    name.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reported(assertion: Option<&str>) -> Replayed {
        Replayed {
            id: Some("c0123abcd".into()),
            tries: Some(2_400),
            assertion: assertion.map(str::to_string),
        }
    }

    #[test]
    fn a_crash_says_what_killed_the_binary_on_which_try_and_what_the_runtime_said() {
        let said = said(
            "anyBytesReadAsAHeaderOrNone()",
            Killed::Signal(4),
            Some(2_400),
            &reported(Some("Swift/x.swift:9: Fatal error: Division by zero")),
        );
        assert_eq!(
            said,
            "anyBytesReadAsAHeaderOrNone() crashed its test binary with SIGILL on try 2,400 of its \
             search: Swift/x.swift:9: Fatal error: Division by zero. proptastic ran it once more, \
             and the library replayed the crash in child processes."
        );
        let exited = super::said("reads()", Killed::Exit(134), Some(7), &reported(None));
        assert!(exited.starts_with(
            "reads() crashed its test binary with exit status 134 on try 7 of its search. "
        ));
        let unknown = super::said("reads()", Killed::Unknown, None, &reported(None));
        assert!(unknown.starts_with("reads() crashed its test binary during its search. "));
        let other = super::said("reads()", Killed::Signal(31), Some(1), &reported(None));
        assert!(other.contains(" with signal 31 on try 1"));
    }

    #[test]
    fn the_replay_runs_unarmed_with_the_rest_as_it_was() {
        let set = |name: &str| Variable::Set(name.to_string(), "1".to_string());
        let removed = |name: &str| Variable::Removed(name.to_string());
        let armed = vec![
            set("PROPTASTIC_FUZZ"),
            set("PROPTASTIC_FUZZ_SEED"),
            set("PROPTASTIC_FUZZ_COVER"),
            set("PROPTASTIC_BUDGET"),
            removed("PROPTASTIC_TRIES"),
            set("PROPTASTIC_COMMANDS"),
            set("PROPTASTIC_DIR"),
        ];
        assert_eq!(
            unarmed(armed),
            [
                removed("PROPTASTIC_FUZZ"),
                removed("PROPTASTIC_FUZZ_SEED"),
                removed("PROPTASTIC_FUZZ_COVER"),
                removed("PROPTASTIC_BUDGET"),
                removed("PROPTASTIC_TRIES"),
                set("PROPTASTIC_COMMANDS"),
                set("PROPTASTIC_DIR"),
            ]
        );
    }
}
