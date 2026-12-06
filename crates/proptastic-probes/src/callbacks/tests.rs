//! The comparison callbacks, called as the instrumented code calls them. The process keeps one
//! set of comparisons, so the tests take turns.

use std::sync::{Mutex, MutexGuard};

use super::*;
use crate::{arm_compares, take_compares};

static TURN: Mutex<()> = Mutex::new(());

fn armed() -> MutexGuard<'static, ()> {
    let turn = TURN.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    arm_compares(true);
    turn
}

fn compare(width: u8, constant: bool, left: u64, right: u64) -> Compare {
    Compare {
        width,
        constant,
        left,
        right,
    }
}

#[test]
fn each_comparison_arrives_with_its_width_and_whether_one_side_was_constant() {
    let _turn = armed();

    __sanitizer_cov_trace_cmp1(1, 2);
    __sanitizer_cov_trace_const_cmp1(b'P', 0x51);
    __sanitizer_cov_trace_cmp2(3, 4);
    __sanitizer_cov_trace_const_cmp2(0xBEEF, 5);
    __sanitizer_cov_trace_cmp4(6, 7);
    __sanitizer_cov_trace_const_cmp4(0xCAFE_F00D, 8);
    __sanitizer_cov_trace_cmp8(9, u64::MAX);
    __sanitizer_cov_trace_const_cmp8(0x0123_4567_89AB_CDEF, 10);

    assert_eq!(
        take_compares(),
        [
            compare(1, false, 1, 2),
            compare(1, true, 0x50, 0x51),
            compare(2, false, 3, 4),
            compare(2, true, 0xBEEF, 5),
            compare(4, false, 6, 7),
            compare(4, true, 0xCAFE_F00D, 8),
            compare(8, false, 9, u64::MAX),
            compare(8, true, 0x0123_4567_89AB_CDEF, 10),
        ]
    );
}

#[test]
fn a_switch_arrives_as_each_case_compared_with_the_value() {
    let _turn = armed();
    let cases: [u64; 6] = [4, 8, 1, 2, 16, 127];

    #[expect(
        unsafe_code,
        reason = "the callback reads a table as the compiler emits one"
    )]
    // SAFETY: the table is the count, the width in bits, then that many cases.
    unsafe {
        __sanitizer_cov_trace_switch(16, cases.as_ptr());
    }

    assert_eq!(
        take_compares(),
        [1, 2, 16, 127].map(|case| compare(1, true, case, 16))
    );
}

#[test]
fn disarmed_nothing_arrives() {
    let _turn = armed();
    arm_compares(false);
    let cases: [u64; 3] = [1, 64, 7];

    __sanitizer_cov_trace_const_cmp4(1, 2);
    #[expect(
        unsafe_code,
        reason = "the callback reads a table as the compiler emits one"
    )]
    // SAFETY: the table is the count, the width in bits, then that many cases.
    unsafe {
        __sanitizer_cov_trace_switch(7, cases.as_ptr());
    }

    assert_eq!(take_compares(), []);
}
