use super::{MOST, Regions};

#[test]
fn a_region_is_kept_with_its_length() {
    let regions = Regions::new();

    assert!(regions.keep(4096, 12));
    assert!(regions.keep(8192, 3));

    assert_eq!(regions.iter().collect::<Vec<_>>(), [(4096, 12), (8192, 3)]);
    assert_eq!(regions.calls(), 2);
}

#[test]
fn a_region_handed_over_again_is_skipped_but_counted() {
    let regions = Regions::new();

    assert!(regions.keep(4096, 12));
    assert!(!regions.keep(4096, 12));
    assert!(!regions.keep(4096, 12));

    assert_eq!(regions.iter().collect::<Vec<_>>(), [(4096, 12)]);
    assert_eq!(regions.calls(), 3);
}

#[test]
fn past_the_most_a_region_is_not_kept() {
    let regions = Regions::new();
    for index in 0..MOST {
        assert!(regions.keep(4096 * (index + 1), 1));
    }

    assert!(!regions.keep(4096 * (MOST + 1), 1));

    assert_eq!(regions.iter().count(), MOST);
    assert_eq!(regions.iter().last(), Some((4096 * MOST, 1)));
}

#[test]
fn nothing_handed_over_is_nothing_kept() {
    let regions = Regions::new();

    assert_eq!(regions.iter().count(), 0);
    assert_eq!(regions.calls(), 0);
}
