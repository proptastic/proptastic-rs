//! The tests here that start TLC: the end-to-end tier, which the unit tier skips (`cargo xtask
//! tiers`). Each needs TLC, `PROPTASTIC_TEST_TLC`, and skips without it, as CI gives it.

use super::*;

#[test]
fn tlc_judges_each_step_in_one_job() {
    let Some(jar) = tlc::for_tests() else {
        return;
    };
    let (steps, judged) = counted();
    let said = traced("BigCounter")
        .verdicts_of(&jar, &steps, &judged)
        .unwrap();
    assert_eq!(said.len(), 3);
    assert_eq!(
        said[&judged[0]],
        Verdict::NotAllowed,
        "it starts at 0, not 2"
    );
    assert_eq!(said[&judged[1]], Verdict::Taken);
    assert_eq!(said[&judged[2]], Verdict::Taken, "a reset goes to 0");
}

#[test]
fn what_tlc_couldn_t_judge_says_why() {
    if tlc::for_tests().is_none() {
        return;
    }
    let (steps, judged) = counted();
    // A jar that isn't TLC: java can't find TLC's main class in it.
    let not_tlc = fixtures().join("BigCounter.tla");
    let refused = traced("BigCounter")
        .verdicts_of(&not_tlc, &steps, &judged)
        .unwrap_err();
    assert!(
        refused.starts_with("proptastic: TLC couldn't judge spec BigCounter's steps: "),
        "{refused}"
    );
}
