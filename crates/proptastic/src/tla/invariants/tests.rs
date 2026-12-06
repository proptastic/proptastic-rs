use std::path::Path;

use super::*;
use crate::tla::value::{Value, read};

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/models/tla")
}

fn reserve(tlc: Option<PathBuf>, mutant: bool) -> Invariants {
    Invariants::of(Config::beside("Reserve", &fixture()), tlc, mutant)
}

/// A desk's state, as spec Reserve names its variables: `position`, `reserved`, `status`.
fn desk(position: i64, reserved: i64, status: &str) -> State {
    [
        ("position", Value::Number(position.to_string())),
        ("reserved", Value::Number(reserved.to_string())),
        ("status", read(status).unwrap()),
    ]
    .into_iter()
    .map(|(name, value)| (name.to_string(), value))
    .collect()
}

fn variables() -> BTreeSet<String> {
    ["last", "position", "reserved", "status"]
        .map(str::to_string)
        .into()
}

const APPROVED: &str = r#"(A :> "approved" @@ B :> "approved" @@ C :> "new")"#;

#[test]
fn without_tlc_or_in_a_mutant_s_run_the_invariants_aren_t_checked() {
    let state = desk(80, 30, APPROVED);
    assert_eq!(
        reserve(None, false).said(&state, &variables(), "<<\"Reserve\", B>>"),
        ["  invariants Within, Accounted not checked: set PROPTASTIC_TLC to TLC's tla2tools.jar"]
    );
    assert!(
        reserve(Some("tlc.jar".into()), true)
            .said(&state, &variables(), "")
            .is_empty()
    );
    let none = Invariants::of(Config::beside("Counter", &fixture()), None, false);
    assert!(none.said(&state, &variables(), "").is_empty());
}

#[test]
fn a_state_tlc_can_t_be_given_says_why() {
    let mut state = desk(80, 30, APPROVED);
    state.remove("reserved");
    assert_eq!(
        reserve(None, false).said(&state, &variables(), ""),
        [
            "  invariants Within, Accounted not checked: the steps don't name reserved, which TLC \
          needs"
        ]
    );
    state.insert("reserved".into(), Value::Other("1.5".into()));
    assert_eq!(
        reserve(None, false).said(&state, &variables(), ""),
        ["  invariants Within, Accounted not checked: TLA+ has no value 1.5"]
    );
}

#[test]
fn a_broken_invariant_is_explained_and_those_kept_named() {
    let invariants = reserve(None, false);
    let state = desk(110, 30, APPROVED);
    let holds = [("Within".to_string(), false), ("Accounted".into(), true)];
    assert_eq!(
        invariants.kept(&holds, &state),
        [
            "  breaks  invariant Within: position <= Limit, with position = 110, Limit = 100",
            "  keeps   invariant Accounted",
        ]
    );
    let all = [("Within".to_string(), true), ("Accounted".into(), true)];
    assert_eq!(
        invariants.kept(&all, &state),
        ["  keeps   invariants Within, Accounted"]
    );
    // A long definition shows only the values it names; a missing one, nothing.
    assert_eq!(
        invariants.kept(&[], &state),
        [
            "  breaks  invariant Within: position <= Limit, with position = 110, Limit = 100",
            "  breaks  invariant Accounted: with Orders = {A, B, C}, status = {A=approved, \
             B=approved, C=new}, reserved = 30, Quantity = 15",
        ]
    );
}

#[test]
fn an_invariant_s_explanation_is_its_definition_and_the_values_it_names() {
    let mut config = Config::beside("Reserve", &fixture());
    config.sources = "Short == x = \"x\" /\\ Gone\nUnnamed == TRUE\nKept == 1\n".into();
    let invariants = Invariants::of(config, None, false);
    let state: State = [("x".to_string(), Value::Number("1".into()))].into();
    assert_eq!(
        invariants.explained("Short", &state),
        ": x = \"x\" /\\ Gone, with x = 1"
    );
    assert_eq!(invariants.explained("Unnamed", &state), ": TRUE");
    assert_eq!(invariants.explained("Missing", &state), "");
    let long = format!("Long == {}", "y".repeat(61));
    let mut config = Config::beside("Reserve", &fixture());
    config.sources = long;
    let invariants = Invariants::of(config, None, false);
    assert_eq!(invariants.explained("Long", &state), "");
}

#[test]
fn a_definition_goes_on_over_its_indented_lines() {
    let sources = "A == 1\nWithin ==\n  x\n\n   <= y\nB == 2\nWithinX == 3\n";
    assert_eq!(definition(sources, "Within").unwrap(), "x <= y");
    assert_eq!(definition(sources, "B").unwrap(), "2");
    assert_eq!(definition(sources, "C"), None);
    assert_eq!(definition("WithinX == 3", "Within"), None);
    assert_eq!(unquoted(r#"a "b \" c" d "e"#), "a  d ");
}

#[test]
fn what_tlc_printed_of_each_invariant_is_read() {
    let invariants = reserve(None, false);
    let printed =
        "<<\"Within\", FALSE>>\n<<\"Accounted\", TRUE>>\n<<\"x y\", TRUE>>\n<<\"Other\", 1>>";
    assert_eq!(
        invariants.printed(printed).unwrap(),
        [("Within".to_string(), false), ("Accounted".into(), true)]
    );
    assert_eq!(
        invariants
            .printed("<<\"Within\", TRUE>>\nError: TLC broke")
            .unwrap_err(),
        "Error: TLC broke"
    );
    assert_eq!(invariants.printed("").unwrap_err(), "nothing of them");
}

#[test]
fn the_module_tlc_checks_starts_from_the_code_s_state() {
    let invariants = reserve(None, false);
    let initial = [
        ("position".to_string(), "80".to_string()),
        ("status".into(), "(A :> \"new\")".into()),
    ];
    assert_eq!(
        invariants.module("ReserveHolds", &initial),
        "---- MODULE ReserveHolds ----\n\\* Written by proptastic: spec Reserve's invariants, on \
         the state the code reached.\nEXTENDS Reserve, TLC\n\nCONSTANTS A, B, C\n\nHoldsInit ==\n  \
         /\\ position = 80\n  /\\ status = (A :> \"new\")\n  /\\ PrintT(<<\"Within\", Within>>)\n  \
         /\\ PrintT(<<\"Accounted\", Accounted>>)\n\nHoldsNext == UNCHANGED <<position, status>>\n\
         ====\n"
    );
    let counter = Invariants::of(Config::beside("Counter", &fixture()), None, false);
    assert!(!counter.module("CounterHolds", &[]).contains("CONSTANTS"));
}

#[test]
fn tlc_says_which_invariants_the_code_s_state_keeps() {
    let Some(tlc) = crate::tla::tlc::for_tests() else {
        return;
    };
    let kept = reserve(Some(tlc), false).said(&desk(80, 30, APPROVED), &variables(), "");
    assert_eq!(kept, ["  keeps   invariants Within, Accounted"]);
}

/// Spec Reserve's invariants, checked by a `java` of the test's own that runs `body`.
#[cfg(unix)]
fn faked(body: &str) -> (crate::tla::tlc::Work, Invariants) {
    let (bin, java) = crate::tla::tlc::tests::fake_java(body);
    let mut invariants = reserve(Some("tla2tools.jar".into()), false);
    invariants.java = java;
    (bin, invariants)
}

#[cfg(unix)]
#[test]
fn what_tlc_printed_of_the_state_is_what_the_failure_says() {
    let (_bin, broken) = faked("echo '<<\"Within\", FALSE>>'; echo '<<\"Accounted\", FALSE>>'");
    assert_eq!(
        broken.said(&desk(110, 15, APPROVED), &variables(), ""),
        [
            "  breaks  invariant Within: position <= Limit, with position = 110, Limit = 100",
            "  breaks  invariant Accounted: with Orders = {A, B, C}, status = {A=approved, \
             B=approved, C=new}, reserved = 15, Quantity = 15",
        ]
    );
    let (_bin, failed) = faked("echo 'Error: TLC broke'; exit 1");
    assert_eq!(
        failed.said(&desk(80, 30, APPROVED), &variables(), ""),
        ["  invariants Within, Accounted not checked: TLC said Error: TLC broke"]
    );
    // TLC is given the module that starts from the code's state, in a directory of its own.
    let (_bin, given) = faked("cat ReserveHolds.cfg ReserveHolds.tla");
    let said = given.said(&desk(80, 30, APPROVED), &variables(), "");
    assert!(
        said[0].starts_with("  invariants Within, Accounted not checked: TLC said "),
        "{said:?}"
    );
}

#[test]
fn an_explanation_names_each_value_once_and_shows_a_definition_up_to_sixty_characters() {
    let state: State = [("x".to_string(), Value::Number("1".into()))].into();
    let explained = |sources: String, name: &str| {
        let mut config = Config::beside("Reserve", &fixture());
        config.sources = sources;
        Invariants::of(config, None, false).explained(name, &state)
    };
    assert_eq!(
        explained("Twice == x + x\n".into(), "Twice"),
        ": x + x, with x = 1"
    );
    let sixty = format!("x = {}", "y".repeat(56));
    assert_eq!(
        explained(format!("At == {sixty}\n"), "At"),
        format!(": {sixty}, with x = 1")
    );
    let printed =
        "<<\"My_Inv\", TRUE>>\n<<\"open\n<<\"x\">>\n<<\"Within\", TRUE>>\n<<\"Accounted\", FALSE>>";
    let holds = reserve(None, false).printed(printed).unwrap();
    assert_eq!(holds[0], ("My_Inv".to_string(), true));
    assert_eq!(holds.len(), 3);
}

#[test]
fn tlc_starts_from_the_state_and_the_step_s_last_when_the_spec_keeps_it() {
    let state = desk(80, 30, r#"(A :> "new")"#);
    let invariants = reserve(None, false);
    let written = invariants
        .initial(&state, &variables(), "<<\"Reserve\", A>>")
        .unwrap();
    let names: Vec<&str> = written.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["position", "reserved", "status"]);
    assert_eq!(written[2].1, "(A :> \"new\")");
    let mut config = Config::beside("Reserve", &fixture());
    config.sources.push_str("VARIABLES other, last\n");
    let keeps_last = Invariants::of(config, None, false);
    let written = keeps_last
        .initial(&state, &variables(), "<<\"Reserve\", A>>")
        .unwrap();
    assert_eq!(
        written[0],
        ("last".to_string(), "<<\"Reserve\", A>>".to_string())
    );
    let mut given = state.clone();
    given.insert("last".into(), read("<<\"Init\">>").unwrap());
    let written = keeps_last
        .initial(&given, &variables(), "<<\"Reserve\", A>>")
        .unwrap();
    assert_eq!(written[0], ("last".to_string(), "<<\"Init\">>".to_string()));
}
