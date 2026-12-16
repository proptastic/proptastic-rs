//! The tests here that start a process or wait on the clock: the end-to-end tier, which the
//! unit tier skips (`cargo xtask tiers`).

use super::*;

/// The switch, off.
const OFF: [(&str, &str); 1] = [("PROPTASTIC_MODEL_UNAVAILABLE_SKIP", "off")];

#[test]
fn a_model_that_isn_t_built_stops_the_property_naming_how_to_build_it_where_it_isn_t_skipped() {
    let dir = scratch();
    for variables in [&OFF[..], &[("CI", "true")]] {
        let refused = for_all(1..=9_u8)
            .followed(settings(&dir, variables), &lean("Desk"), |_| true)
            .unwrap_err();
        let lean = dir.join("models").join("lean");
        let program = lean.join(".lake/build/bin").join("desk");
        let starts = format!(
            "proptastic: couldn't start the model {} (",
            program.display()
        );
        assert!(refused.starts_with(&starts), "{refused}");
        assert!(
            refused.ends_with(&format!("): run `lake build` in {}", lean.display())),
            "{refused}"
        );
    }
}

#[test]
fn a_lean_model_that_can_t_start_skips_the_property_with_no_tries_and_no_event() {
    let dir = scratch();
    let tried = std::cell::Cell::new(0);
    let said_on_in_ci = [("CI", "true"), ("PROPTASTIC_MODEL_UNAVAILABLE_SKIP", "on")];
    for variables in [&[][..], &said_on_in_ci] {
        let ended = for_all(1..=9_u8)
            .followed(settings(&dir, variables), &lean("TradingDesk"), |_| {
                tried.set(tried.get() + 1);
                true
            })
            .unwrap();
        let lean = dir.join("models").join("lean");
        let line = format!(
            "proptastic: {} skipped: couldn't start the Lean model TradingDesk, {}: run `lake \
             build` in {}, or set PROPTASTIC_MODEL_UNAVAILABLE_SKIP=off to fail instead",
            id().rsplit("::").next().unwrap(),
            lean.join(".lake/build/bin").join("trading-desk").display(),
            lean.display()
        );
        assert_eq!(ended, Ending::Skipped(line));
    }
    assert_eq!(tried.get(), 0, "tries");
    assert!(!dir.join("out").join(events::DIR).exists(), "no event");
}

#[test]
fn a_skip_with_no_test_s_name_to_go_by_says_to_give_the_property_an_id() {
    let dir = scratch();
    let unnamed = std::thread::spawn(move || {
        for_all(1..=9_u8)
            .followed(settings(&dir, &[]), &lean("TradingDesk"), |_| true)
            .unwrap_err()
    });
    let refused = unnamed.join().unwrap();
    assert!(
        refused.starts_with("proptastic: this property runs on a thread the test started"),
        "{refused}"
    );
}

#[test]
fn a_command_that_can_t_start_fails_even_where_a_lean_model_skips() {
    let dir = scratch();
    let missing = dir.join("no-such-model").display().to_string();
    let refused = for_all(1..=9_u8)
        .followed(settings(&dir, &[]), &command([missing.as_str()]), |_| true)
        .unwrap_err();
    let starts = format!("proptastic: couldn't start the model {missing} (");
    assert!(refused.starts_with(&starts), "{refused}");
    assert!(refused.ends_with(')'), "{refused}");
}

#[test]
fn a_bad_setting_stops_the_property_before_the_model_starts() {
    let refused = for_all(1..=9_u8)
        .followed(Err("bad".into()), &lean("Desk"), |_| true)
        .unwrap_err();
    assert_eq!(refused, "bad");
}
