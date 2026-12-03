//! proptastic's command line. A Java team already runs its properties with `./gradlew test` or
//! `mvn test`; the CLI does the three jobs left to the person: making the settings reach the
//! tests, searching for longer with Ctrl-C handled, and pinning a counterexample as an
//! `.example(…)` when a person says so. Its five commands, `run`, `fuzz`, `example`, `explain`
//! and `corpus`, come in the slices after this one; until then it answers `--help`, `--version`
//! and nothing else, in the family's words, which `tastic-cli` holds.

use tastic_cli::commands::{CliOption, Command, Declaring, Entry};
use tastic_cli::failure::{self, Failure};
use tastic_cli::help::{self, WIDTH};
use tastic_cli::mistyped;

/// proptastic's declarations, through the family's [`Declaring`]: none of its commands yet.
pub struct Proptastic;

/// The exit codes, as the contract words them (`exitCodes`): mutastic's meanings, and fuzz's 130.
const EXIT_CODES: &[Entry] = &[
    Entry {
        name: "0",
        meaning: "Every property passed; fuzz searched for the time given and found nothing; \
                  explain, example and corpus did what was asked",
        detail: "",
    },
    Entry {
        name: "1",
        meaning: "A property has a counterexample, or a refusal that did nothing, or a pinned \
                  line that didn't compile",
        detail: "",
    },
    Entry {
        name: "2",
        meaning: "A mistake in the command, a file or the environment, or a build proptastic \
                  couldn't read",
        detail: "",
    },
    Entry {
        name: "3",
        meaning: "The build, or a test that isn't a property, failed before any property ran; \
                  for fuzz, a pinned example or saved failure failed before the search began",
        detail: "",
    },
    Entry {
        name: "4",
        meaning: "proptastic itself went wrong",
        detail: "",
    },
    Entry {
        name: "130",
        meaning: "fuzz was stopped with Ctrl-C; the corpus is kept",
        detail: "",
    },
];

/// Where an exit code's meaning starts in the help.
const MEANING_COLUMN: usize = 9;

impl Declaring for Proptastic {
    const TOOL: &'static str = "proptastic";
    const TAGLINE: &'static str = "finds the inputs your code gets wrong.";
    const SCHEMA: &'static str = "proptastic.commands/v1";
    /// GitHub's rendering of the docs pages until the site has a domain, as the contract's `help`
    /// says.
    const DOCS: &'static str =
        "https://github.com/proptastic/proptastic/blob/main/docs/src/content/docs/";
    /// A saved failure's id: `c` and eight hex digits.
    const EXAMPLE_ID: &'static str = "c4f1a2b9e";
    const TAKES_ID_KEY: &'static str = "takesFailureId";
    const COMMANDS: &'static [Command] = &[];
    const OPTIONS: &'static [CliOption] = &[];
    const ENVIRONMENT: &'static [Entry] = &[];
    const EXIT_CODES: &'static [Entry] = EXIT_CODES;
    const RUNNERS: &'static [(&'static str, &'static str)] = &[];
    const WORDS: &'static [&'static str] = &["help"];
    const EXAMPLES: &'static [&'static str] = &[];
    const PAGE_HEAD: &'static str = "";
}

/// What the command prints, and the status it exits with.
#[derive(Debug, PartialEq, Eq)]
pub struct Answer {
    pub stdout: String,
    pub stderr: String,
    pub exit: u8,
}

/// The answer to `args`, the words after `proptastic`: the help, on stdout when it's asked for and
/// on stderr with nothing to do, as the family's tools give it; the version; or a command it
/// doesn't take yet, refused with exit 2.
pub fn answer(args: &[String]) -> Answer {
    match args.first().map(String::as_str) {
        None => Answer {
            stdout: String::new(),
            stderr: usage(),
            exit: 2,
        },
        Some("--help" | "-h" | "help") => Answer {
            stdout: usage(),
            stderr: String::new(),
            exit: 0,
        },
        Some("--version" | "-V") => Answer {
            stdout: format!("proptastic {}\n", env!("CARGO_PKG_VERSION")),
            stderr: String::new(),
            exit: 0,
        },
        Some(_) => {
            let refused = Failure::new(
                failure::UNKNOWN_COMMAND,
                mistyped::command::<Proptastic>(args),
            );
            Answer {
                stdout: String::new(),
                stderr: format!("proptastic: {refused}\n"),
                exit: 2,
            }
        }
    }
}

/// What `proptastic --help` says while its commands are being built: what it is, what's coming,
/// the exit codes and where the docs are, in the family's layout and width.
fn usage() -> String {
    let mut out = help::wrapped(
        &format!(
            "{} {}: {}",
            Proptastic::TOOL,
            env!("CARGO_PKG_VERSION"),
            Proptastic::TAGLINE
        ),
        WIDTH,
    );
    out.push(String::new());
    out.extend(help::wrapped(
        "Its commands, run, fuzz, example, explain and corpus, are being built, and ship with \
         proptastic for Java 1.0. Until then, run your properties as your build runs its tests: \
         ./gradlew test, or mvn test.",
        WIDTH,
    ));
    out.push(String::new());
    out.push("Exit codes:".to_string());
    for code in Proptastic::EXIT_CODES {
        let lines = help::wrapped(code.meaning, WIDTH - MEANING_COLUMN);
        for (at, line) in lines.iter().enumerate() {
            let name = if at == 0 { code.name } else { "" };
            out.push(format!(
                "  {name:<width$}{line}",
                width = MEANING_COLUMN - 2
            ));
        }
    }
    out.push(String::new());
    out.push(format!("Docs: {}", Proptastic::DOCS));
    format!("{}\n", out.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_string).collect()
    }

    #[test]
    fn help_asked_for_is_on_stdout_and_exits_0() {
        let asked = answer(&words("--help"));
        assert_eq!(asked.exit, 0);
        assert!(
            asked
                .stdout
                .starts_with("proptastic 0.1.0: finds the inputs your code gets wrong.\n")
        );
        assert!(asked.stdout.ends_with(
            "\nDocs: https://github.com/proptastic/proptastic/blob/main/docs/src/content/docs/\n"
        ));
        assert_eq!(answer(&words("help")), asked);
        assert_eq!(answer(&words("-h")), asked);
    }

    #[test]
    fn nothing_to_do_is_the_help_on_stderr_and_exits_2() {
        let bare = answer(&[]);
        assert_eq!((bare.stdout.as_str(), bare.exit), ("", 2));
        assert_eq!(bare.stderr, answer(&words("--help")).stdout);
    }

    #[test]
    fn no_line_of_help_is_wider_than_the_familys() {
        for line in usage().lines() {
            assert!(line.chars().count() <= WIDTH, "{line}");
            assert_eq!(line, line.trim_end(), "{line}");
        }
    }

    #[test]
    fn a_command_not_built_yet_is_refused_in_the_familys_words() {
        let refused = answer(&words("run --seed=7"));
        assert_eq!(refused.exit, 2);
        assert_eq!(refused.stdout, "");
        assert_eq!(
            refused.stderr,
            "proptastic: proptastic has no command run. To see its commands:\n  proptastic --help\n"
        );
        let close = answer(&words("hlep"));
        assert_eq!(
            close.stderr,
            "proptastic: proptastic has no command hlep. There's one called help.\n  proptastic help\n"
        );
    }

    #[test]
    fn the_version_is_the_workspaces() {
        assert_eq!(answer(&words("--version")).stdout, "proptastic 0.1.0\n");
        assert_eq!(answer(&words("-V")), answer(&words("--version")));
    }
}
