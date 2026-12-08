//! The tests here that start a process or wait on the clock: the end-to-end tier, which the
//! unit tier skips (`cargo xtask tiers`).

use super::*;

/// Decision 172: a three-value example before `.follows(…)`, which draws one value, fails before
/// any try, its model never started.
#[test]
fn follows_refuses_a_three_value_example() {
    let three = for_all(integers::<u8>()).laws_example(1, 2, 3);
    let model = crate::command(["true"]);
    assert_eq!(
        refusal(|| three.follows(model, |x| x)),
        "an example of three values, .laws_example(a, b, c), is for check_eq(), check_ord() and \
         check_ord_by(…): .follows(…) draws one, pinned as .example(a)"
    );
}
