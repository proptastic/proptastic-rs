use std::collections::{BTreeSet, HashMap};

use super::*;

/// The settings from these variables alone.
fn with(variables: &[(&str, &str)]) -> Result<Settings, String> {
    let map: HashMap<String, String> = variables
        .iter()
        .map(|(name, value)| ((*name).to_string(), (*value).to_string()))
        .collect();
    Settings::read(&|name| map.get(name).cloned())
}

fn set(variables: &[(&str, &str)]) -> Settings {
    with(variables).unwrap()
}

fn error(variables: &[(&str, &str)]) -> String {
    with(variables).unwrap_err()
}

#[test]
fn every_setting_has_its_default_when_none_is_set() {
    let settings = set(&[]);
    let defaults = Settings {
        seed: None,
        tries: None,
        shrink: true,
        redraws: 20,
        profile: Profile::Local,
        budget: None,
        replay: true,
        token: None,
        dir: None,
        corpus: Some(PathBuf::from(".proptastic").join("corpus")),
        corpus_record: false,
        corpus_rekey: false,
        fuzz_keep: 1_000,
        models: PathBuf::from("models"),
        tlc: None,
        model_unavailable_skip: true,
        statistics: false,
        tokens: false,
        certainty: 1e-9,
        incomplete_fails: false,
        names_numbers: true,
        color: Color::Auto,
        colours: false,
        explain: false,
        agent: false,
        commands: None,
        events: true,
        log: None,
        mutant: None,
        corpus_matrix: None,
        shaping: Shaping::default(),
        width: 100,
        fuzz: None,
    };
    assert_eq!(settings, defaults);
}

/// The contract's settings, its `PROPTASTIC_*` variables, in its order.
fn the_contracts() -> Vec<String> {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contract/v1.json");
    let contract: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    contract["settings"]["variables"]
        .as_array()
        .unwrap()
        .iter()
        .map(|setting| setting["variable"].as_str().unwrap().to_string())
        .collect()
}

/// The settings read each of the contract's variables, and no other of proptastic's.
#[test]
fn the_settings_read_the_contracts_variables() {
    let asked = std::cell::RefCell::new(BTreeSet::new());
    Settings::read(&|name| {
        asked.borrow_mut().insert(name.to_string());
        None
    })
    .unwrap();
    let ours: BTreeSet<String> = asked
        .into_inner()
        .into_iter()
        .filter(|name| name.starts_with("PROPTASTIC_"))
        .collect();
    let contracts: BTreeSet<String> = the_contracts().into_iter().collect();
    assert_eq!(ours, contracts);
}

#[test]
fn a_blank_setting_counts_as_not_set() {
    let names = the_contracts();
    for blank in ["", " ", "\t \n"] {
        let variables: Vec<(&str, &str)> =
            names.iter().map(|name| (name.as_str(), blank)).collect();
        assert_eq!(set(&variables), set(&[]), "{blank:?}");
    }
}

/// Every setting set, and the width.
const EVERY: [(&str, &str); 29] = [
    ("PROPTASTIC_SEED", "0x5eed"),
    ("PROPTASTIC_TRIES", "7"),
    ("PROPTASTIC_SHRINK", "false"),
    ("PROPTASTIC_REDRAWS", "0"),
    ("PROPTASTIC_PROFILE", "nightly"),
    ("PROPTASTIC_BUDGET", "2s"),
    ("PROPTASTIC_REPLAY", "false"),
    ("PROPTASTIC_DIR", "out/proptastic"),
    ("PROPTASTIC_CORPUS", "kept"),
    ("PROPTASTIC_CORPUS_RECORD", "false"),
    ("PROPTASTIC_CORPUS_REKEY", "true"),
    ("PROPTASTIC_FUZZ_KEEP", "0"),
    ("PROPTASTIC_MODELS", "specs"),
    ("PROPTASTIC_TLC", "tla2tools.jar"),
    ("PROPTASTIC_MODEL_UNAVAILABLE_SKIP", "off"),
    ("PROPTASTIC_TOKENS", "on"),
    ("PROPTASTIC_STATISTICS", "on"),
    ("PROPTASTIC_CERTAINTY", "0.001"),
    ("PROPTASTIC_INCOMPLETE", "fail"),
    ("PROPTASTIC_COLOR", "never"),
    ("PROPTASTIC_NUMBERS", "decimal"),
    ("PROPTASTIC_EXPLAIN", "true"),
    ("PROPTASTIC_AGENT", "1"),
    ("PROPTASTIC_COMMANDS", "proptastic"),
    ("PROPTASTIC_EVENTS", "false"),
    ("PROPTASTIC_LOG", "runs.tsv"),
    ("PROPTASTIC_MUTANT", "m855c8e3c"),
    ("PROPTASTIC_CORPUS_MATRIX", "matrix.tsv"),
    ("COLUMNS", "120"),
];

/// The settings that shaped a run, which a rerun line keeps, as `variables` give them.
fn kept(variables: &[(&str, &str)]) -> Shaping {
    Shaping::read(&|name| {
        let found = variables.iter().find(|(variable, _)| *variable == name);
        found.map(|(_, value)| (*value).to_string())
    })
}

#[test]
fn every_setting_is_read_from_its_variable() {
    let settings = set(&EVERY);
    let expected = Settings {
        seed: Some(0x5eed),
        tries: Some(7),
        shrink: false,
        redraws: 0,
        profile: Profile::Nightly,
        budget: Some(Duration::from_secs(2)),
        replay: false,
        token: None,
        dir: Some("out/proptastic".into()),
        corpus: Some("kept".into()),
        corpus_record: false,
        corpus_rekey: true,
        fuzz_keep: 0,
        models: "specs".into(),
        tlc: Some("tla2tools.jar".into()),
        model_unavailable_skip: false,
        statistics: true,
        tokens: true,
        certainty: 0.001,
        incomplete_fails: true,
        names_numbers: false,
        color: Color::Never,
        colours: false,
        explain: true,
        agent: true,
        commands: Some("proptastic".into()),
        events: false,
        log: Some("runs.tsv".into()),
        mutant: Some("m855c8e3c".into()),
        corpus_matrix: Some("matrix.tsv".into()),
        shaping: kept(&EVERY),
        width: 120,
        fuzz: None,
    };
    assert_eq!(settings, expected);
}

#[test]
fn a_switch_is_off_only_when_it_says_false() {
    for name in [
        "PROPTASTIC_SHRINK",
        "PROPTASTIC_REPLAY",
        "PROPTASTIC_EVENTS",
    ] {
        let switched = |value| {
            let settings = set(&[(name, value)]);
            match name {
                "PROPTASTIC_SHRINK" => settings.shrink,
                "PROPTASTIC_REPLAY" => settings.replay,
                _ => settings.events,
            }
        };
        assert!(!switched("false"), "{name}");
        for value in ["true", "0", "off", "FALSE", "yes"] {
            assert!(switched(value), "{name}={value}");
        }
    }
}

#[test]
fn a_switch_that_is_off_by_default_is_on_for_1_true_or_on() {
    for name in [
        "PROPTASTIC_STATISTICS",
        "PROPTASTIC_EXPLAIN",
        "PROPTASTIC_AGENT",
    ] {
        let switched = |value| {
            let settings = set(&[(name, value)]);
            match name {
                "PROPTASTIC_STATISTICS" => settings.statistics,
                "PROPTASTIC_EXPLAIN" => settings.explain,
                _ => settings.agent,
            }
        };
        for value in ["1", "true", "on"] {
            assert!(switched(value), "{name}={value}");
        }
        for value in ["0", "false", "off", "yes", "ON"] {
            assert!(!switched(value), "{name}={value}");
        }
    }
}

#[test]
fn a_whole_number_setting_refuses_what_isnt_one() {
    let concepts = [
        ("PROPTASTIC_TRIES", "how many tries each property makes"),
        ("PROPTASTIC_REDRAWS", REDRAWS),
        ("PROPTASTIC_FUZZ_KEEP", FUZZ_KEEP),
    ];
    for (name, concept) in concepts {
        for value in ["-1", "+5", "1.5", "ten", "1e3", "4294967296", "١"] {
            assert_eq!(
                error(&[(name, value)]),
                format!("proptastic: {name} is {value}, and takes a whole number: {concept}"),
            );
        }
        assert!(with(&[(name, "4294967295")]).is_ok(), "{name}");
    }
}

#[test]
fn the_profile_is_one_of_three() {
    assert_eq!(
        set(&[("PROPTASTIC_PROFILE", "local")]).profile,
        Profile::Local
    );
    assert_eq!(set(&[("PROPTASTIC_PROFILE", "pr")]).profile, Profile::Pr);
    assert_eq!(
        error(&[("PROPTASTIC_PROFILE", "weekly")]),
        "proptastic: PROPTASTIC_PROFILE is weekly, and takes local, pr or nightly: how much a run \
         spends"
    );
    assert!(with(&[("PROPTASTIC_PROFILE", "PR")]).is_err());
}

#[test]
fn the_colour_is_one_of_three() {
    assert_eq!(set(&[("PROPTASTIC_COLOR", "auto")]).color, Color::Auto);
    assert_eq!(set(&[("PROPTASTIC_COLOR", "always")]).color, Color::Always);
    assert_eq!(
        error(&[("PROPTASTIC_COLOR", "blue")]),
        "proptastic: PROPTASTIC_COLOR is blue, and takes auto, always or never: whether what \
         proptastic prints is in colour"
    );
}

#[test]
fn an_unstartable_lean_model_is_skipped_unless_ci_is_set_or_the_switch_says_off() {
    let skips = |variables: &[(&str, &str)]| set(variables).model_unavailable_skip;
    assert!(skips(&[]));
    assert!(skips(&[("CI", " ")]));
    assert!(!skips(&[("CI", "true")]));
    assert!(!skips(&[("PROPTASTIC_MODEL_UNAVAILABLE_SKIP", "off")]));
    assert!(skips(&[("PROPTASTIC_MODEL_UNAVAILABLE_SKIP", "on")]));
    let said_on_in_ci = [("CI", "1"), ("PROPTASTIC_MODEL_UNAVAILABLE_SKIP", "on")];
    assert!(skips(&said_on_in_ci));
    for value in ["true", "false", "1", "0", "ON", "skip"] {
        assert_eq!(
            error(&[("PROPTASTIC_MODEL_UNAVAILABLE_SKIP", value)]),
            format!(
                "proptastic: PROPTASTIC_MODEL_UNAVAILABLE_SKIP is {value}, and takes on or off: \
                 whether a property whose Lean model can't start is skipped rather than failed"
            ),
        );
    }
}

#[test]
fn recording_the_corpus_is_nightly_s_unless_said() {
    assert!(set(&[("PROPTASTIC_PROFILE", "nightly")]).corpus_record);
    assert!(!set(&[("PROPTASTIC_PROFILE", "pr")]).corpus_record);
    assert!(set(&[("PROPTASTIC_CORPUS_RECORD", "true")]).corpus_record);
    let off = set(&[
        ("PROPTASTIC_PROFILE", "nightly"),
        ("PROPTASTIC_CORPUS_RECORD", "false"),
    ]);
    assert!(!off.corpus_record);
    assert_eq!(
        error(&[("PROPTASTIC_CORPUS_RECORD", "yes")]),
        "proptastic: PROPTASTIC_CORPUS_RECORD is yes, and takes true or false: whether each \
         failing input is added to the corpus"
    );
    assert_eq!(
        error(&[("PROPTASTIC_CORPUS_REKEY", "1")]),
        format!("proptastic: PROPTASTIC_CORPUS_REKEY is 1, and takes true or false: {REKEY}")
    );
    assert!(!set(&[("PROPTASTIC_CORPUS_REKEY", "false")]).corpus_rekey);
}

#[test]
fn the_corpus_is_off_or_a_directory() {
    assert_eq!(set(&[("PROPTASTIC_CORPUS", "off")]).corpus, None);
    assert_eq!(
        set(&[("PROPTASTIC_CORPUS", "offline")]).corpus,
        Some(PathBuf::from("offline"))
    );
}

#[test]
fn a_budget_is_a_duration_in_one_unit() {
    let budget = |value| set(&[("PROPTASTIC_BUDGET", value)]).budget.unwrap();
    assert_eq!(budget("500ms"), Duration::from_millis(500));
    assert_eq!(budget("2s"), Duration::from_secs(2));
    assert_eq!(budget("3m"), Duration::from_secs(180));
    assert_eq!(budget("1h"), Duration::from_secs(3_600));
    assert_eq!(budget("0s"), Duration::ZERO);
    for value in [
        "2",
        "s",
        "ms",
        "1.5s",
        "-1s",
        "2 s",
        "1d",
        "2S",
        "2 seconds",
        "1hm",
        "99999999999999999999ms",
        "18446744073709551615h",
    ] {
        assert_eq!(
            error(&[("PROPTASTIC_BUDGET", value)]),
            format!(
                "proptastic: PROPTASTIC_BUDGET is {value}, and takes a duration: 500ms, 2s, 1m, \
                 1h or PT2S: the most time a property may spend trying"
            ),
        );
    }
}

#[test]
fn a_budget_is_an_iso_8601_duration_as_java_reads_one() {
    let budget = |value| set(&[("PROPTASTIC_BUDGET", value)]).budget.unwrap();
    let seconds = Duration::from_secs;
    assert_eq!(budget("PT2S"), seconds(2));
    assert_eq!(budget("pt2s"), seconds(2));
    assert_eq!(budget("Pt2S"), seconds(2));
    assert_eq!(budget(" PT2S "), seconds(2));
    assert_eq!(budget("PT1M30S"), seconds(90));
    assert_eq!(budget("PT1H"), seconds(3_600));
    assert_eq!(budget("PT1H2M3S"), seconds(3_723));
    assert_eq!(budget("P1D"), seconds(86_400));
    assert_eq!(budget("P1DT2H"), seconds(93_600));
    assert_eq!(budget("PT0.5S"), Duration::from_millis(500));
    assert_eq!(budget("PT1,5S"), Duration::from_millis(1_500));
    assert_eq!(budget("PT1.S"), seconds(1));
    assert_eq!(budget("PT0.123456789S"), Duration::from_nanos(123_456_789));
    assert_eq!(budget("PT00002S"), seconds(2));
    assert_eq!(budget("PT0S"), Duration::ZERO);
    assert_eq!(budget("P0D"), Duration::ZERO);
    assert_eq!(budget("+PT2S"), seconds(2));
    assert_eq!(budget("PT+2S"), seconds(2));
    assert_eq!(budget("-PT-2S"), seconds(2));
    assert_eq!(budget("PT2M-30S"), seconds(90));
    assert_eq!(budget("P-1DT25H"), seconds(3_600));
    assert_eq!(budget("PT1M-0.5S"), Duration::from_millis(59_500));
    assert_eq!(budget("PT9223372036854775807S"), seconds(i64::MAX as u64));
}

#[test]
fn a_budget_refuses_what_isnt_iso_8601_or_is_below_zero() {
    for value in [
        "P",
        "PT",
        "P1DT",
        "P1Dt",
        "T2S",
        "2SPT",
        "PT.5S",
        "PTS",
        "PT0.1234567891S",
        "PT1.5M",
        "PT1H1H",
        "PT1M1H",
        "PT2S1M",
        "P1W",
        "P1Y",
        "P1M",
        "PT2H3D",
        "PT 2S",
        "PT2S2",
        "PT\u{ff11}S",
        "PT\u{0661}S",
        "PT+S",
        "PT-S",
        "PT+-2S",
        "PT1_0S",
        "PT2.\u{0665}S",
        "PT2.+5S",
        "PT9223372036854775808S",
        "PT2562047788015216H",
        "P106751991167301D",
        "PT9223372036854775807S1",
        "P1DT9223372036854775807S",
        "PT-1H1M9223372036854775807S",
        "PT-2S",
        "-PT2S",
        "PT-0.5S",
        "P-1D",
    ] {
        assert_eq!(
            error(&[("PROPTASTIC_BUDGET", value)]),
            format!(
                "proptastic: PROPTASTIC_BUDGET is {value}, and takes a duration: 500ms, 2s, 1m, \
                 1h or PT2S: the most time a property may spend trying"
            ),
        );
    }
}

#[test]
fn a_seed_is_0x_and_up_to_16_hex_digits() {
    let seed = |value| set(&[("PROPTASTIC_SEED", value)]).seed.unwrap();
    assert_eq!(seed("0x5eed"), 0x5eed);
    assert_eq!(seed("0X5EED"), 0x5eed);
    assert_eq!(seed(" 0x1 "), 1);
    assert_eq!(seed("0xffffffffffffffff"), u64::MAX);
    assert_eq!(seed("0x0000000000000000"), 0);
    for value in [
        "0x",
        "x5eed",
        "0x5eedz",
        "0x10000000000000000",
        "0x+5",
        "0x-5",
        "5eed",
        "0b101",
        "0x5_eed",
    ] {
        assert!(with(&[("PROPTASTIC_SEED", value)]).is_err(), "{value}");
    }
}

#[test]
fn a_bare_number_is_refused_as_a_seed_with_both_readings() {
    assert_eq!(
        error(&[("PROPTASTIC_SEED", "12345")]),
        "proptastic: PROPTASTIC_SEED is 12345, which isn't a seed. Seeds are 0x and hex digits, as \
         failures print them.\n  PROPTASTIC_SEED=0x12345\n  (or 0x3039, if 12345 was decimal)"
    );
}

#[test]
fn hex_without_0x_is_refused_with_the_seed_it_meant() {
    assert_eq!(
        error(&[("PROPTASTIC_SEED", "5EED")]),
        "proptastic: PROPTASTIC_SEED is 5EED, which isn't a seed. Seeds are 0x and hex digits, as \
         failures print them.\n  PROPTASTIC_SEED=0x5eed"
    );
}

#[test]
fn sixteen_hex_digits_without_0x_are_refused_with_the_seed_they_meant() {
    let said = error(&[("PROPTASTIC_SEED", "ABCDEF0123456789")]);
    assert!(
        said.ends_with("print them.\n  PROPTASTIC_SEED=0xabcdef0123456789"),
        "{said}"
    );
    let said = error(&[("PROPTASTIC_SEED", "ABCDEF01234567890")]);
    assert!(
        said.ends_with("print them.\n  PROPTASTIC_SEED=0x5eed"),
        "{said}"
    );
}

#[test]
fn a_signed_number_isn_t_read_as_decimal() {
    let said = error(&[("PROPTASTIC_SEED", "+5")]);
    assert!(
        said.ends_with("print them.\n  PROPTASTIC_SEED=0x5eed"),
        "{said}"
    );
}

#[test]
fn what_isnt_hex_is_refused_with_an_example_seed() {
    let said = error(&[("PROPTASTIC_SEED", "seed")]);
    assert!(
        said.ends_with("print them.\n  PROPTASTIC_SEED=0x5eed"),
        "{said}"
    );
    let long = "12345678901234567";
    let said = error(&[("PROPTASTIC_SEED", long)]);
    assert!(
        said.ends_with(&format!(
            "PROPTASTIC_SEED=0x5eed\n  (or {:#x}, if {long} was decimal)",
            12_345_678_901_234_567_u64
        )),
        "{said}"
    );
    let longest = "1234567890123456789";
    let said = error(&[("PROPTASTIC_SEED", longest)]);
    assert!(said.contains("was decimal"), "{said}");
    let past = "12345678901234567890";
    let said = error(&[("PROPTASTIC_SEED", past)]);
    assert!(said.ends_with("PROPTASTIC_SEED=0x5eed"), "{said}");
}

#[test]
fn the_tries_are_the_variable_s_then_the_profile_s() {
    assert_eq!(set(&[]).tries(30), 30);
    assert_eq!(set(&[("PROPTASTIC_PROFILE", "pr")]).tries(30), 30);
    assert_eq!(set(&[("PROPTASTIC_PROFILE", "nightly")]).tries(30), 300);
    assert_eq!(
        set(&[("PROPTASTIC_PROFILE", "nightly")]).tries(u32::MAX),
        u32::MAX
    );
    for profile in ["local", "pr", "nightly"] {
        let settings = set(&[("PROPTASTIC_PROFILE", profile), ("PROPTASTIC_TRIES", "3")]);
        assert_eq!(settings.tries(30), 3, "{profile}");
    }
    assert_eq!(set(&[("PROPTASTIC_TRIES", "0")]).tries(30), 0);
}

#[test]
fn a_list_reads_as_a_sentence() {
    assert_eq!(listed(&[]), "");
    assert_eq!(listed(&["a"]), "a");
    assert_eq!(listed(&["a", "b"]), "a or b");
    assert_eq!(listed(&["a", "b", "c"]), "a, b or c");
}

#[test]
fn the_certainty_is_a_chance_above_0_and_at_most_0_05() {
    assert_eq!(set(&[("PROPTASTIC_CERTAINTY", "0.05")]).certainty, 0.05);
    assert_eq!(set(&[("PROPTASTIC_CERTAINTY", "1e-300")]).certainty, 1e-300);
    for refused in ["0", "0.0500001", "-0.01", "often", "NaN"] {
        assert_eq!(
            error(&[("PROPTASTIC_CERTAINTY", refused)]),
            format!(
                "proptastic: PROPTASTIC_CERTAINTY is {refused}, and takes a chance above 0 and at \
                 most 0.05: how often a require call may be wrong, such as 1e-9"
            )
        );
    }
}

#[test]
fn numbers_are_named_or_in_decimal() {
    assert!(set(&[("PROPTASTIC_NUMBERS", "named")]).names_numbers);
    assert!(!set(&[("PROPTASTIC_NUMBERS", "decimal")]).names_numbers);
    assert_eq!(
        error(&[("PROPTASTIC_NUMBERS", "hex")]),
        "proptastic: PROPTASTIC_NUMBERS is hex, and takes named or decimal: how a failure writes \
         a whole number at its type's bound or near a power of two"
    );
}

#[test]
fn an_incomplete_share_is_reported_or_fails() {
    assert!(!set(&[("PROPTASTIC_INCOMPLETE", "report")]).incomplete_fails);
    assert!(set(&[("PROPTASTIC_INCOMPLETE", "fail")]).incomplete_fails);
    assert_eq!(
        error(&[("PROPTASTIC_INCOMPLETE", "warn")]),
        "proptastic: PROPTASTIC_INCOMPLETE is warn, and takes report or fail: what a property \
         does with a share require can't tell"
    );
}

/// What `variables` refuse, a bad seed's suggestion the line `command` gives.
fn refused_with(
    variables: &[(&str, &str)],
    command: &dyn Fn(Option<&str>) -> Option<String>,
) -> String {
    let map: HashMap<String, String> = variables
        .iter()
        .map(|(name, value)| ((*name).to_string(), (*value).to_string()))
        .collect();
    Settings::checked(&|name| map.get(name).cloned(), false)
        .unwrap_err()
        .said(command)
}

#[test]
fn a_bad_seed_suggests_the_property_s_rerun_line() {
    let cargo = |_: Option<&str>| Some("cargo test -p bank --lib -- --exact t".to_string());
    assert_eq!(
        refused_with(&[("PROPTASTIC_SEED", "5EED")], &cargo),
        "proptastic: PROPTASTIC_SEED is 5EED, which isn't a seed. Seeds are 0x and hex digits, as \
         failures print them.\n  PROPTASTIC_SEED=0x5eed cargo test -p bank --lib -- --exact t"
    );
    // The commands the setting names are the ones the line is in.
    let cli = |commands: Option<&str>| {
        assert_eq!(commands, Some("proptastic"));
        Some("proptastic run --only='bank t'".to_string())
    };
    let variables = [
        ("PROPTASTIC_SEED", "12345"),
        ("PROPTASTIC_COMMANDS", "proptastic"),
    ];
    assert_eq!(
        refused_with(&variables, &cli),
        "proptastic: PROPTASTIC_SEED is 12345, which isn't a seed. Seeds are 0x and hex digits, as \
         failures print them.\n  proptastic run --only='bank t' --seed=0x12345\n  (or 0x3039, if \
         12345 was decimal)"
    );
    // It keeps the settings that shaped the run (decision 142).
    let shaped = [("PROPTASTIC_SEED", "5EED"), ("PROPTASTIC_TRIES", "20000")];
    assert_eq!(
        refused_with(&shaped, &cargo),
        "proptastic: PROPTASTIC_SEED is 5EED, which isn't a seed. Seeds are 0x and hex digits, as \
         failures print them.\n  PROPTASTIC_SEED=0x5eed PROPTASTIC_TRIES=20000 cargo test -p bank \
         --lib -- --exact t"
    );
    // Any other setting's refusal says what it says.
    assert_eq!(
        refused_with(&[("PROPTASTIC_TRIES", "x")], &cargo),
        error(&[("PROPTASTIC_TRIES", "x")])
    );
}

/// Whether `variables` colour the output, on a terminal or not.
fn colours(variables: &[(&str, &str)], terminal: bool) -> bool {
    let map: HashMap<String, String> = variables
        .iter()
        .map(|(name, value)| ((*name).to_string(), (*value).to_string()))
        .collect();
    Settings::checked(&|name| map.get(name).cloned(), terminal)
        .unwrap()
        .colours
}

#[test]
fn auto_colours_the_terminal_and_nothing_else() {
    assert!(colours(&[], true));
    assert!(!colours(&[], false));
    assert!(colours(&[("PROPTASTIC_COLOR", "auto")], true));
    assert!(!set(&[]).colours, "read with no terminal");
}

#[test]
fn always_and_never_win_over_the_place() {
    for (variable, value) in [
        ("NO_COLOR", "1"),
        ("TERM", "dumb"),
        ("PROPTASTIC_AGENT", "1"),
        ("FORCE_COLOR", "0"),
    ] {
        let variables = [("PROPTASTIC_COLOR", "always"), (variable, value)];
        assert!(colours(&variables, false), "{variable}");
    }
    let never = [("PROPTASTIC_COLOR", "never"), ("FORCE_COLOR", "1")];
    assert!(!colours(&never, true));
}

#[test]
fn a_reader_that_needs_plain_text_gets_it_on_a_terminal() {
    for (variable, value) in [
        ("NO_COLOR", "1"),
        ("TERM", "dumb"),
        ("PROPTASTIC_AGENT", "1"),
        ("PROPTASTIC_AGENT", "on"),
        ("PROPTASTIC_MUTANT", "m1a2b3c4d"),
    ] {
        let variables = [(variable, value), ("FORCE_COLOR", "1")];
        assert!(!colours(&variables, true), "{variable}={value}");
    }
    // Set but empty, each counts as not set.
    for variable in ["NO_COLOR", "TERM", "PROPTASTIC_AGENT", "PROPTASTIC_MUTANT"] {
        assert!(colours(&[(variable, "")], true), "{variable}");
    }
    assert!(colours(&[("TERM", "xterm-256color")], true));
    assert!(colours(&[("PROPTASTIC_AGENT", "0")], true));
}

#[test]
fn force_color_decides_where_it_is_set() {
    for value in ["1", "true", "yes", "3"] {
        assert!(colours(&[("FORCE_COLOR", value)], false), "{value}");
    }
    for value in ["0", "false", "FALSE"] {
        let variables = [("FORCE_COLOR", value), ("CLICOLOR_FORCE", "1")];
        assert!(!colours(&variables, true), "{value}");
    }
    assert!(!colours(&[("FORCE_COLOR", "")], false));
}

#[test]
fn rust_s_own_variables_force_colour_too() {
    assert!(colours(&[("CLICOLOR_FORCE", "1")], false));
    assert!(!colours(&[("CLICOLOR_FORCE", "0")], false));
    assert!(!colours(&[("CLICOLOR_FORCE", "")], false));
    assert!(colours(&[("CARGO_TERM_COLOR", "always")], false));
    assert!(!colours(&[("CARGO_TERM_COLOR", "auto")], false));
    assert!(!colours(&[("CARGO_TERM_COLOR", "never")], false));
    assert!(colours(&[("CARGO_TERM_COLOR", "never")], true));
}

#[test]
fn a_replay_token_is_the_one_input_to_run_and_must_be_whole() {
    let settings = set(&[("PROPTASTIC_REPLAY", "pt1_50f2b393_1_z2")]);
    assert!(settings.replay);
    assert_eq!(settings.token.unwrap().to_string(), "pt1_50f2b393_1_z2");
    for other in ["true", "", "false", "pt"] {
        assert_eq!(set(&[("PROPTASTIC_REPLAY", other)]).token, None, "{other}");
    }
    for cut in ["pt1_50f2b39", "pt2_50f2b393_1"] {
        assert_eq!(
            error(&[("PROPTASTIC_REPLAY", cut)]),
            format!(
                "proptastic: PROPTASTIC_REPLAY is {cut}, which isn't a whole replay token: copy \
                 all of it from the failure's replay line, pt1_ and what follows"
            )
        );
    }
}
