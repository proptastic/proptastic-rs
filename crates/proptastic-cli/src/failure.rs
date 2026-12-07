//! Why proptastic couldn't do what it was asked, in the family's shape (`tastic_cli::failure`):
//! a code naming the kind of failure, the words a person reads after `proptastic: `, which never
//! show the code, and the command to run last. Under `--format=agent` or `jsonl` it also ends the
//! output as a `run-failed` event (decision 59), with the same words.
//!
//! The codes are a closed list, the contract's `errors`: a code mutastic has means what mutastic's
//! does, and each code has one exit.

use serde_json::{Value, json};
use tastic_cli::failure as family;

use crate::declared::Proptastic;
use tastic_cli::commands::Declaring;

/// The kind of failure, set where the error is raised: rewording a message never moves its code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Code {
    UnknownCommand,
    UnknownOption,
    OptionValue,
    OptionNotTaken,
    NeedsId,
    ExtraWords,
    Environment,
    UnknownId,
    NoDirectory,
    NoProject,
    Disk,
    Other,
    Internal,
    EditionNotReleased,
    NoLibrary,
    WhichEdition,
    UnknownProperty,
    NoPropertyAt,
    UnknownOutcome,
    FixedSeed,
    HostFailed,
    FailedBeforeSearch,
    InputHung,
    NotProposed,
    NotThere,
    PinRefused,
    PinNotCompiling,
    CiRefused,
}

impl Code {
    /// Every code the CLI raises so far, in the contract's order. The rest of the contract's
    /// `errors` come with the commands that raise them.
    pub const ALL: &[Code] = &[
        Code::UnknownCommand,
        Code::UnknownOption,
        Code::OptionValue,
        Code::OptionNotTaken,
        Code::NeedsId,
        Code::ExtraWords,
        Code::Environment,
        Code::UnknownId,
        Code::NoDirectory,
        Code::NoProject,
        Code::Disk,
        Code::Other,
        Code::Internal,
        Code::EditionNotReleased,
        Code::NoLibrary,
        Code::WhichEdition,
        Code::UnknownProperty,
        Code::NoPropertyAt,
        Code::UnknownOutcome,
        Code::FixedSeed,
        Code::HostFailed,
        Code::FailedBeforeSearch,
        Code::InputHung,
        Code::NotProposed,
        Code::NotThere,
        Code::PinRefused,
        Code::PinNotCompiling,
        Code::CiRefused,
    ];

    /// As the event and the errors page write it: `no-project`.
    pub fn name(self) -> &'static str {
        match self {
            Code::UnknownCommand => "unknown-command",
            Code::UnknownOption => "unknown-option",
            Code::OptionValue => "option-value",
            Code::OptionNotTaken => "option-not-taken",
            Code::NeedsId => "needs-id",
            Code::ExtraWords => "extra-words",
            Code::Environment => "environment",
            Code::UnknownId => "unknown-id",
            Code::NoDirectory => "no-directory",
            Code::NoProject => "no-project",
            Code::Disk => "disk",
            Code::Other => "other",
            Code::Internal => "internal",
            Code::EditionNotReleased => "edition-not-released",
            Code::NoLibrary => "no-library",
            Code::WhichEdition => "which-edition",
            Code::UnknownProperty => "unknown-property",
            Code::NoPropertyAt => "no-property-at",
            Code::UnknownOutcome => "unknown-outcome",
            Code::FixedSeed => "fixed-seed",
            Code::HostFailed => "host-failed",
            Code::FailedBeforeSearch => "failed-before-search",
            Code::InputHung => "input-hung",
            Code::NotProposed => "not-proposed",
            Code::NotThere => "not-there",
            Code::PinRefused => "pin-refused",
            Code::PinNotCompiling => "pin-not-compiling",
            Code::CiRefused => "ci-refused",
        }
    }

    /// The status a failure with this code exits with: 4 for proptastic's own bug, 3 for a build
    /// that failed before any property did, 1 for `example`'s refusals that did nothing, 2 for
    /// every other code it raises so far.
    pub fn exit(self) -> u8 {
        match self {
            Code::Internal => 4,
            Code::HostFailed | Code::FailedBeforeSearch | Code::InputHung => 3,
            Code::NotProposed
            | Code::NotThere
            | Code::PinRefused
            | Code::PinNotCompiling
            | Code::CiRefused => 1,
            _ => 2,
        }
    }

    /// The failure this code names, in `message`'s words.
    pub fn with(self, message: impl Into<String>) -> Failure {
        Failure {
            code: self,
            message: message.into(),
        }
    }
}

/// Why proptastic couldn't run: the kind of failure, and what a person reads after `proptastic: `.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failure {
    pub code: Code,
    pub message: String,
}

/// A failure the family's command line raised, by its code, with its correction made in `args`,
/// the line as typed: `both-editions` is proptastic's `which-edition`.
pub fn from_family(raised: family::Failure, args: &[String]) -> Failure {
    let code = match raised.code {
        family::UNKNOWN_COMMAND => Code::UnknownCommand,
        family::UNKNOWN_OPTION => Code::UnknownOption,
        family::OPTION_VALUE => Code::OptionValue,
        family::OPTION_NOT_TAKEN => Code::OptionNotTaken,
        family::BOTH_EDITIONS => Code::WhichEdition,
        _ => Code::Other,
    };
    let corrected = raised.corrected(Proptastic::TOOL, args);
    code.with(corrected.message)
}

impl Failure {
    /// The error as stderr has it: `proptastic: `, the message, and a final newline.
    pub fn rendered(&self) -> String {
        format!("{}: {}\n", Proptastic::TOOL, self.message)
    }

    /// The `run-failed` event, the last line of the output under `--format=agent` or `jsonl`:
    /// the code, the first line, each command the error ends in with whether it runs as it is,
    /// the exit and the whole error. `edition` is the one that reads the project, once routed.
    pub fn event(&self, edition: Option<&str>) -> Value {
        let help: Vec<Value> = family::help_among(
            &self.message,
            &[
                "proptastic ",
                "./gradlew ",
                "gradle ",
                "./mvnw ",
                "mvn ",
                "cargo ",
            ],
        )
        .into_iter()
        .map(|command| {
            json!({
                "command": command,
                "applicability": family::applicability(&command, &self.message),
            })
        })
        .collect();
        let mut event = json!({
            "schema": "proptastic.events/v1",
            "reason": "run-failed",
            "code": self.code.name(),
            "message": self.message.lines().next().unwrap_or_default(),
            "help": help,
            "exitCode": self.code.exit(),
            "rendered": self.rendered(),
        });
        if let (Some(edition), Some(fields)) = (edition, event.as_object_mut()) {
            fields.insert("edition".to_string(), edition.into());
        }
        event
    }
}

/// A panic said as a bug in proptastic, with what it said, where, and where to report it.
pub fn internal(panic: &std::panic::PanicHookInfo<'_>) -> Failure {
    let (said, place) = family::panicked(panic);
    Code::Internal.with(family::internal_message(
        Proptastic::TOOL,
        &said,
        &place,
        "https://github.com/proptastic/proptastic-rs/issues",
    ))
}

/// Says each panic from here on as a bug in proptastic, on stderr, and exits with its status, 4.
pub fn panics_said_as_bugs() {
    std::panic::set_hook(Box::new(|panic| {
        std::process::exit(said_as_bug(panic, &mut std::io::stderr()));
    }));
}

/// Writes `panic` to `out` as a bug in proptastic: the status the command exits with.
fn said_as_bug(panic: &std::panic::PanicHookInfo<'_>, out: &mut dyn std::io::Write) -> i32 {
    let bug = internal(panic);
    let _ = out.write_all(bug.rendered().as_bytes());
    i32::from(bug.code.exit())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Set in the process [`a_panic_is_said_as_a_bug_and_exits_4`] starts, to panic in it.
    const PANICKING: &str = "PROPTASTIC_CLI_TEST_PANICS";

    #[test]
    fn a_panic_is_said_as_a_bug_and_exits_4() {
        if std::env::var_os(PANICKING).is_some() {
            panics_said_as_bugs();
            panic!("a bug of proptastic's");
        }
        // In a process of its own, as the hook ends the process that panicked.
        let test = "failure::tests::a_panic_is_said_as_a_bug_and_exits_4";
        let ran = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", test, "--nocapture", "--test-threads=1"])
            .env(PANICKING, "1")
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&ran.stderr);
        assert_eq!(ran.status.code(), Some(4), "{stderr}");
        assert!(stderr.contains("a bug of proptastic's"), "{stderr}");
        assert!(
            stderr.contains("https://github.com/proptastic/proptastic-rs/issues"),
            "{stderr}"
        );
    }

    #[test]
    fn a_panic_said_as_a_bug_is_written_in_full_with_its_status() {
        // The hook this thread's panic goes through, put back as it was once it's caught.
        let written = std::sync::Arc::new(std::sync::Mutex::new((Vec::new(), 0)));
        let into = std::sync::Arc::clone(&written);
        let before = std::panic::take_hook();
        let this = std::thread::current().id();
        std::panic::set_hook(Box::new(move |panic| {
            if std::thread::current().id() == this {
                let mut written = into.lock().unwrap();
                let (out, status) = &mut *written;
                *status = said_as_bug(panic, out);
            }
        }));
        let caught = std::panic::catch_unwind(|| panic!("a bug of proptastic's"));
        drop(std::panic::take_hook());
        std::panic::set_hook(before);
        assert!(caught.is_err());
        let (out, status) = &*written.lock().unwrap();
        let said = String::from_utf8_lossy(out);
        assert_eq!(*status, 4);
        assert!(said.starts_with("proptastic: "), "{said}");
        assert!(said.contains("a bug of proptastic's"), "{said}");
    }

    #[test]
    fn each_code_has_a_name_of_its_own() {
        let mut names: Vec<&str> = Code::ALL.iter().map(|code| code.name()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), Code::ALL.len());
    }

    #[test]
    fn each_code_the_family_raises_is_proptastics() {
        for name in family::RAISED {
            let raised = family::Failure::new(name, "x");
            let code = from_family(raised, &[]).code;
            assert_ne!(code, Code::Other, "{name}");
        }
        let both = from_family(family::Failure::new(family::BOTH_EDITIONS, "x"), &[]);
        assert_eq!(both.code, Code::WhichEdition);
        let unknown = from_family(family::Failure::new("no-such-code", "x"), &[]);
        assert_eq!(unknown.code, Code::Other);
    }

    #[test]
    fn the_event_carries_the_words_stderr_has() {
        let failure = Code::UnknownCommand
            .with("proptastic has no command rnu. There's one called run.\n  proptastic run");
        let event = failure.event(None);
        assert_eq!(event["code"], "unknown-command");
        assert_eq!(
            event["message"],
            "proptastic has no command rnu. There's one called run."
        );
        assert_eq!(event["exitCode"], 2);
        assert_eq!(event["rendered"], failure.rendered());
        assert_eq!(
            event["help"],
            json!([{"command": "proptastic run", "applicability": "maybe"}])
        );
        assert!(event.get("edition").is_none());
        assert_eq!(failure.event(Some("java"))["edition"], "java");
    }

    #[test]
    fn only_a_bug_in_proptastic_exits_4_a_failed_build_3_and_a_refusal_1() {
        for code in Code::ALL {
            let exit = match code {
                Code::Internal => 4,
                Code::HostFailed | Code::FailedBeforeSearch | Code::InputHung => 3,
                Code::NotProposed
                | Code::NotThere
                | Code::PinRefused
                | Code::PinNotCompiling
                | Code::CiRefused => 1,
                _ => 2,
            };
            assert_eq!(code.exit(), exit, "{}", code.name());
        }
    }
}
