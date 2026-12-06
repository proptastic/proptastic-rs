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
    assert_eq!(
        line("cargo test -p bank --lib -- --exact t", "0x5eed"),
        "PROPTASTIC_SEED=0x5eed cargo test -p bank --lib -- --exact t"
    );
    assert_eq!(
        line("proptastic run --only='bank t'", "0x5eed"),
        "proptastic run --only='bank t' --seed=0x5eed"
    );
    assert_eq!(
        line(
            "./gradlew proptasticRun -Pproptastic.only='bank t'",
            "0x5eed"
        ),
        "./gradlew proptasticRun -Pproptastic.only='bank t' -Pproptastic.seed=0x5eed"
    );
    assert_eq!(
        line("mvn proptastic:run -Dproptastic.only='bank t'", "0x1"),
        "mvn proptastic:run -Dproptastic.only='bank t' -Dproptastic.seed=0x1"
    );
    // Only the CLI's own command takes `--seed`.
    assert_eq!(
        line("proptastics run", "0x1"),
        "PROPTASTIC_SEED=0x1 proptastics run"
    );
}
