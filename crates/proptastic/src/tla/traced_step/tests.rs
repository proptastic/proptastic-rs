use std::path::PathBuf;

use super::*;

pub(super) fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/models/tla")
}

/// Spec `name` among the fixtures, which has its module and config there.
pub(super) fn traced(name: &str) -> TracedSpec {
    TracedSpec::beside(name, &fixtures()).unwrap().unwrap()
}

/// `traced`'s config's invariants, checked by the TLC at `tlc`, in a mutant's run when `mutant`.
pub(super) fn invariants(traced: &TracedSpec, tlc: Option<PathBuf>, mutant: bool) -> Invariants {
    Invariants::of(traced.config.clone(), tlc, mutant)
}

pub(super) fn number(digits: &str) -> Value {
    Value::Number(digits.to_string())
}

/// `{i = count}`.
pub(super) fn count(count: &str) -> State {
    State::from([("i".to_string(), number(count))])
}

/// `<<"Action", arguments…>>`.
pub(super) fn named(action: &str, arguments: &[Value]) -> Value {
    let mut last = vec![Value::Text(action.to_string())];
    last.extend_from_slice(arguments);
    Value::Seq(last)
}

/// A desk of spec Reserve: its position, what's reserved, and order A's status.
pub(super) fn desk(position: &str, reserved: &str, status: &str) -> State {
    State::from([
        ("position".to_string(), number(position)),
        ("reserved".to_string(), number(reserved)),
        (
            "status".to_string(),
            Value::map([
                ("A".to_string(), Value::Text(status.into())),
                ("B".to_string(), Value::Text("new".into())),
                ("C".to_string(), Value::Text("new".into())),
            ]),
        ),
    ])
}

#[test]
fn a_step_s_module_starts_from_the_state_before_and_the_code_s_printing_each_invariant() {
    let reserve = traced("Reserve");
    let invariants = invariants(&reserve, None, false);
    let (before, did) = (desk("80", "0", "new"), desk("80", "30", "approved"));
    let last = named("Reserve", &[Value::Text("A".into())]);
    let refused = Unallowed {
        spec: &reserve,
        invariants: &invariants,
        before: &before,
        last: &last,
        did: &did,
    };
    assert_eq!(
        refused.module("ReserveStep").unwrap(),
        r#"---- MODULE ReserveStep ----
\* Written by proptastic: what spec Reserve allows of a step it doesn't, and the invariants of the code's state.
EXTENDS ReserveFollowed, TLC

CONSTANTS A, B, C

VARIABLE traced

TracedInit ==
  \/ /\ traced = "before" /\ last = <<"Init">>
     /\ reserved = 0
     /\ position = 80
     /\ status = (A :> "new" @@ B :> "new" @@ C :> "new")
  \/ /\ traced = "did" /\ last = <<"Reserve", A>>
     /\ reserved = 30
     /\ position = 80
     /\ status = (A :> "approved" @@ B :> "new" @@ C :> "new")
     /\ PrintT(<<"Within", Within>>)
     /\ PrintT(<<"Accounted", Accounted>>)

TracedNext ==
  \/ /\ traced = "before" /\ traced' = "allowed" /\ last' = <<"Reserve", A>> /\ FollowedNext
     /\ PrintT(<<"proptastic allowed", [reserved |-> reserved', position |-> position', status |-> status']>>)
  \/ /\ traced # "before" /\ UNCHANGED <<traced, last, reserved, position, status>>
====
"#
    );
}

#[test]
fn a_mutant_s_run_or_a_config_with_no_invariants_prints_none() {
    let reserve = traced("Reserve");
    let mutant = invariants(&reserve, None, true);
    let (before, did) = (desk("80", "0", "new"), desk("80", "30", "approved"));
    let last = named("Reserve", &[Value::Text("A".into())]);
    let refused = Unallowed {
        spec: &reserve,
        invariants: &mutant,
        before: &before,
        last: &last,
        did: &did,
    };
    let module = refused.module("ReserveStep").unwrap();
    assert!(!module.contains("PrintT(<<\"Within\""), "{module}");
    let big = traced("BigCounter");
    let none = invariants(&big, None, false);
    let (before, did, last) = (count("3"), count("0"), named("Increment", &[]));
    let refused = Unallowed {
        spec: &big,
        invariants: &none,
        before: &before,
        last: &last,
        did: &did,
    };
    let module = refused.module("BigCounterStep").unwrap();
    assert!(
        module.contains(
            "  \\/ /\\ traced = \"did\" /\\ last = <<\"Increment\">>\n     /\\ i = 0\n\nTracedNext"
        ),
        "{module}"
    );
}

#[test]
fn a_step_s_module_with_a_value_tla_has_none_of_says_so() {
    let big = traced("BigCounter");
    let none = invariants(&big, None, false);
    let (before, did) = (count("3"), count("0"));
    let last = named("Increment", &[Value::Other("1.5".into())]);
    let refused = Unallowed {
        spec: &big,
        invariants: &none,
        before: &before,
        last: &last,
        did: &did,
    };
    assert_eq!(
        refused.module("BigCounterStep").err().unwrap(),
        "TLA+ has no value 1.5"
    );
    let last = named("Increment", &[]);
    let floating = State::from([("i".to_string(), Value::Other("0.5".into()))]);
    for (before, did) in [(&floating, &did), (&before, &floating)] {
        let refused = Unallowed {
            spec: &big,
            invariants: &none,
            before,
            last: &last,
            did,
        };
        assert_eq!(
            refused.module("BigCounterStep").err().unwrap(),
            "TLA+ has no value 0.5"
        );
    }
}

#[test]
fn the_states_tlc_says_the_spec_allows_are_each_read_once() {
    let printed = "<<\"proptastic allowed\", [i |-> 4]>>\n<<\"Within\", TRUE>>\n<<\"proptastic \
                   allowed\", [i |-> 0]>>\n<<\"proptastic allowed\", [i |-> 4]>>\n<<\"proptastic \
                   allowed\", 7>>\n<<\"proptastic allowed\", [i |-> >>\n\"proptastic allowed\", \
                   [i |-> 6]>>\n<<\"proptastic allowed\" [i |-> 8]>>\n<<\"proptastic allowed\", \
                   [i |-> 5]";
    assert_eq!(allowed(printed), [count("4"), count("0")]);
    assert!(allowed("").is_empty());
    let spaced = "<< \"proptastic allowed\" ,\n [i |-> 2] >>";
    assert_eq!(allowed(spaced), [count("2")]);
}

#[test]
fn a_state_tlc_breaks_over_lines_is_read_to_the_end_of_its_tuple() {
    let printed = "Computing initial states...\n<< \"proptastic allowed\",\n   [ reserved |-> 15,\n     \
                   position |-> 80,\n     status |-> (A :> \"a >> b\" @@ B :> <<>> @@ C :> \
                   \"\\\"new\") ] >>\nModel checking completed.";
    let said = allowed(printed);
    assert_eq!(said.len(), 1);
    assert_eq!(
        value::variables(&said[0]),
        "position = 80, reserved = 15, status = {A=a >> b, B=[], C=\"new}"
    );
}

#[test]
fn a_tuple_closes_at_its_own_angles_past_those_inside_it_strings_and_operators() {
    assert_eq!(closing(" 1>>"), Some(2));
    assert_eq!(closing(" 1 < 2>>"), Some(6));
    assert_eq!(closing(" <<1>> >> x"), Some(7));
    assert_eq!(closing(" \">>\" >>"), Some(6));
    assert_eq!(closing(" \"\\\">>\" >>"), Some(8));
    assert_eq!(closing(" (a :>> 1) >>"), Some(11));
    assert_eq!(closing(" [a |->> 1] >>"), Some(12));
    assert_eq!(closing(">>"), Some(0));
    assert_eq!(closing(" > >"), None);
    assert_eq!(closing(" <<1>>"), None);
    assert_eq!(closing(""), None);
}

/// The tests here that start a process: the end-to-end tier.
mod e2e;
