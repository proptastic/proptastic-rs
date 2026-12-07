use std::time::Duration;

use super::*;

/// A step is its whole nanoseconds, written as its `Debug`; a negative one, or one past 64 bits,
/// is 0, which no grid divides a day by.
#[test]
fn a_step_is_its_nanoseconds_or_0_past_what_a_grid_takes() {
    assert_eq!(
        step_of(Duration::new(2, 5)),
        (2_000_000_005, "2.000000005s".to_string())
    );
    assert_eq!(step_of(Duration::from_secs(u64::MAX)).0, 0);
    assert_eq!(
        step_of(Duration::from_secs(18_446_744_073)).0,
        18_446_744_073_000_000_000
    );
    assert_eq!(step_of(Duration::from_secs(18_446_744_074)).0, 0);
}
