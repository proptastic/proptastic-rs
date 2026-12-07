//! The tests here that start a process or wait on the clock: the end-to-end tier, which the
//! unit tier skips (`cargo xtask tiers`).

use super::*;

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
fn tlc_says_which_invariants_the_code_s_state_keeps() {
    let Some(tlc) = crate::tla::tlc::for_tests() else {
        return;
    };
    let kept = reserve(Some(tlc), false).said(&desk(80, 30, APPROVED), &variables(), "");
    assert_eq!(kept, ["  keeps   invariants Within, Accounted"]);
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
