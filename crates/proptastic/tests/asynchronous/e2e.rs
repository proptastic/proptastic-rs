//! The tests here that start a process or wait on the clock: the end-to-end tier, which the
//! unit tier skips (`cargo xtask tiers`).

use super::*;

#[tokio::test]
async fn on_one_thread_the_check_awaits_what_it_borrows() {
    let totals = Totals::default();
    let tries = Cell::new(0_u32);
    for_all(lists(integers::<u32>().at_most(99)))
        .tries(50)
        .check_async(async |values| {
            let before = *totals.kept.lock().await;
            tokio::time::sleep(Duration::from_millis(1)).await;
            let after = totals.add(&values).await;
            tries.set(tries.get() + 1);
            assert!(after >= before);
        })
        .await;
    assert!(tries.get() >= 1);
}
