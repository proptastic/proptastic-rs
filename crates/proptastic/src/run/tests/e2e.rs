//! The tests here that start a process or wait on the clock: the end-to-end tier, which the
//! unit tier skips (`cargo xtask tiers`).

use super::*;

#[test]
fn an_event_says_how_long_the_property_ran() {
    let dir = scratch();
    let property = for_all(Digits).seed(1).tries(2);
    let slow = || std::thread::sleep(Duration::from_millis(3));
    property.run(settings(&dir, &[]), |_| slow()).unwrap();
    assert!(
        passed(&dir).duration_ms >= 6,
        "{}",
        passed(&dir).duration_ms
    );
    let property = for_all(Digits).seed(1).tries(2);
    let failing = |digit: u64| {
        slow();
        assert!(digit > 9, "slow");
    };
    property.run(settings(&dir, &[]), failing).unwrap_err();
    assert!(failed(&dir).duration_ms >= Some(3));
}

#[test]
fn a_try_takes_back_the_source_its_check_drew_steps_from() {
    // Steps drawn as the run goes are drawn by the check, from the try's source lent to it: the
    // try has it back after, with every choice the check drew, as a search keeps them.
    let kept = crate::handles::<u8>("slot");
    let keeping = kept.clone();
    let steps = crate::steps(|| ())
        .step("open", (), move |_: &mut (), ()| {
            keeping.keep(1);
        })
        .step("use", kept, |_: &mut (), _| ());
    let mut check = crate::checker::Asynchronous::new(async |run| steps.play(run).await);
    for seed in 0..10 {
        let mut source = Source::random(seed);
        let tried = crate::checker::now(crate::run::checked(
            &mut source,
            &steps,
            &mut check,
            &|_| (),
        ));
        assert_eq!(tried, Outcome::Passed);
        let drawn = source.choices();
        assert!(!drawn.is_empty(), "seed {seed}");
        let mut again = Source::replay(&drawn);
        let _ = steps.draw(&mut again);
        assert_eq!(again.choices(), drawn, "seed {seed}");
    }
}
