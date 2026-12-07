use super::*;
use crate::checker::now;

/// What drawing took, with filters' counts.
fn drawing(millis: u64, filter_drew: u64, filter_rejected: u64) -> Drawing {
    Drawing {
        took: Duration::from_millis(millis),
        filter_drew,
        filter_rejected,
    }
}

/// A health check that has counted `draws` draws, each as `each` says by its number.
fn counted(
    allowed: &[&'static str],
    draws: u64,
    each: impl Fn(u64) -> (usize, bool, Drawing),
) -> Health {
    let allowed = allowed.iter().map(|check| (*check, "why".into())).collect();
    let mut health = Health::new(allowed);
    for draw in 0..draws {
        let (choices, discarded, drawn) = each(draw);
        health.count(choices, discarded, drawn);
    }
    health
}

/// What `health`'s checks say, key and value.
fn judged(health: &mut Health) -> Vec<(&'static str, String)> {
    health
        .judge()
        .into_iter()
        .map(|fact| (fact.key, fact.value))
        .collect()
}

#[test]
fn the_window_is_100_draws_and_the_fewest_judged_20() {
    let health = counted(&[], 99, |_| (1, false, Drawing::default()));
    assert!(!health.full());
    assert!(health.waiting());
    let health = counted(&[], 100, |_| (1, false, Drawing::default()));
    assert!(health.full());
    let health = counted(&[], 19, |_| (1, false, Drawing::default()));
    assert!(!health.waiting());
    let health = counted(&[], 20, |_| (1, false, Drawing::default()));
    assert!(health.waiting());
}

#[test]
fn checks_are_judged_once_and_count_nothing_after() {
    let mut health = counted(&[], 100, |_| (1, true, Drawing::default()));
    assert_eq!(judged(&mut health).len(), 1);
    assert!(!health.full());
    assert!(!health.waiting());
    health.count(1, true, drawing(5_000, 0, 0));
    assert_eq!(health.draws, 100);
    assert_eq!(health.slow("p"), None);
}

#[test]
fn more_than_3_in_4_discarded_fails_the_filter_check() {
    let mut over = counted(&[], 100, |draw| (1, draw < 76, Drawing::default()));
    assert_eq!(
        judged(&mut over),
        [(
            "filter",
            "76 of the first 100 tries were discarded, over 3 in 4".to_string()
        )]
    );
    let mut at = counted(&[], 100, |draw| (1, draw < 75, Drawing::default()));
    assert_eq!(judged(&mut at), []);
    let mut fewer = counted(&[], 20, |draw| (1, draw < 16, Drawing::default()));
    assert_eq!(
        judged(&mut fewer),
        [(
            "filter",
            "16 of the first 20 tries were discarded, over 3 in 4".to_string()
        )]
    );
}

#[test]
fn filters_rejecting_more_than_3_in_4_of_their_values_fail_the_filter_check() {
    // 1,000 values drawn over the window, 751 of them rejected.
    let each = |draw: u64| (1, false, drawing(0, 10, if draw < 51 { 8 } else { 7 }));
    let mut over = counted(&[], 100, each);
    assert_eq!(
        judged(&mut over),
        [(
            "filter",
            "filters rejected 751 of the 1,000 values they drew in the first 100 tries, over 3 in 4"
                .to_string()
        )]
    );
    let each = |draw: u64| (1, false, drawing(0, 10, if draw < 50 { 8 } else { 7 }));
    let mut at = counted(&[], 100, each);
    assert_eq!(judged(&mut at), []);
}

#[test]
fn filters_are_judged_on_20_values_or_more() {
    let mut fewer = counted(&[], 19, |_| (1, false, drawing(0, 1, 1)));
    fewer.count(1, false, drawing(0, 0, 0));
    assert_eq!(judged(&mut fewer), []);
    let mut enough = counted(&[], 20, |_| (1, false, drawing(0, 1, 1)));
    assert_eq!(judged(&mut enough).len(), 1);
}

#[test]
fn discarding_is_told_before_filters_rejecting() {
    let mut both = counted(&[], 100, |_| (1, true, drawing(0, 10, 10)));
    let said = judged(&mut both);
    assert_eq!(said.len(), 1);
    assert!(said[0].1.contains("tries were discarded"), "{said:?}");
}

#[test]
fn more_than_1_in_4_draws_of_over_10_000_choices_fail_the_large_check() {
    let mut over = counted(&[], 100, |draw| {
        (
            if draw < 26 { 10_001 } else { 10_000 },
            false,
            Drawing::default(),
        )
    });
    assert_eq!(
        judged(&mut over),
        [(
            "large",
            "26 of the first 100 draws took over 10,000 choices each, over 1 in 4".to_string()
        )]
    );
    let mut at = counted(&[], 100, |draw| {
        (
            if draw < 25 { 20_000 } else { 1 },
            false,
            Drawing::default(),
        )
    });
    assert_eq!(judged(&mut at), []);
}

#[test]
fn every_check_failed_is_said_in_order() {
    let mut both = counted(&[], 100, |_| (10_001, true, Drawing::default()));
    let keys: Vec<&str> = judged(&mut both).iter().map(|(key, _)| *key).collect();
    assert_eq!(keys, ["filter", "large"]);
}

#[test]
fn an_allowed_check_isn_t_made() {
    let mut allowed = counted(&["filter", "large"], 100, |_| {
        (10_001, true, drawing(0, 10, 10))
    });
    assert_eq!(judged(&mut allowed), []);
    let mut large = counted(&["filter"], 100, |_| (10_001, true, Drawing::default()));
    let keys: Vec<&str> = judged(&mut large).iter().map(|(key, _)| *key).collect();
    assert_eq!(keys, ["large"]);
}

#[test]
fn slow_drawing_only_warns() {
    let mut health = counted(&[], 100, |_| (10, false, drawing(20, 0, 0)));
    assert_eq!(judged(&mut health), []);
    assert_eq!(
        health.slow("draws_slowly"),
        Some(
            "proptastic: draws_slowly drew slowly: drawing its first 100 tries' values took 2.0 \
             s, not counting the checks. Bound the sizes, or say why with .allow(\"slow\", \"…\")"
                .into()
        )
    );
    let at = counted(&[], 100, |_| (10, false, drawing(10, 0, 0)));
    assert_eq!(at.slow("p"), None);
    let allowed = counted(&["slow"], 1, |_| (10, false, drawing(2_000, 0, 0)));
    assert_eq!(allowed.slow("p"), None);
}

#[test]
fn only_the_checks_can_be_allowed() {
    assert_eq!(named("filter"), Ok("filter"));
    assert_eq!(named("large"), Ok("large"));
    assert_eq!(named("slow"), Ok("slow"));
    assert_eq!(
        named("fast"),
        Err(
            "proptastic: .allow(…) names a health check, one of filter, large, slow or nondeterministic, not fast"
                .into()
        )
    );
}

#[test]
fn a_draw_is_measured_with_what_its_filters_drew() {
    let ((), drawn) = now(measured(async {
        filtered(false);
        filtered(true);
        filtered(false);
    }));
    assert_eq!((drawn.filter_drew, drawn.filter_rejected), (3, 2));
    let (seven, inner) = now(measured(async {
        filtered(true);
        let ((), inside) = measured(async { filtered(false) }).await;
        assert_eq!((inside.filter_drew, inside.filter_rejected), (1, 1));
        7
    }));
    assert_eq!(seven, 7);
    assert_eq!((inner.filter_drew, inner.filter_rejected), (1, 0));
    // Outside a measured draw a filter's value is no one's.
    filtered(false);
    assert_eq!(FILTERED.with(Cell::get), None);
}

#[test]
fn a_failure_says_each_check_then_what_to_do() {
    let failed = [
        fact(
            "filter",
            "80 of the first 100 tries were discarded, over 3 in 4".into(),
        ),
        fact(
            "large",
            "30 of the first 100 draws took over 10,000 choices each, over 1 in 4".into(),
        ),
    ];
    assert_eq!(
        failure("p failed a health check (seed 0x5eed)", &failed, None, 100),
        "p failed a health check (seed 0x5eed)\n  filter: 80 of the first 100 tries were \
         discarded, over 3 in 4\n   large: 30 of the first 100 draws took over 10,000 choices \
         each, over 1 in 4\n  ! build values that meet the filter, in place of discarding the \
         rest\n  ! bound the sizes: .of_size(at_most(…)), .of_length(at_most(…)) or \
         average_size(…)\n  ! or say why it's fine: .allow(\"filter\", \"…\")"
    );
    assert!(
        failure("h", &failed[1..], None, 100)
            .ends_with("! or say why it's fine: .allow(\"large\", \"…\")")
    );
    // The rerun line comes after the checks, and asks for no hint of its own.
    let rerun = fact("rerun", "PROPTASTIC_SEED=0x5eed cargo test".into());
    assert_eq!(
        failure("h", &failed[..1], Some(rerun), 100),
        "h\n  filter: 80 of the first 100 tries were discarded, over 3 in 4\n   rerun: \
         PROPTASTIC_SEED=0x5eed cargo test\n  ! build values that meet the filter, in place of \
         discarding the rest\n  ! or say why it's fine: .allow(\"filter\", \"…\")"
    );
}

/// Decision 160: up to 10 places, spread evenly, the first first.
#[test]
fn the_tries_run_again_are_spread_evenly_up_to_10() {
    assert_eq!(
        spread(25).collect::<Vec<_>>(),
        [0, 2, 5, 7, 10, 12, 15, 17, 20, 22]
    );
    assert_eq!(spread(3).collect::<Vec<_>>(), [0, 1, 2]);
    assert_eq!(spread(0).count(), 0);
    assert!(CHECKS.contains(&"nondeterministic"));
}
