//! The callbacks the compiler's sanitizer coverage calls, by the C names LLVM gives them. With one
//! undefined, an instrumented binary doesn't link, and nothing can be weak on stable, so every
//! one a level-3 build with inline 8-bit counters, the PC table and trace-compares can call is
//! here (R14). Each does as little as it can: they run before `main`, or on every comparison.

use crate::compares::{COMPARES, Compare};
use crate::counters::{COUNTERS, PCS};

/// Called from each instrumented module's constructor, before `main`, with its counters.
#[expect(unsafe_code, reason = "the instrumented code calls it by its C name")]
#[unsafe(no_mangle)]
pub extern "C" fn __sanitizer_cov_8bit_counters_init(start: *mut u8, stop: *mut u8) {
    let (start, stop) = (start as usize, stop as usize);
    COUNTERS.keep(start, stop.saturating_sub(start));
}

/// Called from each instrumented module's constructor, before `main`, with its PC table: two
/// words for each counter.
#[expect(unsafe_code, reason = "the instrumented code calls it by its C name")]
#[unsafe(no_mangle)]
pub extern "C" fn __sanitizer_cov_pcs_init(start: *const usize, stop: *const usize) {
    let (start, stop) = (start as usize, stop as usize);
    let entries = stop.saturating_sub(start) / (2 * size_of::<usize>());
    PCS.keep(start, entries);
}

/// A comparison callback for each width, of two values and of a constant with a value.
macro_rules! compares {
    ($($name:ident, $constant:ident, $type:ty, $width:literal;)*) => {$(
        #[doc = concat!("A comparison of two ", stringify!($type), "s.")]
        #[expect(unsafe_code, reason = "the instrumented code calls it by its C name")]
        #[unsafe(no_mangle)]
        pub extern "C" fn $name(left: $type, right: $type) {
            keep($width, false, left.into(), right.into());
        }

        #[doc = concat!("A comparison of a constant ", stringify!($type), ", `left`, with a value.")]
        #[expect(unsafe_code, reason = "the instrumented code calls it by its C name")]
        #[unsafe(no_mangle)]
        pub extern "C" fn $constant(left: $type, right: $type) {
            keep($width, true, left.into(), right.into());
        }
    )*};
}

compares! {
    __sanitizer_cov_trace_cmp1, __sanitizer_cov_trace_const_cmp1, u8, 1;
    __sanitizer_cov_trace_cmp2, __sanitizer_cov_trace_const_cmp2, u16, 2;
    __sanitizer_cov_trace_cmp4, __sanitizer_cov_trace_const_cmp4, u32, 4;
    __sanitizer_cov_trace_cmp8, __sanitizer_cov_trace_const_cmp8, u64, 8;
}

fn keep(width: u8, constant: bool, left: u64, right: u64) {
    COMPARES.keep(Compare {
        width,
        constant,
        left,
        right,
    });
}

/// A `match` the compiler kept as a switch: `cases` is how many cases, their width in bits, then
/// each case's value. Kept as a comparison of each case, a constant, with the value.
///
/// # Safety
///
/// `cases` points at such a table, as the compiler's instrumented code always passes.
#[expect(
    unsafe_code,
    reason = "the instrumented code calls it by its C name, with a raw table"
)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __sanitizer_cov_trace_switch(value: u64, cases: *const u64) {
    if !COMPARES.armed() {
        return;
    }
    // SAFETY: the caller's table starts with the count and the width, then that many cases, all
    // `u64`s in a constant the compiler emitted.
    let (count, bits) = unsafe { (*cases, *cases.add(1)) };
    // SAFETY: as above: the `count` cases follow the two words of the header.
    let table = unsafe { std::slice::from_raw_parts(cases.add(2), count as usize) };
    COMPARES.switch(value, bits, table);
}

#[cfg(test)]
mod tests;
