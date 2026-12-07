//! The tests here that start a process or wait on the clock: the end-to-end tier, which the
//! unit tier skips (`cargo xtask tiers`).

use super::*;

#[test]
fn an_async_check_awaits_the_runtime_s_own_timers_and_tasks() {
    let tries = Cell::new(0);
    let passed = ran_async(
        &one_thread(),
        for_all(Numbers)
            .tries(20)
            .allow("nondeterministic", "counts its checks"),
        &[],
        async |n| {
            tokio::time::sleep(Duration::from_millis(1)).await;
            let doubled = tokio::spawn(async move { n.wrapping_mul(2) })
                .await
                .unwrap();
            tries.set(tries.get() + 1);
            assert_eq!(doubled, n.wrapping_mul(2));
        },
    );
    assert_eq!(passed, Ok(20));
    assert_eq!(tries.get(), 20);
}

#[test]
fn a_try_still_waiting_when_its_time_is_up_fails_as_stuck_and_shrinks() {
    let wait = Duration::from_millis(50);
    let property = for_all(Numbers.map(|n| n % 1_000)).seed(3).tries(20);
    let mut chain = property.0;
    let begun = chain.begun(settings(&[]));
    let check = stuck_after(wait, || {
        Asynchronous::new(async |n: u64| {
            if n >= 7 {
                pending::<()>().await;
            }
        })
    });
    let start = Instant::now();
    let run = chain.running::<ByValue>(begun, Armed::taken, check, None);
    let failure = one_thread().block_on(run).unwrap_err();
    assert!(
        failure.starts_with("the check was still waiting after 50 ms, so it's stuck"),
        "{failure}"
    );
    assert!(failure.contains("counterexample: 7\n"), "{failure}");
    assert!(start.elapsed() >= wait);
}

#[test]
fn check_async_reads_the_test_and_how_long_a_try_may_wait_where_it_s_called() {
    let future = stuck_after(Duration::from_millis(50), || {
        for_all(Numbers)
            .seed(0x5eed)
            .check_async(async |_| pending::<()>().await)
    });
    let failed = panic::catch_unwind(AssertUnwindSafe(|| one_thread().block_on(future)));
    let payload = failed.err().unwrap();
    let plain = crate::colour::stripped(payload.downcast_ref::<String>().unwrap());
    let said = headed(&plain);
    let name = "check_async_reads_the_test_and_how_long_a_try_may_wait_where_it_s_called";
    // After 1 try, or on the counterexample an earlier run of this test saved, as the settings in
    // the tests' own environment say.
    let stuck = ["after 1 try", "on its saved counterexample"].map(|how| {
        format!(
            "{}\n\n{name} failed {how} (seed 0x5eed)",
            crate::attempt::Failure::stuck(Duration::from_millis(50)).message
        )
    });
    assert!(
        stuck.contains(&said) || said.starts_with("proptastic: PROPTASTIC_"),
        "{said}"
    );
}
