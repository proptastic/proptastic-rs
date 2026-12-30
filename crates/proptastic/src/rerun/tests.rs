use std::panic::Location;

use super::*;

/// The identity of the test at `path` in the test binary `binary`.
fn test_at(path: &str, binary: Option<&str>) -> Identity {
    Identity::of(Some(path), None, binary, Location::caller()).unwrap()
}

#[test]
fn cargo_runs_the_one_test_in_its_own_test_binary() {
    for (binary, path, expected) in [
        (
            "bank",
            "account::tests::sorts",
            "cargo test -p bank --lib -- --exact account::tests::sorts",
        ),
        (
            "bank::transfers",
            "keeps_the_total",
            "cargo test -p bank --test transfers -- --exact keeps_the_total",
        ),
        (
            "bank::bin/teller",
            "tests::prints",
            "cargo test -p bank --bin teller -- --exact tests::prints",
        ),
        (
            "bank-core::example/tour",
            "tests::tours",
            "cargo test -p bank-core --example tour -- --exact tests::tours",
        ),
        (
            "bank::bench/sums",
            "sums",
            "cargo test -p bank --bench sums -- --exact sums",
        ),
        (
            "bank::bins/teller",
            "t",
            "cargo test -p bank --test bins/teller -- --exact t",
        ),
    ] {
        let identity = test_at(path, Some(binary));
        assert_eq!(
            command(&identity, None, false).as_deref(),
            Some(expected),
            "{binary}"
        );
    }
}

#[test]
fn nextest_selects_the_test_by_its_binary_id_and_its_exact_path() {
    let identity = test_at("account::tests::sorts", Some("bank::bin/teller"));
    assert_eq!(
        command(&identity, None, true).as_deref(),
        Some("cargo nextest run -E 'binary_id(bank::bin/teller) & test(=account::tests::sorts)'")
    );
}

#[test]
fn without_a_binary_id_or_a_test_s_path_there_is_no_command() {
    assert_eq!(command(&test_at("tests::sorts", None), None, false), None);
    assert_eq!(command(&test_at("tests::sorts", None), None, true), None);
    let own = Identity::of(
        Some("main"),
        Some("sorts"),
        Some("bank"),
        Location::caller(),
    )
    .unwrap();
    assert_eq!(command(&own, None, false), None);
    assert_eq!(command(&own, None, true), None);
}

#[test]
fn under_the_cli_the_command_is_the_cli_s_on_any_host() {
    let identity = test_at("account::tests::sorts", Some("bank"));
    let cli = "proptastic run --only='bank account::tests::sorts'";
    assert_eq!(
        command(&identity, Some("proptastic"), false).as_deref(),
        Some(cli)
    );
    assert_eq!(
        command(&identity, Some("proptastic"), true).as_deref(),
        Some(cli)
    );
    // A property that names itself, where cargo can't select it, is still the CLI's to run.
    let own = Identity::of(Some("main"), Some("sorts"), None, Location::caller()).unwrap();
    assert_eq!(
        command(&own, Some("proptastic"), false).as_deref(),
        Some("proptastic run --only='sorts'")
    );
}

#[test]
fn under_a_build_plugin_the_command_is_the_plugin_s() {
    let identity = test_at("tests::sorts", Some("bank"));
    assert_eq!(
        command(
            &identity,
            Some("./gradlew proptasticRun -Pproptastic."),
            false
        )
        .as_deref(),
        Some("./gradlew proptasticRun -Pproptastic.only='bank tests::sorts'")
    );
    assert_eq!(
        command(&identity, Some("mvn proptastic:run -Dproptastic."), true).as_deref(),
        Some("mvn proptastic:run -Dproptastic.only='bank tests::sorts'")
    );
}

#[test]
fn any_other_commands_leave_the_host_s_own() {
    let identity = test_at("tests::sorts", Some("bank"));
    let cargo = Some("cargo test -p bank --lib -- --exact tests::sorts");
    for commands in [
        "proptastic-next",
        "-Pproptastic.",
        " -Pproptastic.",
        "gradle -Pproptastic.x",
        "gradle-Pproptastic.",
        "mvn -Xproptastic.",
    ] {
        assert_eq!(
            command(&identity, Some(commands), false).as_deref(),
            cargo,
            "{commands}"
        );
    }
}

#[test]
fn a_plugin_s_command_is_something_a_space_then_its_prefix() {
    assert!(is_plugin("g -Pproptastic."));
    assert!(is_plugin("./mvnw -pl core proptastic:run -Dproptastic."));
    assert!(!is_plugin(" -Pproptastic."));
    assert!(!is_plugin("\tg -Pproptastic."));
    assert!(!is_plugin("g-Pproptastic."));
    assert!(!is_plugin("g -Pproptastic"));
}

#[test]
fn the_seed_goes_where_each_command_takes_it() {
    let none = Shaping::default();
    assert_eq!(
        line("cargo test -p bank --lib -- --exact t", "0x5eed", &none),
        "PROPTASTIC_SEED=0x5eed cargo test -p bank --lib -- --exact t"
    );
    assert_eq!(
        line("proptastic run --only='bank t'", "0x5eed", &none),
        "proptastic run --only='bank t' --seed=0x5eed"
    );
    assert_eq!(
        line(
            "./gradlew proptasticRun -Pproptastic.only='bank t'",
            "0x5eed",
            &none
        ),
        "./gradlew proptasticRun -Pproptastic.only='bank t' -Pproptastic.seed=0x5eed"
    );
    assert_eq!(
        line(
            "mvn proptastic:run -Dproptastic.only='bank t'",
            "0x1",
            &none
        ),
        "mvn proptastic:run -Dproptastic.only='bank t' -Dproptastic.seed=0x1"
    );
    // Only the CLI's own command takes `--seed`.
    assert_eq!(
        line("proptastics run", "0x1", &none),
        "PROPTASTIC_SEED=0x1 proptastics run"
    );
}

/// The settings `variables` give, as a run's environment sets them.
fn shaping(variables: &[(&str, &str)]) -> Shaping {
    Shaping::read(&|name| {
        variables
            .iter()
            .find(|(variable, _)| *variable == name)
            .map(|(_, value)| (*value).to_string())
    })
}

/// The settings a failure at try 6,865 of 20,000 was found under (decision 142), in an order of
/// their own.
const SHAPED: [(&str, &str); 4] = [
    ("PROPTASTIC_INCOMPLETE", "fail"),
    ("PROPTASTIC_CERTAINTY", "0.001"),
    ("PROPTASTIC_PROFILE", "Nightly"),
    ("PROPTASTIC_TRIES", "20000"),
];

/// cargo's command, which takes settings as variables.
const CARGO: &str = "cargo test -p bank --lib -- --exact t";

/// A run that set its tries is rerun with them, or a failure at try 6,865 of 20,000 is never
/// reached: on cargo's line each setting that shaped the run is a variable after the seed, in the
/// contract's order whatever the environment's.
#[test]
fn cargo_s_line_keeps_the_settings_that_shaped_the_run() {
    assert_eq!(
        line(CARGO, "0x5eed", &shaping(&[("PROPTASTIC_TRIES", "20000")])),
        format!("PROPTASTIC_SEED=0x5eed PROPTASTIC_TRIES=20000 {CARGO}")
    );
    assert_eq!(
        line(CARGO, "0x5eed", &shaping(&SHAPED)),
        format!(
            "PROPTASTIC_SEED=0x5eed PROPTASTIC_TRIES=20000 PROPTASTIC_PROFILE=nightly \
             PROPTASTIC_CERTAINTY=0.001 PROPTASTIC_INCOMPLETE=fail {CARGO}"
        )
    );
}

/// The CLI's and a plugin's lines take the tries and the profile as options, the rest as
/// variables.
#[test]
fn the_commands_lines_take_the_tries_and_the_profile_as_options() {
    let cli = "proptastic run --only='bank t'";
    assert_eq!(
        line(cli, "0x5eed", &shaping(&[("PROPTASTIC_TRIES", "20000")])),
        format!("{cli} --seed=0x5eed --tries=20000")
    );
    assert_eq!(
        line(cli, "0x5eed", &shaping(&SHAPED)),
        format!(
            "PROPTASTIC_CERTAINTY=0.001 PROPTASTIC_INCOMPLETE=fail {cli} --seed=0x5eed \
             --tries=20000 --profile=nightly"
        )
    );
    let gradle = "./gradlew :core:proptasticRun -Pproptastic.only='bank t'";
    assert_eq!(
        line(gradle, "0x5eed", &shaping(&SHAPED)),
        format!(
            "PROPTASTIC_CERTAINTY=0.001 PROPTASTIC_INCOMPLETE=fail {gradle} \
             -Pproptastic.seed=0x5eed -Pproptastic.tries=20000 -Pproptastic.profile=nightly"
        )
    );
    let maven = "./mvnw -pl core proptastic:run -Dproptastic.only='bank t'";
    assert_eq!(
        line(maven, "0x5eed", &shaping(&[("PROPTASTIC_TRIES", "0")])),
        format!("{maven} -Dproptastic.seed=0x5eed -Dproptastic.tries=0")
    );
}

/// What the seed reproduces without is left out: the budget, shrinking, redraws, the corpus's
/// directory; and a blank setting, which counts as not set.
#[test]
fn settings_the_seed_doesn_t_need_are_left_out() {
    let left_out = shaping(&[
        ("PROPTASTIC_BUDGET", "2s"),
        ("PROPTASTIC_SHRINK", "false"),
        ("PROPTASTIC_REDRAWS", "0"),
        ("PROPTASTIC_CORPUS", "/tmp/ci-corpus"),
        ("PROPTASTIC_TRIES", "  "),
    ]);
    assert_eq!(left_out, Shaping::default());
    assert_eq!(
        line(CARGO, "0x5eed", &left_out),
        format!("PROPTASTIC_SEED=0x5eed {CARGO}")
    );
}

/// A value the shell would split or expand is quoted, so the line runs as printed; one it reads
/// as typed is trimmed and left bare.
#[test]
fn a_value_the_shell_would_read_otherwise_is_quoted() {
    let quoted = shaping(&[("PROPTASTIC_CERTAINTY", " 1e-3 $x' ")]);
    assert_eq!(
        line(CARGO, "0x5eed", &quoted),
        format!("PROPTASTIC_SEED=0x5eed PROPTASTIC_CERTAINTY='1e-3 $x'\\''' {CARGO}")
    );
    for plain in ["aZ09._+-", " 1E-3 "] {
        assert_eq!(
            line(
                CARGO,
                "0x5eed",
                &shaping(&[("PROPTASTIC_CERTAINTY", plain)])
            ),
            format!(
                "PROPTASTIC_SEED=0x5eed PROPTASTIC_CERTAINTY={} {CARGO}",
                plain.trim()
            )
        );
    }
    for other in ["1/2", "a b", "a\\b", "x;y", "a=b"] {
        assert_eq!(
            line(CARGO, "0x5eed", &shaping(&[("PROPTASTIC_TRIES", other)])),
            format!("PROPTASTIC_SEED=0x5eed PROPTASTIC_TRIES='{other}' {CARGO}")
        );
    }
}

#[test]
fn a_replay_line_is_the_command_with_its_token_or_the_variable_alone() {
    let token = "pt1_50f2b393_1";
    assert_eq!(replay(None, token), "PROPTASTIC_REPLAY=pt1_50f2b393_1");
    assert_eq!(
        replay(Some("cargo test sorts"), token),
        "PROPTASTIC_REPLAY=pt1_50f2b393_1 cargo test sorts"
    );
    assert_eq!(
        replay(Some("proptastic run --only=sorts"), token),
        "proptastic run --only=sorts --replay=pt1_50f2b393_1"
    );
}
