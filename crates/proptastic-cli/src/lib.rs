//! proptastic's command line. A Java team already runs its properties with `./gradlew test` or
//! `mvn test`; the CLI does the three jobs left to the person: making the settings reach the
//! tests, searching for longer with Ctrl-C handled, and pinning a counterexample as an
//! `.example(…)` when a person says so.
//!
//! Its front door: the six commands declared ([`declared`]), the line read as they say
//! ([`line`]), the project found and routed to its edition ([`project`]), and every error in the
//! family's words, with a `run-failed` event under the agent and jsonl formats ([`failure`]).
//! `run` runs a Gradle, Maven, cargo or Swift build's properties ([`run`]), the ones it chose
//! ([`select`]), and summarises them ([`summary`]); `explain` says what a run knows of each
//! ([`explain`]); `corpus` keeps their inputs ([`corpus`]); `example` pins a counterexample
//! ([`example`]); `fuzz` searches for longer ([`fuzz`]); `doctor` says what's wrong with how a
//! project uses proptastic ([`doctor`]).
#![expect(
    clippy::missing_errors_doc,
    reason = "published nowhere, so no reader looks for `# Errors` on docs.rs: \
              its errors are the CLI's, each said in the family's words where it's made"
)]
#![expect(
    missing_docs,
    reason = "the command's own library, published nowhere: how its binary and its tests share \
              code, not an API anyone builds on, so its items say what they are where it helps"
)]

use std::collections::BTreeMap;
use std::path::PathBuf;

use tastic_cli::commands::Declaring;

pub mod corpus;
pub mod declared;
pub mod doctor;
pub mod example;
pub mod explain;
pub mod failure;
pub mod formats;
pub mod fuzz;
pub mod how_sure;
pub mod incomplete;
pub mod line;
pub mod names;
pub mod overridden;
pub mod project;
pub mod reports;
pub mod run;
pub mod select;
pub mod summary;

// The `.proptastic/` folder and its `.gitignore`, in the crate the library writes through too.
pub use proptastic_files::folder;

pub use declared::Proptastic;
use failure::{Code, Failure};
use line::{Asked, Line};

/// What the command prints, and the status it exits with.
#[derive(Debug, PartialEq, Eq)]
pub struct Answer {
    pub stdout: String,
    pub stderr: String,
    pub exit: u8,
}

/// The environment a command reads, apart from the line: its variables, where it was typed, and
/// whether its answer goes to a terminal.
#[derive(Debug, Default)]
pub struct Environment {
    variables: BTreeMap<String, String>,
    /// The directory it was typed in, from which a command it prints is written.
    pub cwd: PathBuf,
    /// Whether stdout is a terminal.
    pub terminal: bool,
}

impl Environment {
    /// The process's own.
    pub fn of_process() -> Environment {
        use std::io::IsTerminal as _;
        Environment {
            variables: std::env::vars().collect(),
            cwd: std::env::current_dir().unwrap_or_default(),
            terminal: std::io::stdout().is_terminal(),
        }
    }

    /// Just these, for a test, typed in the process's directory, not at a terminal.
    pub fn with(variables: &[(&str, &str)]) -> Environment {
        Environment {
            variables: variables
                .iter()
                .map(|(name, value)| ((*name).to_string(), (*value).to_string()))
                .collect(),
            cwd: std::env::current_dir().unwrap_or_default(),
            terminal: false,
        }
    }

    /// The variable `name`, when it's set and not empty.
    pub fn get(&self, name: &str) -> Option<&str> {
        self.variables
            .get(name)
            .map(String::as_str)
            .filter(|value| !value.is_empty())
    }
}

/// The formats an answer takes, as `--format` and `PROPTASTIC_FORMAT` name them.
const FORMATS: &[&str] = &["full", "concise", "agent", "jsonl"];

/// The answer to `args`, the words after `proptastic`: the help, on stdout when it's asked for and
/// on stderr with nothing to do, as the family's tools give it; the version; or a command, read,
/// routed to its project, and answered.
pub fn answer(args: &[String], environment: &Environment) -> Answer {
    if args.is_empty() {
        return Answer {
            stdout: String::new(),
            stderr: line::general(),
            exit: 2,
        };
    }
    let asked = match line::read(args) {
        Ok(asked) => asked,
        Err(failure) => return failed(&failure, args, environment, None),
    };
    match asked {
        Asked::Help(text) => Answer {
            stdout: text,
            stderr: String::new(),
            exit: 0,
        },
        Asked::Version => Answer {
            stdout: format!("{} {}\n", Proptastic::TOOL, env!("CARGO_PKG_VERSION")),
            stderr: String::new(),
            exit: 0,
        },
        Asked::Command(line) => match command(&line, args, environment) {
            Ok(answer) => answer,
            Err((failure, edition)) => failed(&failure, args, environment, edition),
        },
    }
}

/// A command read: its environment checked, its words put in place, its project found, then its
/// work, which the slices after this one bring. The edition, once known, goes with a failure.
fn command(
    line: &Line,
    args: &[String],
    environment: &Environment,
) -> Result<Answer, (Failure, Option<&'static str>)> {
    checked(line, environment).map_err(|failure| (failure, None))?;
    let words = project::words(line).map_err(|failure| (failure, None))?;
    let project = routed(line, &words, args, environment)?;
    let edition = Some(project.edition());
    answered(line, &words, &project, args, environment).map_err(|failure| (failure, edition))
}

/// `line`'s own work in `project`, its answer in the format and the colour asked for.
fn answered(
    line: &Line,
    words: &project::Words,
    project: &project::Project,
    args: &[String],
    environment: &Environment,
) -> Result<Answer, Failure> {
    let format = format_asked(args, environment).unwrap_or(if environment.terminal {
        "full"
    } else {
        "concise"
    });
    let color = colored(line, environment) && !matches!(format, "agent" | "jsonl");
    match line.command.name {
        "run" => run::run(&run::Asked {
            line,
            words,
            environment,
            args,
            said: run::Said::asked(format, color, line),
            project,
        }),
        "explain" => explain::explain(
            &explain::Asked {
                line,
                words,
                project,
                environment,
                args,
            },
            explain::Said { format, color },
        ),
        "example" => example::example(&example::Asked {
            line,
            words,
            project,
            environment,
            color,
        }),
        "corpus" => corpus::corpus(&corpus::Asked {
            line,
            words,
            project,
            environment,
            args,
            color,
        }),
        "doctor" => doctor::doctor(&doctor::Asked {
            words,
            project,
            environment,
            format,
            color,
        }),
        "fuzz" => fuzz::fuzz(&fuzz::Asked {
            line,
            words,
            project,
            environment,
            args,
            said: fuzz::Said { format, color },
        }),
        _ => Err(Code::Internal.with(format!(
            "proptastic has no work for {}, though it reads it as a command.",
            line.command.name
        ))),
    }
}

/// The project `words` name, routed by its build files, or by `--host`'s: a Rust project is run
/// on cargo by every command, and its tests by nextest where it's installed, unless `--host`
/// says otherwise.
fn routed(
    line: &Line,
    words: &project::Words,
    args: &[String],
    environment: &Environment,
) -> Result<project::Project, (Failure, Option<&'static str>)> {
    let edition = line.value("edition");
    let host = line.value("host");
    let path = environment.get("PATH");
    let mut project =
        project::find(&words.dir, edition, host, args, path).map_err(|failure| (failure, None))?;
    project.nextest = project::on_nextest(&project, host, nextest_installed(environment), args)
        .map_err(|failure| (failure, Some(project.edition())))?;
    Ok(project)
}

/// Whether `cargo nextest` runs, by `environment`'s PATH, CARGO_HOME and HOME.
fn nextest_installed(environment: &Environment) -> bool {
    proptastic_hosts::cargo::nextest::installed(
        environment.get("PATH"),
        environment.get("CARGO_HOME"),
        environment.get("HOME"),
    )
}

/// Whether proptastic's own answer is in colour (decision 22): as `--color` or `PROPTASTIC_COLOR`
/// says, else `auto`: never with `NO_COLOR`, a `dumb` terminal, an agent reading
/// (`PROPTASTIC_AGENT`) or a mutant's run (`PROPTASTIC_MUTANT`); else with `FORCE_COLOR`, unless
/// it's `0` or `false`, or on a terminal.
fn colored(line: &Line, environment: &Environment) -> bool {
    let asked = line
        .value("color")
        .or_else(|| environment.get("PROPTASTIC_COLOR"));
    match asked {
        Some("always") => true,
        Some("never") => false,
        _ => {
            let agent = environment
                .get("PROPTASTIC_AGENT")
                .is_some_and(|value| matches!(value, "1" | "true" | "on"));
            let off = environment.get("NO_COLOR").is_some()
                || environment.get("TERM") == Some("dumb")
                || agent
                || environment.get("PROPTASTIC_MUTANT").is_some();
            let forced = environment
                .get("FORCE_COLOR")
                .is_some_and(|value| !matches!(value, "0" | "false"));
            !off && (forced || environment.terminal)
        }
    }
}

/// The variables `line`'s command reads, checked before anything runs: a value proptastic can't
/// use is said, with what it takes.
fn checked(line: &Line, environment: &Environment) -> Result<(), Failure> {
    // A variable stands in for its option only when the option isn't given.
    let mut read = Vec::new();
    if line.value("format").is_none() {
        read.push(("PROPTASTIC_FORMAT", FORMATS));
    }
    if line.value("color").is_none() {
        read.push(("PROPTASTIC_COLOR", &["auto", "always", "never"]));
    }
    if line.command.name == "fuzz" && line.value("progress").is_none() {
        read.push(("PROPTASTIC_PROGRESS", &["auto", "bar", "counter", "none"]));
    }
    for (variable, takes) in read {
        if let Some(value) = environment
            .get(variable)
            .filter(|value| !takes.contains(value))
        {
            return Err(Code::Environment.with(format!(
                "{variable} is {value}, which proptastic doesn't take: it takes {}. To run \
                 without it:\n  unset {variable}",
                tastic_cli::mistyped::listed(takes)
            )));
        }
    }
    let heartbeat = environment.get("PROPTASTIC_HEARTBEAT");
    let fuzz = line.command.name == "fuzz";
    let wrong = |value: &&str| fuzz && *value != "0" && !line::is_duration(value);
    if let Some(value) = heartbeat.filter(wrong) {
        return Err(Code::Environment.with(format!(
            "PROPTASTIC_HEARTBEAT is {value}, which proptastic doesn't take: it takes a duration, \
             such as 30s or PT30S, or 0 for none. To run without it:\n  unset PROPTASTIC_HEARTBEAT"
        )));
    }
    Ok(())
}

/// The format `args` asks for, when it's one proptastic takes, else `PROPTASTIC_FORMAT`'s, else
/// the agent's with `PROPTASTIC_AGENT` on: read from the line alone, as a failure can come from
/// reading it.
fn format_asked<'a>(args: &'a [String], environment: &'a Environment) -> Option<&'a str> {
    let ours = args
        .iter()
        .position(|arg| arg == "--")
        .map_or(args, |at| &args[..at]);
    let given = ours
        .iter()
        .rev()
        .find_map(|arg| arg.strip_prefix("--format="))
        .filter(|format| FORMATS.contains(format));
    let agent = environment
        .get("PROPTASTIC_AGENT")
        .is_some_and(|value| matches!(value, "1" | "true" | "on"));
    given
        .or_else(|| {
            environment
                .get("PROPTASTIC_FORMAT")
                .filter(|format| FORMATS.contains(format))
        })
        .or(agent.then_some("agent"))
}

/// A failure, said on stderr, and under the agent or jsonl format, as the `run-failed` event that
/// ends stdout.
fn failed(
    failure: &Failure,
    args: &[String],
    environment: &Environment,
    edition: Option<&str>,
) -> Answer {
    let streams = matches!(format_asked(args, environment), Some("agent" | "jsonl"));
    let stdout = if streams {
        format!("{}\n", failure.event(edition))
    } else {
        String::new()
    };
    Answer {
        stdout,
        stderr: failure.rendered(),
        exit: failure.code.exit(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_string).collect()
    }

    fn quiet() -> Environment {
        Environment::default()
    }

    #[test]
    fn nextest_is_installed_where_cargo_nextest_runs() {
        let home = std::env::temp_dir().join(format!("proptastic-lib-{}", std::process::id()));
        let bin = home.join(".cargo/bin");
        std::fs::create_dir_all(&bin).unwrap();
        let program = bin.join(proptastic_hosts::cargo::nextest::PROGRAM);
        std::fs::copy(std::env::current_exe().unwrap(), &program).unwrap();
        let installed =
            |variables: &[(&str, &str)]| nextest_installed(&Environment::with(variables));
        let home_text = home.display().to_string();
        let bin_text = bin.display().to_string();
        let empty = home.join("empty").display().to_string();
        assert!(installed(&[("HOME", &home_text)]));
        assert!(!installed(&[("CARGO_HOME", &empty)]));
        assert!(installed(&[("CARGO_HOME", &empty), ("PATH", &bin_text)]));
        std::fs::remove_dir_all(home).ok();
    }

    /// The tests that start a process or wait on the clock: the end-to-end tier.
    mod e2e;
}
