//! The tests here that start TLC: the end-to-end tier, which the unit tier skips (`cargo xtask
//! tiers`). Each needs TLC, `PROPTASTIC_TEST_TLC`, and skips without it, as CI gives it.

use super::*;
use crate::tla::tlc;

/// What TLC says of `last` from `before` to `did` in spec `name`, its invariants checked.
fn detail(name: &str, before: &State, last: &Value, did: &State) -> Option<String> {
    let jar = tlc::for_tests()?;
    let spec = traced(name);
    let invariants = invariants(&spec, Some(jar.clone()), false);
    let refused = Unallowed {
        spec: &spec,
        invariants: &invariants,
        before,
        last,
        did,
    };
    Some(refused.detail(&jar))
}

#[test]
fn a_step_the_spec_doesn_t_allow_says_what_it_allows_and_what_differs() {
    let Some(said) = detail(
        "BigCounter",
        &count("3"),
        &named("Increment", &[]),
        &count("0"),
    ) else {
        return;
    };
    assert_eq!(
        said,
        "\n  allowed i = 4\n  did     i = 0\n  differs i 4 → 0"
    );
}

#[test]
fn a_step_the_spec_has_none_of_there_says_what_it_changed() {
    let before = count("1000000");
    let Some(said) = detail("BigCounter", &before, &named("Increment", &[]), &count("0")) else {
        return;
    };
    assert_eq!(
        said,
        "\n  allowed nothing: the spec has no such step here\n  did     i = 0\n  changed i \
         1000000 → 0"
    );
}

#[test]
fn a_step_s_detail_says_which_invariants_the_code_s_state_keeps() {
    let (before, did) = (desk("80", "0", "new"), desk("80", "30", "approved"));
    let reserve = named("Reserve", &[Value::Text("A".into())]);
    let Some(said) = detail("Reserve", &before, &reserve, &did) else {
        return;
    };
    assert_eq!(
        said,
        "\n  allowed position = 80, reserved = 15, status = {A=approved, B=new, C=new}\n  did     \
         position = 80, reserved = 30, status = {A=approved, B=new, C=new}\n  differs reserved 15 \
         → 30\n  breaks  invariant Accounted: with Orders = {A, B, C}, status = {A=approved, \
         B=new, C=new}, reserved = 30, Quantity = 15\n  keeps   invariant Within"
    );
}

#[test]
fn a_step_tlc_can_t_say_anything_of_says_why() {
    let Some(jar) = tlc::for_tests() else {
        return;
    };
    let spec = traced("BigCounter");
    let invariants = invariants(&spec, Some(jar), false);
    let (before, did, last) = (count("3"), count("0"), named("Increment", &[]));
    let refused = Unallowed {
        spec: &spec,
        invariants: &invariants,
        before: &before,
        last: &last,
        did: &did,
    };
    // A jar that isn't TLC: java can't find TLC's main class in it.
    let not_tlc = fixtures().join("BigCounter.tla");
    let said = refused.said(&not_tlc);
    assert_eq!(said.allowed, None);
    assert_eq!(said.invariants.len(), 1);
    assert!(
        said.invariants[0].starts_with("  TLC said Error"),
        "{said:?}"
    );
    let shown = refused.detail(&not_tlc);
    assert!(
        shown.starts_with("\n  did     i = 0\n  TLC said Error"),
        "{shown}"
    );
    // A value TLA+ has none of is never sent.
    let floating = named("Increment", &[Value::Other("1.5".into())]);
    let refused = Unallowed {
        last: &floating,
        ..refused
    };
    let said = refused.said(&not_tlc);
    assert_eq!(said.invariants, ["  TLC said TLA+ has no value 1.5"]);
}

#[test]
fn a_mutant_s_run_says_nothing_of_the_invariants() {
    let Some(jar) = tlc::for_tests() else {
        return;
    };
    let spec = traced("Reserve");
    let mutant = invariants(&spec, Some(jar.clone()), true);
    let (before, did) = (desk("80", "0", "new"), desk("80", "30", "approved"));
    let reserve = named("Reserve", &[Value::Text("A".into())]);
    let unallowed = Unallowed {
        spec: &spec,
        invariants: &mutant,
        before: &before,
        last: &reserve,
        did: &did,
    };
    assert_eq!(
        unallowed.detail(&jar),
        "\n  allowed position = 80, reserved = 15, status = {A=approved, B=new, C=new}\n  did     \
         position = 80, reserved = 30, status = {A=approved, B=new, C=new}\n  differs reserved 15 \
         → 30"
    );
}
