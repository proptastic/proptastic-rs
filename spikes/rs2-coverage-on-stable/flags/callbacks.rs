// RS2's flag probe's callbacks, compiled by rustc alone and never instrumented: compiled with
// the comparison hooks, the callbacks call themselves through the `match` in an inlined atomic,
// and the probe overflows its stack. Each module's constructor may hand over the same bounds,
// those of the whole section, so the largest is kept, not the sum.
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

static COUNTERS: AtomicUsize = AtomicUsize::new(0);
static PCS: AtomicUsize = AtomicUsize::new(0);
static COMPARES: AtomicUsize = AtomicUsize::new(0);

#[unsafe(no_mangle)]
pub extern "C" fn __sanitizer_cov_8bit_counters_init(start: *mut u8, stop: *mut u8) {
    COUNTERS.fetch_max(stop as usize - start as usize, Relaxed);
}

#[unsafe(no_mangle)]
pub extern "C" fn __sanitizer_cov_pcs_init(start: *const usize, stop: *const usize) {
    PCS.fetch_max(
        (stop as usize - start as usize) / (2 * size_of::<usize>()),
        Relaxed,
    );
}

// link.exe makes no `__start_`/`__stop_` symbols: markers sorted before and after the
// compiler's `$M` parts of each section, as in probes/src/lib.rs.
#[cfg(all(windows, target_env = "msvc"))]
#[allow(non_upper_case_globals)]
mod coff_bounds {
    #[unsafe(no_mangle)]
    #[unsafe(link_section = ".SCOV$CA")]
    static mut __start___sancov_cntrs: u64 = 0;
    #[unsafe(no_mangle)]
    #[unsafe(link_section = ".SCOV$CZ")]
    static mut __stop___sancov_cntrs: u64 = 0;
    #[unsafe(no_mangle)]
    #[unsafe(link_section = ".SCOVP$A")]
    static __start___sancov_pcs: u64 = 0;
    #[unsafe(no_mangle)]
    #[unsafe(link_section = ".SCOVP$Z")]
    static __stop___sancov_pcs: u64 = 0;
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
