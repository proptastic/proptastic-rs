use super::{Features, bucket};

#[test]
fn a_count_falls_in_its_bucket() {
    let buckets = [
        (0, None),
        (1, Some(0)),
        (2, Some(1)),
        (3, Some(2)),
        (4, Some(3)),
        (7, Some(3)),
        (8, Some(4)),
        (15, Some(4)),
        (16, Some(5)),
        (31, Some(5)),
        (32, Some(6)),
        (127, Some(6)),
        (128, Some(7)),
        (255, Some(7)),
    ];
    for (count, expected) in buckets {
        assert_eq!(bucket(count), expected, "the bucket of {count}");
    }
}

#[test]
fn each_counter_at_a_new_bucket_is_a_feature() {
    let mut features = Features::new();

    assert_eq!(features.add(&[1, 0, 5, 200]), 3);

    assert_eq!(features.count(), 3);
    assert_eq!(features.edges(), 3);
}

#[test]
fn the_same_counts_again_reach_nothing_new() {
    let mut features = Features::new();
    features.add(&[1, 0, 5]);

    assert_eq!(features.add(&[1, 0, 6]), 0);

    assert_eq!(features.count(), 2);
}

#[test]
fn a_counter_reached_at_another_bucket_is_a_feature_but_not_an_edge() {
    let mut features = Features::new();
    features.add(&[1, 0]);

    assert_eq!(features.add(&[2, 0]), 1);

    assert_eq!(features.count(), 2);
    assert_eq!(features.edges(), 1);
}

#[test]
fn a_longer_snapshot_adds_its_counters() {
    let mut features = Features::new();
    features.add(&[1]);

    assert_eq!(features.add(&[1, 0, 3]), 1);
    assert_eq!(features.add(&[0]), 0);
    assert_eq!(features.add(&[1, 0, 3]), 0);

    assert_eq!(features.edges(), 2);
}

#[test]
fn a_count_that_wrapped_to_zero_reaches_nothing() {
    let mut features = Features::new();

    assert_eq!(features.add(&[0, 0]), 0);

    assert_eq!(features.count(), 0);
    assert_eq!(features.edges(), 0);
}

#[test]
fn the_probes_reached_are_the_counters_seen_in_a_bucket() {
    let mut features = Features::new();
    features.add(&[0, 3, 0, 1]);
    features.add(&[0, 0, 0, 200]);

    assert_eq!(features.reached().collect::<Vec<_>>(), [1, 3]);
}
