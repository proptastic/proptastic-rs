//! The tests here that start a process or wait on the clock: the end-to-end tier, which the
//! unit tier skips (`cargo xtask tiers`).

use super::*;

#[test]
fn a_try_draws_at_most_50_steps_as_it_goes() {
    let takes = Rc::new(Cell::new(0));
    let steps = noted(&takes);
    let another = Choices::parse(&vec!["1/1"; 300].join(" ")).unwrap();
    assert_eq!(
        tried_from(&steps, &takes, Source::replay(&another)),
        LONGEST
    );
}

#[test]
fn a_run_whose_source_was_never_lent_draws_and_takes_nothing() {
    let takes = Rc::new(Cell::new(0));
    let steps = noted(&takes);
    let mut source = Source::random(1);
    let run = steps.draw_for_check(&mut source);
    crate::checker::now(steps.play(run));
    assert_eq!(takes.get(), 0);
    assert!(tried_from(&steps, &takes, Source::random(1)) > 0);
}
