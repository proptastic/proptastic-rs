use super::*;
use crate::domains::{replayed, sampled};
use crate::integers;

#[test]
fn booleans_are_false_then_true() {
    assert_eq!(replayed(booleans(), ""), (false, "0/1".into()));
    assert!(replayed(booleans(), "1").0);
    let trues = sampled(booleans(), 4, 4000).iter().filter(|b| **b).count();
    assert!((1800..2200).contains(&trues), "{trues}");
}

#[test]
fn elements_pick_by_index_the_first_the_simplest() {
    let sides = elements(["buy", "sell", "hold"]);
    assert_eq!(replayed(&sides, ""), ("buy", "0/2".into()));
    assert_eq!(replayed(&sides, "2"), ("hold", "2/2".into()));
    let drawn = sampled(&sides, 5, 3000);
    let holds = drawn.iter().filter(|side| **side == "hold").count();
    assert!((900..1100).contains(&holds), "{holds}");
}

#[test]
fn elements_need_a_value() {
    let refused = std::panic::catch_unwind(|| elements(Vec::<u8>::new()))
        .err()
        .unwrap();
    let message = refused.downcast_ref::<&str>().map(|text| text.to_string());
    let message = message
        .or_else(|| refused.downcast_ref::<String>().cloned())
        .unwrap();
    assert_eq!(message, "proptastic: elements(…) needs at least one value");
}

#[test]
fn one_of_picks_a_part_then_draws_from_it() {
    let parts = one_of((integers::<u8>().at_most(3), 10..=12_u8));
    assert_eq!(replayed(&parts, "0 3"), (3, "0/1 3/3".into()));
    assert_eq!(replayed(&parts, "1 2"), (12, "1/1 2/2".into()));
    let eight = one_of((0..=0_u8, 1..=1, 2..=2, 3..=3, 4..=4, 5..=5, 6..=6, 7..=7));
    assert_eq!(replayed(&eight, "7 0"), (7, "7/7 0/0".into()));
    assert_eq!(replayed(one_of((5..=5_u8,)), ""), (5, "0/0 0/0".into()));
}

#[test]
fn a_weighted_part_takes_its_weight_s_share_of_picks() {
    let parts = one_of((weighted(3, 0..=0_u8), 1..=1_u8, weighted(2, 2..=2_u8)));
    let picked: Vec<u8> = (0..6)
        .map(|pick| replayed(&parts, &pick.to_string()).0)
        .collect();
    assert_eq!(picked, [0, 0, 0, 1, 2, 2]);
    assert_eq!(replayed(&parts, "").1, "0/5 0/0");
    let drawn = sampled(&parts, 6, 6000);
    let firsts = drawn.iter().filter(|part| **part == 0).count();
    assert!((2800..3200).contains(&firsts), "{firsts}");
}

#[test]
fn a_weight_must_be_at_least_one() {
    let refused = std::panic::catch_unwind(|| weighted(0, booleans()))
        .err()
        .unwrap();
    let message = refused.downcast_ref::<String>().unwrap();
    assert_eq!(
        message,
        "proptastic: weighted(…) needs a weight of 1 or more, not 0"
    );
    assert_eq!(weighted(1, booleans()).weight(), 1);
}
