//! proptastic's CLI keeps proptastic's contract, `proptastic.contract/v1`, which lives in the Java
//! repository (`contract/v1.json` in proptastic/proptastic). The repository is private, so the
//! contract is kept here as a copy, `contract/v1.json`, at the commit `contract/pin.json` names,
//! and `just pin-contract` moves it (`scripts/pin-contract.sh`).
//!
//! This holds the copy to its pin, and the CLI to the contract's CLI section: its commands, their
//! synopses, summaries, exits and options; each option's form, choices, variables and commands; the
//! CLI's own variables; the exit codes; each error code it raises and its exit; the help's layout,
//! proptastic's and each command's; and each of the contract's `errorCases`, run as a person would
//! type it, to its exit, code and first line, its `run-failed` event the events schema's.
//!
//! It also holds the files' readers to the contract's counterexamples section, its `goldenIds`
//! binding (E23): each golden id, worked out by the reader of a saved counterexample's file; each
//! golden corpus entry's name; and each of the choices' text examples read and written back, and
//! each text it refuses refused.
#![expect(
    clippy::unwrap_used,
    reason = "a helper here asserts as the tests it serves do: a value that isn't there fails the test"
)]

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use proptastic_cli::Proptastic;
use proptastic_cli::failure::Code;
use proptastic_files::choices::Choices;
use proptastic_files::{corpus, counterexamples};
use regex::Regex;
use serde_json::Value;
use sha2::Digest;
use tastic_cli::commands::{self, Declaring, Kind};

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &str) -> String {
    std::fs::read_to_string(repository().join(path))
        .unwrap_or_else(|error| panic!("{path}: {error}"))
}

fn pin() -> Value {
    serde_json::from_str(&read("contract/pin.json")).unwrap()
}

fn contract() -> Value {
    serde_json::from_str(&read("contract/v1.json")).unwrap()
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
}

fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .map(|items| items.iter().map(|item| text(item).to_string()).collect())
        .unwrap_or_default()
}

#[test]
fn the_copy_is_the_contract_the_pin_names() {
    let pin = pin();
    let commit = text(&pin["commit"]);
    let date = text(&pin["date"]);
    assert!(
        commit.len() == 40 && commit.bytes().all(|byte| byte.is_ascii_hexdigit()),
        "contract/pin.json names a commit of 40 hex digits, not {commit:?}: just pin-contract"
    );
    assert!(
        date.len() == 20 && date.ends_with('Z'),
        "contract/pin.json has a UTC date, as 2026-12-03T01:27:07Z, not {date:?}"
    );
    let sum = format!("{:x}", sha2::Sha256::digest(read("contract/v1.json")));
    assert_eq!(
        pin["sha256"], sum,
        "contract/v1.json isn't the file contract/pin.json pins: move both with just pin-contract, \
         never edit the copy"
    );
    assert_eq!(contract()["schema"], "proptastic.contract/v1");
}

#[test]
fn every_setting_the_cli_passes_on_is_a_proptastic_variable() {
    let contract = contract();
    let variables: Vec<&str> = contract["settings"]["variables"]
        .as_array()
        .unwrap()
        .iter()
        .map(|setting| text(&setting["variable"]))
        .collect();
    assert!(!variables.is_empty(), "the contract lists its settings");
    for variable in variables {
        let name = variable.strip_prefix("PROPTASTIC_").unwrap_or_default();
        assert!(
            !name.is_empty() && name.bytes().all(|b| b.is_ascii_uppercase() || b == b'_'),
            "{variable} isn't PROPTASTIC_ and a name in capitals, which run passes through as it is"
        );
    }
}

/// Each command, in the contract's order, with its synopsis, summary and options, and an `Exits`
/// paragraph that gives each of the contract's exits for it, in its words.
#[test]
fn the_commands_are_the_contracts() {
    let contract = contract();
    let listed = contract["commands"].as_array().unwrap();
    let names: Vec<&str> = listed
        .iter()
        .map(|command| text(&command["name"]))
        .collect();
    let declared: Vec<&str> = Proptastic::COMMANDS.iter().map(|c| c.name).collect();
    assert_eq!(declared, names);
    for listed in listed {
        let name = text(&listed["name"]);
        let command = commands::command::<Proptastic>(name).unwrap();
        assert_eq!(command.synopsis, text(&listed["synopsis"]), "{name}");
        assert_eq!(command.summary, text(&listed["summary"]), "{name}");
        let taken: BTreeSet<String> = commands::options_for::<Proptastic>(name)
            .iter()
            .map(|option| format!("--{}", option.name))
            .collect();
        let said: BTreeSet<String> = strings(&listed["options"]).into_iter().collect();
        assert_eq!(taken, said, "{name}'s options");
        exits_said(name, command.exits, listed["exits"].as_object().unwrap());
    }
}

/// `exits`, a command's `Exits` paragraph, gives each of the contract's exits for it, in order,
/// each in the contract's words.
fn exits_said(name: &str, exits: &str, wanted: &serde_json::Map<String, Value>) {
    let code = Regex::new(r"(?:^|; )(\d+) ").unwrap();
    let given: Vec<&str> = code
        .captures_iter(exits)
        .map(|found| found.get(1).unwrap().as_str())
        .collect();
    let codes: Vec<&str> = wanted.keys().map(String::as_str).collect();
    assert_eq!(given, codes, "{name}'s exits: {exits}");
    for (exit, meaning) in wanted {
        let meaning = lowered(text(meaning));
        assert!(
            exits.contains(&meaning),
            "{name}'s exit {exit} doesn't say \"{meaning}\": {exits}"
        );
    }
}

/// `Every property passed` as a clause says it: `every property passed`.
fn lowered(meaning: &str) -> String {
    let mut chars = meaning.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_lowercase().chain(chars).collect()
    })
}

/// Each option, as the contract has it: its form, its value's name, its choices, the variables
/// that stand in for it and the one it sets, and the commands that take it.
#[test]
fn the_options_are_the_contracts() {
    let contract = contract();
    let listed = contract["options"].as_array().unwrap();
    let names: BTreeSet<String> = listed.iter().map(|o| text(&o["name"]).into()).collect();
    let declared: BTreeSet<String> = Proptastic::OPTIONS
        .iter()
        .map(|option| format!("--{}", option.name))
        .collect();
    assert_eq!(declared, names);
    for listed in listed {
        let name = text(&listed["name"]);
        let option = commands::option::<Proptastic>(&name[2..]).unwrap();
        let kind = match option.kind {
            Kind::Flag => "flag",
            Kind::Value => "value",
            Kind::Repeated => "repeated",
            Kind::OptionalValue => "optional_value",
        };
        assert_eq!(kind, text(&listed["kind"]), "{name}");
        assert_eq!(option.value, text(&listed["value"]), "{name}");
        assert_eq!(option.choices, strings(&listed["choices"]), "{name}");
        let environment = strings(&listed["environment"]).join(", ");
        assert_eq!(option.environment, environment, "{name}");
        if let Some(sets) = listed["sets"].as_str() {
            assert!(
                option.help.contains(sets),
                "{name}'s help doesn't say it sets {sets}"
            );
        }
        let takers: BTreeSet<&str> = contract["commands"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|command| strings(&command["options"]).iter().any(|o| o == name))
            .map(|command| text(&command["name"]))
            .collect();
        let taken: BTreeSet<&str> = option.commands.iter().copied().collect();
        assert_eq!(taken, takers, "the commands that take {name}");
    }
}

/// The CLI's own variables, in the contract's order: not the library's settings, which pass
/// through.
#[test]
fn the_environment_is_the_contracts() {
    let contract = contract();
    let listed: Vec<&str> = contract["environment"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| text(&entry["variable"]))
        .collect();
    let declared: Vec<&str> = Proptastic::ENVIRONMENT.iter().map(|e| e.name).collect();
    assert_eq!(declared, listed);
}

/// Each exit code the help lists, with the contract's words for it, and none besides.
#[test]
fn the_exit_codes_are_the_contracts() {
    let contract = contract();
    let codes = contract["exitCodes"].as_object().unwrap();
    let named: Vec<&str> = Proptastic::EXIT_CODES
        .iter()
        .map(|code| code.name)
        .collect();
    let listed: Vec<&str> = codes.keys().map(String::as_str).collect();
    assert_eq!(named, listed);
    for code in Proptastic::EXIT_CODES {
        assert_eq!(codes[code.name], code.meaning, "exit {}", code.name);
    }
}

/// Each error code the CLI raises is one of the contract's, with its exit.
#[test]
fn each_error_code_is_the_contracts() {
    let contract = contract();
    let errors = contract["errors"].as_array().unwrap();
    for code in Code::ALL {
        let listed = errors
            .iter()
            .find(|error| error["code"] == code.name())
            .unwrap_or_else(|| panic!("{} isn't one of the contract's errors", code.name()));
        assert_eq!(
            listed["exit"].as_u64(),
            Some(u64::from(code.exit())),
            "{}",
            code.name()
        );
    }
}

fn proptastic(args: &[String], env: &[(String, String)]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_proptastic"));
    command.args(args);
    for (name, _) in std::env::vars().filter(|(name, _)| proptastic_variable(name)) {
        command.env_remove(name);
    }
    command.envs(env.iter().map(|(name, value)| (name, value)));
    command.output().unwrap()
}

/// A variable the CLI reads, which a test sets only on purpose.
fn proptastic_variable(name: &str) -> bool {
    name.starts_with("PROPTASTIC_") || ["CI", "NO_COLOR", "FORCE_COLOR"].contains(&name)
}

fn words(line: &str) -> Vec<String> {
    line.split(' ').map(str::to_string).collect()
}

/// `--help`'s first and last lines, its sections in order, its stream and exit, and `proptastic`
/// alone's, as the contract's `help` has them.
#[test]
fn the_help_is_laid_out_as_the_contract_says() {
    let contract = contract();
    let top = &contract["help"]["top"];
    let asked = proptastic(&words("--help"), &[]);
    let status = |value: &Value| value.as_i64().map(|exit| exit as i32);
    assert_eq!(asked.status.code(), status(&top["exit"]));
    assert_eq!(top["stream"], "stdout");
    let help = String::from_utf8_lossy(&asked.stdout).into_owned();
    laid_out(&help, top, ["first", "last"]);
    let none = &contract["help"]["none"];
    let bare = proptastic(&[], &[]);
    assert_eq!(bare.status.code(), status(&none["exit"]));
    assert_eq!(none["stream"], "stderr");
    assert_eq!(String::from_utf8_lossy(&bare.stderr), help);
}

/// Each command's `--help`: its first line, its `Exits` paragraph, its sections in order, its page
/// in the docs last, and no line wider than the contract's width.
#[test]
fn each_commands_help_is_laid_out_as_the_contract_says() {
    let contract = contract();
    let layout = &contract["help"]["command"];
    for command in Proptastic::COMMANDS {
        let asked = proptastic(&words(&format!("{} --help", command.name)), &[]);
        assert_eq!(asked.status.code(), Some(0), "{}", command.name);
        let help = String::from_utf8_lossy(&asked.stdout).into_owned();
        laid_out(&help, layout, ["first", "docs"]);
        let exits = Regex::new(text(&layout["exits"])).unwrap();
        assert!(help.lines().any(|line| exits.is_match(line)), "{help}");
    }
}

/// `help`'s first line matches `layout[first]`, its last `layout[last]`; its sections are lines of
/// their own, in order; and no line is wider than the contract's width.
fn laid_out(help: &str, layout: &Value, [first, last]: [&str; 2]) {
    let lines: Vec<&str> = help.lines().collect();
    let starts = Regex::new(text(&layout[first])).unwrap();
    let ends = Regex::new(text(&layout[last])).unwrap();
    assert!(starts.is_match(lines[0]), "{}: {}", layout[first], lines[0]);
    assert!(
        ends.is_match(lines[lines.len() - 1]),
        "{}: {help}",
        layout[last]
    );
    let mut from = 0;
    for section in strings(&layout["sections"]) {
        let at = lines[from..].iter().position(|line| *line == section);
        let at = at.unwrap_or_else(|| panic!("no {section} after line {from}: {help}"));
        from += at + 1;
    }
    let width = contract()["help"]["command"]["width"].as_u64().unwrap() as usize;
    for line in &lines {
        assert!(line.chars().count() <= width, "wider than {width}: {line}");
    }
}

/// The places an error case runs in, each made fresh: `{dir}`, a Java project, Gradle's; `{empty}`,
/// a directory with no build in it or above it; `{rust}`, a Cargo package that doesn't depend on
/// proptastic; `{swift}`, a Package.swift alone; `{both}`, a pom.xml beside a package as `{rust}`'s;
/// `{failing}`, a Gradle build whose wrapper fails before any test runs; and
/// `{registered}`, a Gradle build whose manifest has one property.
struct Places {
    root: PathBuf,
}

/// A wrapper that fails at once, as a build that doesn't compile does.
const FAILING: &str = "#!/bin/sh\necho \"Compilation failed\" >&2\nexit 1\n";

/// A manifest of one property, `com.example.SortTest#sortKeepsSize()`, its `forAll` on line 31.
const MANIFEST: &str = r#"{"schema":"proptastic.manifest/v1","edition":"java","properties":[
{"id":"com.example.SortTest#sortKeepsSize()","class":"com.example.SortTest","method":"sortKeepsSize","signature":"sortKeepsSize()","key":"com.example.SortTest#sortKeepsSize()","domains":"lists(integers)","seed":"0x1","seeded":"random","tries":100,"budget":null,"profile":"local","at":{"path":"com/example/SortTest.java","line":31}}
]}
"#;

/// A package's manifest, naming it, with no dependencies.
const PACKAGE: &str = "[package]\nname = \"shop\"\nversion = \"0.1.0\"\nedition = \"2021\"\n";

const PLACES: [(&str, &[(&str, &str)]); 7] = [
    ("dir", &[("settings.gradle.kts", ""), ("gradlew", "")]),
    ("empty", &[]),
    ("rust", &[("Cargo.toml", PACKAGE), ("src/lib.rs", "")]),
    ("swift", &[("Package.swift", "")]),
    (
        "both",
        &[("pom.xml", ""), ("Cargo.toml", PACKAGE), ("src/lib.rs", "")],
    ),
    (
        "failing",
        &[("settings.gradle.kts", ""), ("gradlew", FAILING)],
    ),
    (
        "registered",
        &[
            ("settings.gradle.kts", ""),
            ("gradlew", FAILING),
            ("build/proptastic/properties.json", MANIFEST),
        ],
    ),
];

impl Places {
    fn new() -> Places {
        let root = std::env::temp_dir().join(format!("proptastic-cases-{}", std::process::id()));
        std::fs::remove_dir_all(&root).ok();
        for (place, files) in PLACES {
            let dir = root.join(place);
            std::fs::create_dir_all(&dir).unwrap();
            for (file, text) in files {
                written(&dir.join(file), text);
            }
        }
        Places {
            root: std::fs::canonicalize(root).unwrap(),
        }
    }

    /// `text` with each place's path in place of its name in braces.
    fn put(&self, text: &str) -> String {
        PLACES.iter().fold(text.to_string(), |text, (place, _)| {
            let path = self.root.join(place).display().to_string();
            text.replace(&format!("{{{place}}}"), &path)
        })
    }
}

/// `text` written to `path`, executable when it's a script.
fn written(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
    #[cfg(unix)]
    if text.starts_with("#!") {
        use std::os::unix::fs::PermissionsExt;
        let executable = std::fs::Permissions::from_mode(0o755);
        std::fs::set_permissions(path, executable).unwrap();
    }
}

impl Drop for Places {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.root).ok();
    }
}

/// Each of the contract's `errorCases`, run as typed: its exit, the `run-failed` event's code and
/// first line, the event's fields, and stderr's `proptastic: ` with the same words.
#[test]
fn each_error_case_ends_as_the_contract_says() {
    let contract = contract();
    let cases = contract["errorCases"].as_array().unwrap();
    assert!(!cases.is_empty(), "the contract has its error cases");
    let places = Places::new();
    let events = events_schema();
    for case in cases {
        let id = text(&case["id"]);
        let args: Vec<String> = strings(&case["args"])
            .iter()
            .map(|arg| places.put(arg))
            .collect();
        let env: Vec<(String, String)> = case["env"]
            .as_object()
            .map(|env| {
                env.iter()
                    .map(|(name, value)| (name.clone(), text(value).to_string()))
                    .collect()
            })
            .unwrap_or_default();
        let run = proptastic(&args, &env);
        let stderr = String::from_utf8_lossy(&run.stderr);
        let exit = run.status.code().map(i64::from);
        assert_eq!(exit, case["exit"].as_i64(), "{id}: {stderr}");
        let event = run_failed(id, &run, &events);
        assert_eq!(event["code"], case["code"], "{id}");
        if let Some(message) = case["message"].as_str() {
            assert_eq!(text(&event["message"]), places.put(message), "{id}");
        }
    }
}

/// The events schema, as the files' crate keeps its copy at the pin's hash.
fn events_schema() -> jsonschema::Validator {
    let schema = read("crates/proptastic-files/tests/schema/events-v1.json");
    jsonschema::validator_for(&serde_json::from_str(&schema).unwrap()).unwrap()
}

/// The `run-failed` event that ends `run`'s stdout, the events schema's, and with the words stderr
/// has. Before it chose an edition the CLI names none (decision 68).
fn run_failed(id: &str, run: &Output, events: &jsonschema::Validator) -> Value {
    let stdout = String::from_utf8_lossy(&run.stdout);
    let last = stdout.lines().last();
    let event: Value = serde_json::from_str(last.unwrap_or_default())
        .unwrap_or_else(|error| panic!("{id}: no event on stdout ({error}): {stdout}"));
    let wrong: Vec<String> = events.iter_errors(&event).map(|e| e.to_string()).collect();
    assert!(wrong.is_empty(), "{id}: {event}: {wrong:#?}");
    assert_eq!(event["schema"], "proptastic.events/v1", "{id}");
    assert_eq!(event["reason"], "run-failed", "{id}");
    let exit = run.status.code().map(i64::from);
    assert_eq!(event["exitCode"].as_i64(), exit, "{id}");
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert_eq!(text(&event["rendered"]), stderr, "{id}");
    assert!(stderr.starts_with("proptastic: "), "{id}: {stderr}");
    for help in event["help"].as_array().unwrap() {
        assert!(help["command"].is_string(), "{id}");
        let applicability = text(&help["applicability"]);
        let known = ["exact", "placeholders", "maybe"];
        assert!(known.contains(&applicability), "{id}: {applicability}");
    }
    event
}

/// The case of the contract's counterexamples section that `what` names, for a failure's message.
fn what(entry: &Value) -> String {
    format!("{} ({})", text(&entry["what"]), entry)
}

#[test]
fn each_golden_id_is_the_one_a_saved_counterexample_gets() {
    let contract = contract();
    let golden = contract["counterexamples"]["ids"]["golden"]
        .as_array()
        .unwrap();
    assert!(!golden.is_empty(), "the contract has its golden ids");
    for entry in golden {
        let choices = text(&entry["choices"]);
        let file = format!("seed=1\nchoices={choices}\n");
        let saved = counterexamples::parse(&file, Path::new("golden.txt")).unwrap();
        let property = text(&entry["property"]);
        assert_eq!(
            saved.id_or_computed(property),
            text(&entry["id"]),
            "{}",
            what(entry)
        );
        assert_eq!(saved.choices.to_string(), choices, "{}", what(entry));
        let kept = format!("id={}\n{file}", text(&entry["id"]));
        let saved = counterexamples::parse(&kept, Path::new("golden.txt")).unwrap();
        assert_eq!(saved.id_or_computed("renamed#since()"), text(&entry["id"]));
    }
}

/// The `.gitignore` the CLI writes when it makes `.proptastic/` is the contract's `gitignore`
/// store's, byte for byte, as the Java library's is (decision 97).
#[test]
fn the_folders_gitignore_is_the_contracts() {
    let contract = contract();
    let stores = contract["stores"].as_array().unwrap();
    let store = stores
        .iter()
        .find(|store| text(&store["store"]) == "gitignore")
        .unwrap();
    let path = format!("{}/.gitignore", proptastic_cli::folder::NAME);
    assert_eq!(text(&store["path"]), path);
    assert_eq!(text(&store["text"]), proptastic_cli::folder::GITIGNORE);
}

/// Each golden name is the one the CLI finds every file or folder named after its property by
/// (decision 90): a counterexample's file, an event's, and a corpus's folder. The CLI never names a
/// search's kept inputs' folder, which fuzz's worker keeps, but the contract lists it with the rest.
#[test]
fn each_golden_name_is_every_stores() {
    let contract = contract();
    let names = &contract["names"];
    let uses: std::collections::BTreeMap<&str, &str> = names["uses"]
        .as_array()
        .unwrap()
        .iter()
        .map(|use_| (text(&use_["store"]), text(&use_["path"])))
        .collect();
    assert_eq!(
        uses.keys().copied().collect::<Vec<_>>(),
        ["corpus", "counterexamples", "events", "fuzz"]
    );
    let golden = names["golden"].as_array().unwrap();
    assert!(!golden.is_empty(), "the contract has its golden names");
    let dir = Path::new("build");
    for entry in golden {
        let property = text(&entry["property"]);
        let name = text(&entry["name"]);
        assert_eq!(proptastic_files::name(property), name, "{}", what(entry));
        let named = |store: &str| uses[store].replace("<name>", name);
        let found = counterexamples::file(dir, property);
        assert_eq!(
            found.strip_prefix(dir).unwrap(),
            Path::new(&named("counterexamples"))
        );
        let found = proptastic_files::events::file(dir, property);
        assert_eq!(
            found.strip_prefix(dir).unwrap(),
            Path::new(&named("events"))
        );
        let found = corpus::dir(Path::new(corpus::DIR), property);
        assert_eq!(format!("{}/", found.display()), named("corpus"));
    }
}

#[test]
fn each_golden_corpus_name_is_the_one_an_entry_gets() {
    let contract = contract();
    let golden = contract["counterexamples"]["corpusNames"]["golden"]
        .as_array()
        .unwrap();
    assert!(!golden.is_empty(), "the contract has its golden names");
    for entry in golden {
        let choices = Choices::parse(text(&entry["choices"])).unwrap();
        let name = format!("{}.txt", corpus::hash(&choices));
        assert_eq!(name, text(&entry["name"]), "{}", what(entry));
    }
}

#[test]
fn each_choices_example_is_read_and_written_back_and_each_refused_text_refused() {
    let contract = contract();
    let section = &contract["counterexamples"]["choices"];
    let examples = section["examples"].as_array().unwrap();
    assert!(!examples.is_empty(), "the contract has its examples");
    for example in examples {
        let given = text(&example["text"]);
        let read = Choices::parse(given).unwrap_or_else(|error| panic!("{example}: {error}"));
        let values: Vec<String> = read.choices().iter().map(|c| c.value.to_string()).collect();
        let bounds: Vec<String> = read.choices().iter().map(|c| c.bound.to_string()).collect();
        assert_eq!(values, strings(&example["values"]), "{example}");
        assert_eq!(bounds, strings(&example["bounds"]), "{example}");
        let writes = example["writes"].as_str().unwrap_or(given);
        assert_eq!(read.to_string(), writes, "{example}");
        assert_eq!(read.text(), given, "the text as written, which ids hash");
    }
    let refused = strings(&section["refused"]);
    assert!(!refused.is_empty(), "the contract has texts it refuses");
    for given in refused {
        assert!(Choices::parse(&given).is_err(), "{given:?} is refused");
        let file = format!("id=c00000000\nseed=1\nchoices={given}\n");
        let saved = counterexamples::parse(&file, Path::new("refused.txt"));
        assert!(saved.is_err(), "a counterexample with {given:?} is refused");
        let entry = format!("proptastic.corpus/v1\nchoices={given}\n");
        assert_eq!(corpus::entry("refused", &entry), None, "{given:?}");
    }
}

/// A Maven build whose stand-in wrapper writes what `sample-maven`'s first real run wrote, as if it
/// ran now, and fails as that run did: its directory.
#[cfg(unix)]
fn replayed(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("proptastic-formats-{}-{name}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    let run = repository().join("crates/proptastic-cli/tests/fixtures/sample-maven/first");
    let wrapper = format!(
        "#!/bin/sh\nmkdir -p target/proptastic\ncp -R '{}'/. target/proptastic/\n\
         for e in target/proptastic/events/*.json; do\n  \
         sed 's/\"started\":\"[^\"]*\"/\"started\":\"2999-01-01T00:00:00.000Z\"/' \"$e\" > \"$e.new\"\n  \
         mv \"$e.new\" \"$e\"\ndone\nexit 1\n",
        run.display()
    );
    written(&dir.join("pom.xml"), "<project/>\n");
    written(&dir.join("mvnw"), &wrapper);
    std::fs::canonicalize(dir).unwrap()
}

/// `run --format=agent` on the sample's first run, line by line, as `output.agent`'s head, an
/// entry for each failure and its tail say; and a pass as `passed` says, without rules or fence.
#[test]
#[cfg(unix)]
fn the_agent_format_is_the_contracts() {
    let agent = &contract()["output"]["agent"];
    let dir = replayed("agent");
    let args = vec![
        "run".to_string(),
        dir.display().to_string(),
        "--format=agent".to_string(),
    ];
    let run = proptastic(&args, &[]);
    assert_eq!(run.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&run.stdout).into_owned();
    let lines: Vec<&str> = stdout.lines().collect();
    let mut at = follows(&lines, 0, &agent["head"], &stdout);
    let mut entries = 0;
    while lines.get(at).is_some_and(|line| line.is_empty()) {
        at = follows(&lines, at, &agent["entry"], &stdout);
        entries += 1;
    }
    at = follows(&lines, at, &agent["tail"], &stdout);
    assert_eq!(at, lines.len(), "nothing after the fence: {stdout}");
    assert_eq!(entries, 1, "one failure, one entry: {stdout}");
    let head: Vec<&str> = agent["passed"]["head"]
        .as_array()
        .unwrap()
        .iter()
        .map(text)
        .collect();
    let passed: Vec<Value> = agent["head"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|part| head.contains(&text(&part["name"])))
        .cloned()
        .collect();
    let pass = "proptastic: PASS · 0 failed, 1 passed of 1 property\nran: ./mvnw test\n";
    let pass_lines: Vec<&str> = pass.lines().collect();
    assert_eq!(follows(&pass_lines, 0, &Value::Array(passed), pass), 2);
    std::fs::remove_dir_all(dir).ok();
}

/// Every line `run --format=jsonl` writes is an event of the schema, `run-started` first and
/// `run-finished` last.
#[test]
#[cfg(unix)]
fn every_line_of_jsonl_is_an_event_the_schema_describes() {
    let dir = replayed("jsonl");
    let args = vec![
        "run".to_string(),
        dir.display().to_string(),
        "--format=jsonl".to_string(),
    ];
    let run = proptastic(&args, &[]);
    assert_eq!(run.status.code(), Some(1));
    let events = events_schema();
    let stdout = String::from_utf8_lossy(&run.stdout).into_owned();
    let reasons: Vec<String> = stdout
        .lines()
        .map(|line| {
            let event: Value = serde_json::from_str(line).unwrap();
            let wrong: Vec<String> = events.iter_errors(&event).map(|e| e.to_string()).collect();
            assert!(wrong.is_empty(), "{event}: {wrong:#?}");
            text(&event["reason"]).to_string()
        })
        .collect();
    assert_eq!(reasons.first().map(String::as_str), Some("run-started"));
    assert_eq!(reasons.last().map(String::as_str), Some("run-finished"));
    assert_eq!(reasons.len(), 7, "{stdout}");
    std::fs::remove_dir_all(dir).ok();
}

/// The lines of `lines` from `at` that `parts` describe, each a pattern with how often it repeats
/// (`?`, `*`, `+`, or once): where the next line after them is.
fn follows(lines: &[&str], mut at: usize, parts: &Value, all: &str) -> usize {
    for part in parts.as_array().unwrap() {
        let pattern = Regex::new(text(&part["pattern"])).unwrap();
        let name = text(&part["name"]);
        let (least, most) = match part["repeat"].as_str() {
            Some("?") => (0, 1),
            Some("*") => (0, usize::MAX),
            Some("+") => (1, usize::MAX),
            _ => (1, 1),
        };
        let mut seen = 0;
        while seen < most && lines.get(at).is_some_and(|line| pattern.is_match(line)) {
            at += 1;
            seen += 1;
        }
        assert!(seen >= least, "{name} at line {}: {all}", at + 1);
    }
    at
}

/// The JSON report a run writes by default (decision 76) is `proptastic.report/v1`, each property's
/// event an event of the events schema; a second run compares with the first.
#[test]
#[cfg(unix)]
fn the_json_report_is_the_schemas() {
    let schema = read("crates/proptastic-files/tests/schema/report-v1.json");
    let report = jsonschema::validator_for(&serde_json::from_str(&schema).unwrap()).unwrap();
    let events = events_schema();
    let dir = replayed("report");
    let args = vec!["run".to_string(), dir.display().to_string()];
    for _ in 0..2 {
        let run = proptastic(&args, &[]);
        assert_eq!(run.status.code(), Some(1));
    }
    let written = dir.join("target/proptastic/report/report.json");
    let value: Value = serde_json::from_str(&std::fs::read_to_string(&written).unwrap()).unwrap();
    let wrong: Vec<String> = report.iter_errors(&value).map(|e| e.to_string()).collect();
    assert!(wrong.is_empty(), "{value:#}: {wrong:#?}");
    let properties = value["properties"].as_array().unwrap();
    assert_eq!(properties.len(), 5);
    for property in properties {
        let wrong: Vec<String> = events
            .iter_errors(&property["event"])
            .map(|e| e.to_string())
            .collect();
        assert!(wrong.is_empty(), "{}: {wrong:#?}", property["id"]);
    }
    assert_eq!(value["totals"]["failed"], 1);
    assert_eq!(value["changes"]["newlyFailing"], serde_json::json!([]));
    std::fs::remove_dir_all(dir).ok();
}
