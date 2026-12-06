// RS2's flag probe's callbacks, compiled by rustc alone and never instrumented: compiled with
// the comparison hooks, the callbacks call themselves through the `match` in an inlined atomic,
// and the probe overflows its stack.
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

static COUNTERS: AtomicUsize = AtomicUsize::new(0);
static PCS: AtomicUsize = AtomicUsize::new(0);
static COMPARES: AtomicUsize = AtomicUsize::new(0);

#[unsafe(no_mangle)]
pub extern "C" fn __sanitizer_cov_8bit_counters_init(start: *mut u8, stop: *mut u8) {
    COUNTERS.fetch_add(stop as usize - start as usize, Relaxed);
}

#[unsafe(no_mangle)]
pub extern "C" fn __sanitizer_cov_pcs_init(start: *const usize, stop: *const usize) {
    PCS.fetch_add(
        (stop as usize - start as usize) / (2 * size_of::<usize>()),
        Relaxed,
    );
}

macro_rules! compares {
    ($($name:ident: $ty:ty),*) => {$(
        #[unsafe(no_mangle)]
        pub extern "C" fn $name(_: $ty, _: $ty) {
            COMPARES.fetch_add(1, Relaxed);
        }
    )*};
}

compares!(
    __sanitizer_cov_trace_cmp1: u8, __sanitizer_cov_trace_cmp2: u16,
    __sanitizer_cov_trace_cmp4: u32, __sanitizer_cov_trace_cmp8: u64,
    __sanitizer_cov_trace_const_cmp1: u8, __sanitizer_cov_trace_const_cmp2: u16,
    __sanitizer_cov_trace_const_cmp4: u32, __sanitizer_cov_trace_const_cmp8: u64,
    __sanitizer_cov_trace_switch: u64
);

/// What the callbacks saw: counters, PC-table entries and comparisons.
pub fn seen() -> (usize, usize, usize) {
    (
        COUNTERS.load(Relaxed),
        PCS.load(Relaxed),
        COMPARES.load(Relaxed),
    )
}
