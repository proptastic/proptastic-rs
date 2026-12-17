//! The tests here that start a process or wait on the clock: the end-to-end tier, which the
//! unit tier skips (`cargo xtask tiers`).

use super::*;

#[test]
fn help_asked_for_is_on_stdout_and_exits_0() {
    let asked = answer(&words("--help"), &quiet());
    assert_eq!(asked.exit, 0);
    assert!(
        asked
            .stdout
            .starts_with("proptastic 1.2.0: finds the inputs your code gets wrong.\n")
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
    for value in ["often", "0s", "PT0S", "-PT10S"] {
        assert_eq!(
            said("PROPTASTIC_HEARTBEAT", value),
            format!(
                "proptastic: PROPTASTIC_HEARTBEAT is {value}, which proptastic doesn't take: it \
                 takes a duration, such as 30s or PT30S, or 0 for none. To run without it:\n  \
                 unset PROPTASTIC_HEARTBEAT\n"
            )
        );
    }
    for value in ["0", "10s", "PT10S", "pt1m"] {
        let heard = said("PROPTASTIC_HEARTBEAT", value);
        assert!(!heard.contains("PROPTASTIC_HEARTBEAT"), "{value}: {heard}");
    }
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
        "proptastic 1.2.0\n"
    );
    assert_eq!(
        answer(&words("-V"), &quiet()),
        answer(&words("--version"), &quiet())
    );
}
