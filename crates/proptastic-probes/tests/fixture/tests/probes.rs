//! The probes, read in an instrumented test binary as a search reads them. The counters are the
//! process's, so the test runs with one thread.

use std::collections::HashSet;
use std::hint::black_box;

use probes_fixture::{cost, kind, magic, spin};
use proptastic_probes::{Features, arm_compares, take_compares};

/// The counts after going round the loop `times` times, alone: each goes through this one call
/// site, as every input does in a search.
fn counts_spinning(times: u32) -> Vec<u8> {
    proptastic_probes::reset();
    black_box(spin(black_box(times)));
    proptastic_probes::snapshot()
}

/// The indexes where two snapshots differ.
fn differences(left: &[u8], right: &[u8]) -> Vec<usize> {
    (0..left.len().max(right.len()))
        .filter(|&index| left.get(index) != right.get(index))
        .collect()
}

fn reached_by(message: &[u8]) -> Vec<usize> {
    proptastic_probes::reset();
    black_box(kind(black_box(message)));
    proptastic_probes::reached()
}

#[test]
fn the_binary_has_counters_and_loaded_them_once() {
    let counters = proptastic_probes::counters();
    assert!(counters > 0, "no counters: the build wasn't instrumented");
    assert!(proptastic_probes::loaded() > 0);
    assert!(proptastic_probes::loaded() <= counters);
    assert!(proptastic_probes::init_calls() >= 1);
    assert_eq!(proptastic_probes::snapshot().len(), counters);

    // Handed over once for each codegen unit on macOS, the region is kept once, so no block is
    // counted twice.
    let mut addresses = HashSet::new();
    for pc in proptastic_probes::pc_table() {
        assert!(pc.dropped() || addresses.insert(pc.address), "{pc:?} twice");
    }
    assert!(addresses.len() <= counters);
}

#[test]
fn a_branch_taken_moves_the_counters() {
    let ping = reached_by(b"PING");
    let other = reached_by(b"x");

    assert!(!ping.is_empty());
    assert_ne!(ping, other);
    assert_eq!(reached_by(b"PING"), ping);
}

#[test]
fn a_count_wraps_at_256_into_its_bucket() {
    let three = counts_spinning(3);
    let wrapped = counts_spinning(3 + 256);
    let forty = counts_spinning(40);

    assert_eq!(differences(&wrapped, &three), [0_usize; 0]);
    assert_ne!(differences(&forty, &three), [0_usize; 0]);
    let mut features = Features::new();
    assert!(features.add(&three) > 0);
    assert_eq!(features.add(&wrapped), 0);
    assert!(features.add(&forty) > 0);
}

#[test]
fn a_comparison_with_a_constant_arrives() {
    arm_compares(true);
    black_box(magic(black_box(0x1234)));
    let compares = take_compares();
    arm_compares(false);

    assert!(
        compares.iter().any(|compare| compare.constant
            && compare.width == 4
            && [0xCAFE_F00D, 0x0DF0_FECA].contains(&compare.left)
            && [0x1234, 0x3412_0000].contains(&compare.right)),
        "{compares:x?}"
    );
}

#[test]
fn a_match_arrives_as_its_cases() {
    arm_compares(true);
    black_box(cost(black_box(5)));
    let compares = take_compares();
    arm_compares(false);

    let cases: HashSet<u64> = compares
        .iter()
        .filter(|compare| compare.constant && compare.right == 5)
        .map(|compare| compare.left)
        .collect();
    assert!(
        [1, 2, 16, 127].iter().all(|case| cases.contains(case)),
        "{compares:?}"
    );
}

#[test]
fn disarmed_no_comparison_is_kept() {
    arm_compares(false);
    black_box(magic(black_box(0x1234)));

    assert_eq!(take_compares(), []);
}
