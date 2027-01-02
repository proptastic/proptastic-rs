//! The words after `proptastic`, read as the declarations say ([`crate::declared`]): a command, its
//! options, only as declared and only on the commands they name, the words it takes, and for `run`,
//! the build's own arguments after `--`. A line it can't read is said in the person's own words,
//! with the one close name and the line again to copy (`tastic_cli::mistyped`).

use proptastic_files::token::Token;
use tastic_cli::commands::{self, CliOption, Command, Declaring, Kind};
use tastic_cli::failure::corrected_line;
use tastic_cli::{help, mistyped};

use crate::declared::Proptastic;
use crate::failure::{self, Code, Failure};

/// The one flag that may have a value: a failure's replay token.
const REPLAY: &str = "replay";

/// What the line asks for.
#[derive(Debug)]
pub enum Asked {
    /// `--help`, `help run` or `run --help`: the text to print.
    Help(String),
    Version,
    Command(Line),
}

/// A command, read: its options as given, the words that aren't options, and the build's.
pub struct Line {
    pub command: &'static Command,
    /// Each option given, without its dashes, with its value; a flag's is empty.
    pub options: Vec<(&'static str, String)>,
    /// The words that aren't options, in order: an id, a property, a directory.
    pub words: Vec<String>,
    /// The words after `--`, for the build as they are.
    pub build: Vec<String>,
}

impl std::fmt::Debug for Line {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Line")
            .field("command", &self.command.name)
            .field("options", &self.options)
            .field("words", &self.words)
            .field("build", &self.build)
            .finish()
    }
}

impl Line {
    /// Whether the flag `name` was given.
    pub fn flag(&self, name: &str) -> bool {
        self.options.iter().any(|(given, _)| *given == name)
    }

    /// The last value given to `name`, which wins over any before it.
    pub fn value(&self, name: &str) -> Option<&str> {
        self.options
            .iter()
            .rfind(|(given, _)| *given == name)
            .map(|(_, value)| value.as_str())
    }

    /// The replay token `--replay` was given, `--replay=pt1_…`, if one was (decision 226).
    pub fn token(&self) -> Option<&str> {
        self.value(REPLAY).filter(|token| !token.is_empty())
    }

    /// Every value given to `name`, in order.
    pub fn values(&self, name: &str) -> Vec<&str> {
        self.options
            .iter()
            .filter(|(given, _)| *given == name)
            .map(|(_, value)| value.as_str())
            .collect()
    }
}

/// Reads `args`, the words after `proptastic`, none of them yet checked against the disk.
pub fn read(args: &[String]) -> Result<Asked, Failure> {
    let (ours, build) = match args.iter().position(|arg| arg == "--") {
        Some(at) => (&args[..at], args[at + 1..].to_vec()),
        None => (args, Vec::new()),
    };
    let ours = joined(ours);
    if let Some(asked) = help_asked(&ours)? {
        return Ok(Asked::Help(asked));
    }
    let Some(first) = ours.first() else {
        return Ok(Asked::Help(general()));
    };
    if matches!(first.as_str(), "--version" | "-V") {
        return Ok(Asked::Version);
    }
    let Some(command) = commands::command::<Proptastic>(first) else {
        return Err(Code::UnknownCommand.with(mistyped::command::<Proptastic>(&ours)));
    };
    let mut line = Line {
        command,
        options: Vec::new(),
        words: Vec::new(),
        build,
    };
    for at in 1..ours.len() {
        read_word(&mut line, &ours, at)?;
    }
    replays_one_property(&line)?;
    if !line.build.is_empty() && command.name != "run" {
        return Err(Code::ExtraWords.with(format!(
            "{} doesn't take build arguments after --, only run does: {}",
            command.name, command.synopsis
        )));
    }
    Ok(Asked::Command(line))
}

/// A replay token's input is one property's, so `line` says which.
fn replays_one_property(line: &Line) -> Result<(), Failure> {
    let names = line.value("only").or(line.value("at"));
    match (line.token(), names) {
        (Some(_), None) => Err(Code::OptionValue.with(
            "--replay with a token runs one property's input: say which property with --only or \
             --at, as the failure's replay line does."
                .to_string(),
        )),
        _ => Ok(()),
    }
}

/// `--tries 50` as `--tries=50`, for an option that takes a value, as a shell would have split it.
fn joined(args: &[String]) -> Vec<String> {
    let mut line = Vec::with_capacity(args.len());
    let mut words = args.iter().cloned().peekable();
    while let Some(word) = words.next() {
        let takes_value = word
            .strip_prefix("--")
            .and_then(commands::option::<Proptastic>)
            .is_some_and(|option| matches!(option.kind, Kind::Value | Kind::Repeated));
        match words.next_if(|next| takes_value && !next.starts_with('-')) {
            Some(value) => line.push(format!("{word}={value}")),
            None => line.push(word),
        }
    }
    line
}

/// The word at `at` of `line`, the command first: an option, checked as declared, or a word.
fn read_word(parsed: &mut Line, line: &[String], at: usize) -> Result<(), Failure> {
    let word = &line[at];
    let Some(option) = word.strip_prefix("--") else {
        if word.len() > 1 && word.starts_with('-') {
            return Err(Code::UnknownOption.with(format!(
                "{} has no option {word}: proptastic's options are words after two dashes. To \
                 see them:\n  proptastic {} --help",
                parsed.command.name, parsed.command.name
            )));
        }
        parsed.words.push(word.clone());
        return Ok(());
    };
    let (name, value) = match option.split_once('=') {
        Some((name, value)) => (name, Some(value)),
        None => (option, None),
    };
    let command = Some(parsed.command);
    let Some(declared) = commands::option::<Proptastic>(name) else {
        return Err(Code::UnknownOption.with(mistyped::option::<Proptastic>(
            command, line, at, name, value,
        )));
    };
    if !declared.commands.contains(&parsed.command.name) {
        return Err(not_taken(parsed.command.name, declared, line));
    }
    if let Some(token) = value.filter(|token| name == REPLAY && !token.is_empty()) {
        whole(token)?;
        parsed.options.push((declared.name, token.to_string()));
        return Ok(());
    }
    commands::accepts::<Proptastic>(command, name, value)
        .map_err(|raised| failure::from_family(raised, line))?;
    let Some(value) = value else {
        if let Some(error) = mistyped::value::<Proptastic>(declared, line, at) {
            return Err(Code::OptionValue.with(error));
        }
        parsed.options.push((declared.name, String::new()));
        return Ok(());
    };
    checked(declared, line, at, value)?;
    parsed.options.push((declared.name, value.to_string()));
    Ok(())
}

/// `token`, given to `--replay`, is a whole replay token, as a failure prints it.
fn whole(token: &str) -> Result<(), Failure> {
    match Token::parse(token) {
        Some(_) => Ok(()),
        None => Err(Code::OptionValue.with(format!(
            "--replay takes nothing, or a whole replay token, as a failure prints it, pt1_ and \
             what follows, not {token}."
        ))),
    }
}

/// `option`, given to `command`, which doesn't take it: the commands that do, and the line again
/// with the first of them, `run --for` pointing to fuzz.
fn not_taken(command: &str, option: &CliOption, line: &[String]) -> Failure {
    let takers = match option.commands.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => option.commands.join(""),
    };
    let verb = if option.commands.len() == 1 {
        "does"
    } else {
        "do"
    };
    let said = format!("{command} doesn't take --{}: {takers} {verb}.", option.name);
    let first = option.commands.first().copied().unwrap_or(command);
    match corrected_line(Proptastic::TOOL, line, command, first) {
        Some(again) => Code::OptionNotTaken.with(format!("{said}\n{again}")),
        None => Code::OptionNotTaken.with(said),
    }
}

/// `value`, given to `option` at `line[at]`, as the option takes it: one of its choices, or a
/// value of the form it takes.
fn checked(option: &CliOption, line: &[String], at: usize, value: &str) -> Result<(), Failure> {
    let name = option.name;
    // A report's kind may have a path after it, `json:out/report.json`.
    let choice = match name {
        "report" => value.split_once(':').map_or(value, |(kind, _)| kind),
        _ => value,
    };
    if !option.choices.is_empty() && !option.choices.contains(&choice) {
        return Err(Code::OptionValue.with(mistyped::choice::<Proptastic>(option, line, at, value)));
    }
    if value.trim().is_empty() {
        return Err(
            Code::OptionValue.with(format!("--{name} needs a value: {}", option.synopsis()))
        );
    }
    let wrong = match name {
        "seed" if !is_seed(value) => "0x and up to 16 hex digits, as a failure prints the seed",
        "tries" if value.parse::<u64>().is_err() => "a whole number",
        "for" if !is_duration(value) => "a duration, such as 90s, 30m, 2h or PT30M",
        "at" if !is_line(value) => "a file and a line, PATH:LINE, such as SortTest.java:31",
        _ => return Ok(()),
    };
    let said = format!("--{name} takes {wrong}, not {value}");
    // A seed copied without its 0x: the line again, with it.
    let prefixed = format!("0x{value}");
    if name == "seed" && is_seed(&prefixed) {
        let typed = &line[at];
        let with = typed.replacen(value, &prefixed, 1);
        if let Some(again) = corrected_line(Proptastic::TOOL, line, typed, &with) {
            return Err(Code::OptionValue.with(format!("{said}.\n{again}")));
        }
    }
    Err(Code::OptionValue.with(said))
}

/// `0x5eed`: `0x` and one to sixteen hex digits.
pub(crate) fn is_seed(value: &str) -> bool {
    value.strip_prefix("0x").is_some_and(|hex| {
        (1..=16).contains(&hex.len()) && hex.bytes().all(|b| b.is_ascii_hexdigit())
    })
}

/// `500ms`, `90s`, `30m`, `2h`, or ISO-8601's `PT30M`, as every edition reads a duration, and
/// longer than none.
pub fn is_duration(value: &str) -> bool {
    proptastic_files::duration::read(value).is_some_and(|duration| !duration.is_zero())
}

/// `src/test/java/shop/SortTest.java:31`: a path, a colon and a line from 1.
fn is_line(value: &str) -> bool {
    value.rsplit_once(':').is_some_and(|(path, line)| {
        !path.is_empty() && line.parse::<u32>().is_ok_and(|line| line > 0)
    })
}

/// `--help`'s text, when the line asks for it: proptastic's, or one command's, for `help run`,
/// `run --help` or `run -h`. A command it doesn't have, after `help`, is said as one.
fn help_asked(args: &[String]) -> Result<Option<String>, Failure> {
    let asks = |word: &String| word == "--help" || word == "-h";
    let command = match args.first().map(String::as_str) {
        Some("help" | "--help" | "-h") => match args.get(1) {
            Some(command) => command,
            None => return Ok(Some(general())),
        },
        Some(first) if args[1..].iter().any(asks) => first,
        _ => return Ok(None),
    };
    match commands::command::<Proptastic>(command) {
        Some(declared) => Ok(Some(format!("{}\n", help::of::<Proptastic>(declared)))),
        None if args[0] == *command => Ok(None),
        None => Err(Code::UnknownCommand.with(mistyped::command_at::<Proptastic>(args, 1))),
    }
}

/// `proptastic --help`: every command, examples, every option by its group, the environment and
/// the exit codes, then where each command's help is, and the docs on a line of their own, last.
pub fn general() -> String {
    let text = help::general::<Proptastic>(env!("CARGO_PKG_VERSION"));
    // The family's last paragraph puts the docs after the pointer to each command's help, which
    // wraps them at 100 columns: here they're a line of their own, as the contract's `help` asks.
    let body = text
        .rsplit_once("\n\n")
        .map_or(text.as_str(), |(body, _)| body);
    format!(
        "{body}\n\n{} <command> --help says more about each.\nDocs: {}\n",
        Proptastic::TOOL,
        Proptastic::DOCS
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(line: &str) -> Vec<String> {
        line.split(' ').map(str::to_string).collect()
    }

    fn line(text: &str) -> Line {
        match read(&words(text)) {
            Ok(Asked::Command(line)) => line,
            other => panic!("{text}: {other:?}"),
        }
    }

    fn refused(text: &str) -> Failure {
        read(&words(text)).unwrap_err()
    }

    #[test]
    fn options_are_taken_with_an_equals_or_a_space() {
        let read = line("run --tries 50 --seed=0x5eed --only=a --only b . -- --offline -x");
        assert_eq!(read.command.name, "run");
        assert_eq!(read.value("tries"), Some("50"));
        assert_eq!(read.value("seed"), Some("0x5eed"));
        assert_eq!(read.values("only"), ["a", "b"]);
        assert_eq!(read.words, ["."]);
        assert_eq!(read.build, ["--offline", "-x"]);
        assert!(!read.flag("replay"));
        assert!(line("run --replay").flag("replay"));
        assert_eq!(line("run --replay").token(), None);
        for which in ["--only=sorts", "--at=SortTest.java:9"] {
            let one = line(&format!("run --replay=pt1_50f2b393_1_z3 {which}"));
            assert!(one.flag("replay"), "{which}");
            assert_eq!(one.token(), Some("pt1_50f2b393_1_z3"), "{which}");
        }
        let id = line("run --only=shop.SortTest#sortKeepsSize(java.util.List)");
        assert_eq!(
            id.values("only"),
            ["shop.SortTest#sortKeepsSize(java.util.List)"]
        );
    }

    #[test]
    fn an_option_another_command_takes_names_that_command() {
        let error = refused("run --for=30m");
        assert_eq!(error.code, Code::OptionNotTaken);
        assert_eq!(
            error.message,
            "run doesn't take --for: fuzz does.\n  proptastic fuzz --for=30m"
        );
        let several = refused("explain --only=sortKeepsSize");
        assert_eq!(
            several.message,
            "explain doesn't take --only: run, fuzz and corpus do.\n  proptastic run --only=sortKeepsSize"
        );
    }

    #[test]
    fn a_mistyped_option_is_offered_its_close_name_in_the_line() {
        let error = refused("run --sede=0x5eed .");
        assert_eq!(error.code, Code::UnknownOption);
        assert_eq!(
            error.message,
            "run has no option --sede. There's one called --seed.\n  proptastic run --seed=0x5eed ."
        );
        let far = refused("run --frobnicate");
        assert_eq!(
            far.message,
            "run has no option --frobnicate. To see its options:\n  proptastic run --help"
        );
        assert_eq!(refused("run -x").code, Code::UnknownOption);
    }

    #[test]
    fn a_value_is_checked_as_the_option_takes_it() {
        let cases = [
            (
                "run --seed=5eed",
                "--seed takes 0x and up to 16 hex digits, as a failure prints the seed, not \
                 5eed.\n  proptastic run --seed=0x5eed",
            ),
            (
                "run --seed=seed",
                "--seed takes 0x and up to 16 hex digits, as a failure prints the seed, not seed",
            ),
            ("run --tries=many", "--tries takes a whole number, not many"),
            (
                "fuzz --for=soon",
                "--for takes a duration, such as 90s, 30m, 2h or PT30M, not soon",
            ),
            (
                "run --at=SortTest.java",
                "--at takes a file and a line, PATH:LINE, such as SortTest.java:31, not SortTest.java",
            ),
            ("run --only=", "--only needs a value: --only=PROPERTY"),
            ("run --replay=", "--replay takes no value"),
            ("run --no-shrink=yes", "--no-shrink takes no value"),
            (
                "run --replay=yes",
                "--replay takes nothing, or a whole replay token, as a failure prints it, pt1_ \
                 and what follows, not yes.",
            ),
            (
                "run --replay=pt1_50f2b393_1_z3 --skip=other",
                "--replay with a token runs one property's input: say which property with --only \
                 or --at, as the failure's replay line does.",
            ),
        ];
        for (text, said) in cases {
            let error = refused(text);
            assert_eq!(error.code, Code::OptionValue, "{text}");
            assert_eq!(error.message, said, "{text}");
        }
        let choice = refused("run --format=agnet");
        assert_eq!(
            choice.message,
            "--format has no value agnet. There's one called agent.\n  proptastic run --format=agent"
        );
        let needs = refused("run --format");
        assert_eq!(
            needs.message,
            "--format needs a value, one of full, concise, agent or jsonl.\n  proptastic run --format=<format>"
        );
    }

    #[test]
    fn durations_seeds_and_lines_take_their_forms() {
        for good in [
            "500ms", "90s", "30m", "2h", "PT30M", "pt2h", "P1DT2H", "PT0.5S",
        ] {
            assert!(is_duration(good), "{good}");
        }
        for bad in [
            "0m", "m", "30", "30d", "-1m", "PT0S", "P0D", "PT-2S", "-PT2S", "PT", "P1W",
        ] {
            assert!(!is_duration(bad), "{bad}");
        }
        assert!(is_seed("0xDEADbeef12345678"));
        assert!(!is_seed("0x"));
        assert!(!is_seed("0x123456789abcdef01"));
        assert!(is_line("a/B.java:1"));
        assert!(!is_line(":3"));
        assert!(!is_line("B.java:0"));
    }

    #[test]
    fn only_run_takes_the_builds_arguments() {
        let error = refused("fuzz -- --offline");
        assert_eq!(error.code, Code::ExtraWords);
        assert_eq!(
            error.message,
            "fuzz doesn't take build arguments after --, only run does: proptastic fuzz [DIR] [OPTIONS]"
        );
    }

    #[test]
    fn help_is_proptastics_or_one_commands() {
        let Ok(Asked::Help(top)) = read(&words("--help")) else {
            panic!("no help")
        };
        assert!(top.starts_with("proptastic 1.4.0: finds the inputs your code gets wrong.\n"));
        assert!(top.ends_with(
            "\nproptastic <command> --help says more about each.\nDocs: https://docs.proptastic.io/\n"
        ));
        for asked in [
            "help run",
            "run --help",
            "run -h",
            "run --seed=nonsense --help",
        ] {
            let Ok(Asked::Help(text)) = read(&words(asked)) else {
                panic!("{asked}: no help")
            };
            assert!(text.starts_with("Usage: proptastic run [DIR]"), "{asked}");
        }
        let error = refused("help rnu");
        assert_eq!(error.code, Code::UnknownCommand);
        assert_eq!(
            error.message,
            "proptastic has no command rnu. There's one called run.\n  proptastic help run"
        );
        assert!(matches!(read(&words("-V")), Ok(Asked::Version)));
    }

    #[test]
    fn a_command_it_doesnt_have_is_offered_the_close_one() {
        let error = refused("fuz --for=30m");
        assert_eq!(error.code, Code::UnknownCommand);
        assert_eq!(
            error.message,
            "proptastic has no command fuz. There's one called fuzz.\n  proptastic fuzz --for=30m"
        );
        assert_eq!(
            refused("--seed=0x1 run").message,
            "proptastic takes its command first, then the command's options.\n  proptastic run --seed=0x1"
        );
    }
}
