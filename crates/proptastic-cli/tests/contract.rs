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
//! golden corpus entry's name; each golden replay token; and each of the choices' text examples read and written back, and
//! each text it refuses refused.
#![expect(
    clippy::unwrap_used,
    reason = "a helper here asserts as the tests it serves do: a value that isn't there fails the test"
)]

use std::collections::BTreeSet;
use std::path::Path;

use proptastic_cli::Proptastic;
use proptastic_cli::doctor::Check;
use proptastic_cli::failure::Code;
use proptastic_files::choices::Choices;
use proptastic_files::token::Token;
use proptastic_files::{corpus, counterexamples};
use regex::Regex;
use serde_json::Value;
use sha2::Digest;
use tastic_cli::commands::{self, Declaring, Kind};

#[path = "contract/reading.rs"]
mod reading;
use reading::{contract, pin, read, strings, text};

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
    for script in ["contract.mjs", "docs-check.mjs"] {
        let sum = format!(
            "{:x}",
            sha2::Sha256::digest(read(&format!("contract/{script}")))
        );
        assert_eq!(
            pin["scripts"][script], sum,
            "contract/{script} isn't the script contract/pin.json pins: move it with just \
             pin-contract, never edit the copy"
        );
    }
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

/// What `doctor` looks for, in the contract's order, each broken or to improve as it says.
#[test]
fn doctors_checks_are_the_contracts() {
    let contract = contract();
    let listed = contract["output"]["doctor"]["checks"].as_array().unwrap();
    let listed: Vec<(&str, bool)> = listed
        .iter()
        .map(|check| (text(&check["id"]), check["level"] == "broken"))
        .collect();
    let checks: Vec<(&str, bool)> = Check::ALL
        .iter()
        .map(|check| (check.id(), check.broken()))
        .collect();
    assert_eq!(checks, listed);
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
        if let Some(value) = listed.get("withValue") {
            let given = format!("{name}={}", text(&value["value"]));
            assert!(option.help.contains(&given), "{name}'s help: {given}");
            let sets = format!("Sets {}", text(&value["sets"]));
            assert!(option.help.ends_with(&sets), "{name}'s help: {sets}");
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

/// Each golden replay token is the one its input gets and is read back to its values, and each text
/// the contract refuses is refused (decision 226).
#[test]
fn each_golden_token_is_the_one_an_input_gets_and_each_refused_text_refused() {
    let contract = contract();
    let section = &contract["counterexamples"]["tokens"];
    let golden = section["golden"].as_array().unwrap();
    assert!(!golden.is_empty(), "the contract has its golden tokens");
    for entry in golden {
        let choices = Choices::parse(text(&entry["choices"])).unwrap();
        let (property, given) = (text(&entry["property"]), text(&entry["token"]));
        let made = Token::of(property, &choices, entry["tzdb"].as_str()).unwrap();
        assert_eq!(made.to_string(), given, "{}", what(entry));
        let read = Token::parse(given).unwrap_or_else(|| panic!("{}", what(entry)));
        assert_eq!(read, made, "{}", what(entry));
        assert_eq!(read.tzdb(), entry["tzdb"].as_str(), "{}", what(entry));
        assert!(read.fits(property, choices.choices()), "{}", what(entry));
    }
    let refused = strings(&section["refused"]);
    assert!(!refused.is_empty(), "the contract has tokens it refuses");
    for given in refused {
        assert_eq!(Token::parse(&given), None, "{given:?} is refused");
    }
}

/// The `.gitignore` the CLI writes when it makes `.proptastic/` is the contract's `gitignore`
/// store's, byte for byte, as the Java library's is (decisions 97, 175).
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
