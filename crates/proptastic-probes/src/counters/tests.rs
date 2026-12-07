//! The counters and the PC table, handed over as the compiler's constructors do, from statics of
//! the tests' own. The process has one set, so the tests take turns.

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{LazyLock, Mutex, MutexGuard};

use super::{WORD, edges_of, leave_out, loaded_of, split};
use crate::callbacks::{__sanitizer_cov_8bit_counters_init, __sanitizer_cov_pcs_init};
use crate::{
    Features, Pc, counters, edges, init_calls, leave_out_unguiding, loaded, pc_table, reached,
    reset,
};
use crate::{snapshot, snapshot_into};

/// Where the counters handed over start in [`COUNTS`], past a word's bound.
const FIRST: usize = 3;

/// How many counters are handed over: a head, words, and a tail.
const LEN: usize = 35;

/// The counters, aligned past a word, with bytes either side that aren't handed over.
#[repr(C, align(16))]
struct Aligned([AtomicU8; 48]);

static COUNTS: Aligned = Aligned([const { AtomicU8::new(0) }; 48]);

/// The PC table: an address for each counter, every tenth a function's entry; the third from
/// last a function of this crate's, which is proptastic's and never counts; and the last two
/// dropped by the linker, at 0 and 1.
static TABLE: LazyLock<[usize; 2 * LEN]> = LazyLock::new(|| {
    let mut table = [0; 2 * LEN];
    for entry in 0..LEN {
        table[2 * entry] = match entry {
            PROPTASTICS => crate::counters::reset as *const () as usize,
            _ if entry > PROPTASTICS => entry - (LEN - 2),
            _ => 0x10000 + 16 * entry,
        };
        table[2 * entry + 1] = usize::from(entry % 10 == 0);
    }
    table
});

/// The entry in a function of proptastic's.
const PROPTASTICS: usize = LEN - 3;

static TURN: Mutex<()> = Mutex::new(());

/// Takes the turn to read the counters, then hands them and the PC table over, twice each, as
/// macOS's codegen units do, and sets every byte of [`COUNTS`] to 0.
fn installed() -> MutexGuard<'static, ()> {
    let turn = TURN.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    handed_over();
    turn
}

/// Hands the counters and the PC table over, twice each, and sets every byte of [`COUNTS`] to 0:
/// only with the turn held, so no other test's hand-overs land between a count and its check.
fn handed_over() {
    let start = COUNTS.0[FIRST].as_ptr();
    let stop = COUNTS.0[FIRST + LEN - 1].as_ptr().wrapping_add(1);
    let table = TABLE.as_ptr_range();
    for _ in 0..2 {
        __sanitizer_cov_8bit_counters_init(start, stop);
        __sanitizer_cov_pcs_init(table.start, table.end);
    }
    COUNTS
        .0
        .iter()
        .for_each(|count| count.store(0, Ordering::Relaxed));
}

fn set(index: usize, count: u8) {
    COUNTS.0[index].store(count, Ordering::Relaxed);
}

#[test]
fn a_region_handed_over_again_is_counted_once() {
    let _turn = installed();
    let calls = init_calls();

    // Again within the same turn: another test's hand-overs, between the count and the check,
    // would count too.
    handed_over();

    assert_eq!(counters(), LEN);
    assert_eq!(init_calls(), calls + 2);
}

#[test]
fn a_count_is_read_at_its_counters_index() {
    let _turn = installed();
    set(FIRST, 1);
    set(FIRST + 7, 2);
    set(FIRST + LEN - 1, 255);

    let mut expected = vec![0; LEN];
    expected[0] = 1;
    expected[7] = 2;
    expected[LEN - 1] = 255;
    assert_eq!(snapshot(), expected);
    assert_eq!(reached(), [0, 7, LEN - 1]);
}

#[test]
fn the_bytes_either_side_are_not_counters() {
    let _turn = installed();
    set(FIRST - 1, 9);
    set(FIRST + LEN, 9);

    assert_eq!(snapshot(), vec![0; LEN]);
    assert_eq!(reached(), [0_usize; 0]);
}

#[test]
fn reset_sets_every_counter_to_zero_and_nothing_else() {
    let _turn = installed();
    COUNTS
        .0
        .iter()
        .for_each(|count| count.store(7, Ordering::Relaxed));

    reset();

    assert_eq!(snapshot(), vec![0; LEN]);
    assert_eq!(COUNTS.0[FIRST - 1].load(Ordering::Relaxed), 7);
    assert_eq!(COUNTS.0[FIRST + LEN].load(Ordering::Relaxed), 7);
}

#[test]
fn a_snapshot_into_a_buffer_empties_it_first() {
    let _turn = installed();
    set(FIRST + 1, 4);
    let mut counts = vec![1; 3];

    snapshot_into(&mut counts);

    assert_eq!(counts.len(), LEN);
    assert_eq!(counts[..3], [0, 4, 0]);
}

#[test]
fn the_pc_table_pairs_each_address_with_whether_it_starts_a_function() {
    let _turn = installed();

    let table = pc_table();

    assert_eq!(table.len(), LEN);
    let first = Pc {
        address: 0x10000,
        function_entry: true,
    };
    let second = Pc {
        address: 0x10010,
        function_entry: false,
    };
    assert_eq!(table[..2], [first, second]);
    assert!(table[10].function_entry);
}

#[test]
fn the_branches_loaded_leave_out_what_the_linker_dropped_and_proptastics_own() {
    let _turn = installed();

    // Where the binary's symbols can be read, the entry in proptastic's function is left out.
    let attributable = cfg!(any(target_os = "linux", target_os = "macos"));
    assert_eq!(loaded(), LEN - 2 - usize::from(attributable));
}

#[test]
fn the_edges_reached_leave_out_proptastics_own() {
    let _turn = installed();
    let mut features = Features::new();
    let mut counts = vec![0; LEN];
    counts[0] = 1;
    counts[PROPTASTICS] = 1;
    features.add(&counts);

    let attributable = cfg!(any(target_os = "linux", target_os = "macos"));
    assert_eq!(edges(&features), 2 - usize::from(attributable));
}

#[test]
fn proptastics_own_counts_never_guide_a_search() {
    let _turn = installed();
    let mut counts = vec![1; LEN];
    leave_out_unguiding(&mut counts);

    // Where the binary's symbols can be read, the entry in proptastic's function guides nothing,
    // nor do the two the linker dropped, whose counters no input reaches; where they can't, every
    // count is left as it was.
    let attributable = cfg!(any(target_os = "linux", target_os = "macos"));
    assert_eq!(counts[0], 1);
    assert_eq!(counts[PROPTASTICS], u8::from(!attributable));
    let guiding = counts.iter().filter(|count| **count == 1).count();
    assert_eq!(guiding, if attributable { LEN - 3 } else { LEN });
}

#[test]
fn without_symbols_every_entry_the_linker_kept_counts() {
    let pcs = [0x10000, 0, 0x10010, 1].map(|address| Pc {
        address,
        function_entry: false,
    });

    assert_eq!(loaded_of(None, &pcs, 4), 2);
    assert_eq!(loaded_of(None, &pcs, 1), 0, "never fewer than none");
    assert_eq!(loaded_of(Some(&[true, false, true, true]), &pcs, 4), 3);
}

#[test]
fn the_edges_counted_are_those_owned_and_any_past_the_table() {
    let mut features = Features::new();
    features.add(&[1, 1, 0, 1]);

    assert_eq!(edges_of(None, &features), 3);
    assert_eq!(edges_of(Some(&[true, false, false, false]), &features), 1);
    assert_eq!(edges_of(Some(&[false, true]), &features), 2);
}

#[test]
fn an_address_in_the_first_page_was_dropped() {
    let at = |address| Pc {
        address,
        function_entry: false,
    };

    assert!(at(1).dropped());
    assert!(at(4095).dropped());
    assert!(!at(4096).dropped());
}

#[test]
fn a_region_splits_where_words_can_be_read() {
    assert_eq!(split(0, 2 * WORD + 3), (0, 2, 3));
    assert_eq!(split(1, 2 * WORD), (WORD - 1, 1, 1));
    assert_eq!(split(WORD, WORD), (0, 1, 0));
    assert_eq!(split(1, 3), (3, 0, 0));
    assert_eq!(split(2, 0), (0, 0, 0));
}

#[test]
fn the_counts_that_dont_guide_are_left_out_where_the_symbols_say_which_they_are() {
    let mut counts = vec![3, 1, 7, 2];
    leave_out(Some(&[true, false, true, false]), &mut counts);
    assert_eq!(counts, [3, 0, 7, 0]);
    let mut unread = vec![3, 1];
    leave_out(None, &mut unread);
    assert_eq!(unread, [3, 1]);
}
