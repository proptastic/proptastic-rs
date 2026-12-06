//! proptastic's command line. A Java team already runs its properties with `./gradlew test` or
//! `mvn test`; the CLI does the three jobs left to the person: making the settings reach the
//! tests, searching for longer with Ctrl-C handled, and pinning a counterexample as an
//! `.example(…)` when a person says so.
//!
//! Its front door: the five commands declared ([`declared`]), the line read as they say
//! ([`line`]), the project found and routed to its edition ([`project`]), and every error in the
//! family's words, with a `run-failed` event under the agent and jsonl formats ([`failure`]).
//! `run` runs a Gradle, Maven or cargo build's properties ([`run`]), the ones it chose
//! ([`select`]), and summarises them ([`summary`]); `explain` says what a run knows of each
//! ([`explain`]); `corpus` keeps their inputs ([`corpus`]); `example` pins a counterexample
//! ([`example`]); `fuzz` searches for longer ([`fuzz`]).

use std::collections::BTreeMap;
use std::path::PathBuf;

use tastic_cli::commands::Declaring;

pub mod corpus;
pub mod declared;
pub mod example;
pub mod explain;
pub mod failure;
pub mod formats;
pub mod fuzz;
pub mod how_sure;
pub mod line;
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
    let format = format_asked(args, environment).unwrap_or(if environment.terminal {
        "full"
    } else {
        "concise"
    });
    let color = colored(line, environment) && !matches!(format, "agent" | "jsonl");
    let answered = match line.command.name {
        "run" => run::run(
            line,
            &project,
            environment,
            args,
            run::Said { format, color },
        ),
        "explain" => explain::explain(
            &explain::Asked {
                line,
                words: &words,
                project: &project,
                environment,
                args,
            },
            explain::Said { format, color },
        ),
        "example" => example::example(&example::Asked {
            line,
            words: &words,
            project: &project,
            environment,
            color,
        }),
        "corpus" => corpus::corpus(&corpus::Asked {
            line,
            words: &words,
            project: &project,
            environment,
            args,
            color,
        }),
        "fuzz" => fuzz::fuzz(&fuzz::Asked {
            line,
            words: &words,
            project: &project,
            environment,
            args,
            said: fuzz::Said { format, color },
        }),
        _ => Err(Code::Internal.with(format!(
            "proptastic has no work for {}, though it reads it as a command.",
            line.command.name
        ))),
    };
    answered.map_err(|failure| (failure, edition))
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
             such as 30s, or 0 for none. To run without it:\n  unset PROPTASTIC_HEARTBEAT"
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

    #[test]
    fn help_asked_for_is_on_stdout_and_exits_0() {
        let asked = answer(&words("--help"), &quiet());
        assert_eq!(asked.exit, 0);
        assert!(
            asked
                .stdout
                .starts_with("proptastic 0.1.0: finds the inputs your code gets wrong.\n")
        );
        assert_eq!(answer(&words("help"), &quiet()), asked);
        assert_eq!(answer(&words("-h"), &quiet()), asked);
    }

    #[test]
    fn nothing_to_do_is_the_help_on_stderr_and_exits_2() {
        let bare = answer(&[], &quiet());
        assert_eq!((bare.stdout.as_str(), bare.exit), ("", 2));
        assert_eq!(bare.stderr, answer(&words("--help"), &quiet()).stdout);
    }

    #[test]
    fn no_line_of_help_is_wider_than_the_familys() {
        let mut texts = vec![line::general()];
        for command in Proptastic::COMMANDS {
            texts.push(answer(&words(&format!("{} --help", command.name)), &quiet()).stdout);
        }
        for text in texts {
            for line in text.lines() {
                assert!(line.chars().count() <= tastic_cli::help::WIDTH, "{line}");
                assert_eq!(line, line.trim_end(), "{line}");
            }
        }
    }

    #[test]
    fn a_failure_is_on_stderr_and_an_event_under_the_agent_format() {
        let plain = answer(&words("rnu"), &quiet());
        assert_eq!(plain.exit, 2);
        assert_eq!(plain.stdout, "");
        assert_eq!(
            plain.stderr,
            "proptastic: proptastic has no command rnu. There's one called run.\n  proptastic run\n"
        );
        let agent = answer(&words("rnu --format=agent"), &quiet());
        let event: serde_json::Value = serde_json::from_str(agent.stdout.trim_end()).unwrap();
        assert_eq!(event["code"], "unknown-command");
        assert_eq!(event["rendered"], agent.stderr);
        let variable = Environment::with(&[("PROPTASTIC_AGENT", "1")]);
        let by_variable = answer(&words("rnu"), &variable);
        assert_eq!(
            by_variable.stdout,
            agent.stdout.replace(" --format=agent", "")
        );
        let bad_format = answer(
            &words("run --format=xml"),
            &Environment::with(&[("PROPTASTIC_FORMAT", "jsonl")]),
        );
        assert!(bad_format.stdout.contains("\"code\":\"option-value\""));
    }

    #[test]
    fn a_variable_proptastic_cant_use_is_said() {
        let wrong = Environment::with(&[("PROPTASTIC_FORMAT", "xml")]);
        let said = answer(&words("run"), &wrong);
        assert_eq!(said.exit, 2);
        assert_eq!(
            said.stderr,
            "proptastic: PROPTASTIC_FORMAT is xml, which proptastic doesn't take: it takes full, \
             concise, agent or jsonl. To run without it:\n  unset PROPTASTIC_FORMAT\n"
        );
        let said = |name: &str, value: &str| {
            answer(&words("fuzz"), &Environment::with(&[(name, value)])).stderr
        };
        assert!(said("PROPTASTIC_PROGRESS", "dots").contains("PROPTASTIC_PROGRESS is dots"));
        assert!(said("PROPTASTIC_HEARTBEAT", "often").contains("PROPTASTIC_HEARTBEAT is often"));
        assert!(!said("PROPTASTIC_HEARTBEAT", "0").contains("PROPTASTIC_HEARTBEAT"));
        assert!(!said("PROPTASTIC_HEARTBEAT", "10s").contains("PROPTASTIC_HEARTBEAT"));
        let given = answer(&words("run --format=concise"), &wrong);
        assert!(
            !given.stderr.contains("PROPTASTIC_FORMAT"),
            "{}",
            given.stderr
        );
    }

    #[test]
    fn colour_is_decision_22s() {
        let line = |args: &str| match line::read(&words(args)).unwrap() {
            Asked::Command(line) => line,
            _ => unreachable!(),
        };
        let run = line("run");
        let at = |variables: &[(&str, &str)], terminal: bool| {
            let mut environment = Environment::with(variables);
            environment.terminal = terminal;
            colored(&run, &environment)
        };
        assert!(at(&[], true));
        assert!(!at(&[], false));
        assert!(at(&[("FORCE_COLOR", "1")], false));
        assert!(!at(&[("FORCE_COLOR", "0")], false));
        assert!(!at(&[("FORCE_COLOR", "false")], false));
        assert!(!at(&[("FORCE_COLOR", "1"), ("NO_COLOR", "1")], true));
        assert!(!at(&[("TERM", "dumb")], true));
        assert!(!at(&[("PROPTASTIC_AGENT", "1")], true));
        assert!(!at(&[("PROPTASTIC_MUTANT", "m1234abcd")], true));
        assert!(at(
            &[("PROPTASTIC_COLOR", "always"), ("NO_COLOR", "1")],
            false
        ));
        assert!(!at(&[("PROPTASTIC_COLOR", "never")], true));
        assert!(colored(
            &line("run --color=always"),
            &Environment::with(&[("NO_COLOR", "1")])
        ));
        let refused = answer(
            &words("run"),
            &Environment::with(&[("PROPTASTIC_COLOR", "sometimes")]),
        );
        assert_eq!(refused.exit, 2);
        assert!(
            refused.stderr.contains("PROPTASTIC_COLOR is sometimes"),
            "{}",
            refused.stderr
        );
    }

    #[test]
    fn the_version_is_the_workspaces() {
        assert_eq!(
            answer(&words("--version"), &quiet()).stdout,
            "proptastic 0.1.0\n"
        );
        assert_eq!(
            answer(&words("-V"), &quiet()),
            answer(&words("--version"), &quiet())
        );
    }
}
