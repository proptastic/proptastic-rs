//! The tests here that start a process or wait on the clock: the end-to-end tier, which the
//! unit tier skips (`cargo xtask tiers`).

use super::*;

#[test]
fn a_model_that_isn_t_built_stops_the_property_naming_how_to_build_it() {
    let dir = scratch();
    let refused = for_all(1..=9_u8)
        .followed(settings(&dir, &[]), &lean("Desk"), |_| true)
        .unwrap_err();
    let lean = dir.join("models").join("lean");
    assert!(
        refused.ends_with(&format!("run `lake build` in {}", lean.display())),
        "{refused}"
    );
}

#[test]
fn a_bad_setting_stops_the_property_before_the_model_starts() {
    let refused = for_all(1..=9_u8)
        .followed(Err("bad".into()), &lean("Desk"), |_| true)
        .unwrap_err();
    assert_eq!(refused, "bad");
}
