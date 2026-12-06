//! The would-be `proptastic-probes` (decision D13): the callbacks the compiler's sanitizer
//! coverage calls, and a small safe API over what they record.
//!
//! The unsafe code is all here, in five places, each for one reason:
//! - `#[unsafe(no_mangle)]` on each callback, as the instrumented code calls them by their C names;
//! - the two init callbacks turn the section bounds the compiler hands them into `'static`
//!   slices, which only the compiler can promise are valid for the program's life;
//! - `__sanitizer_cov_trace_switch` reads the case table the compiler hands it;
//! - on Windows, the markers that bound the counters' and the PC table's sections, which
//!   link.exe doesn't make (`coff_bounds`).
//!
//! Everything a caller sees is safe: [`counters`], [`snapshot`], [`reached`], [`pc_table`],
//! [`reset`], [`arm_compares`] and [`take_compares`]. This crate must never be instrumented itself, or each comparison callback
//! would call itself: the wrapper skips it by name.

use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, AtomicUsize, Ordering};

/// The most modules (codegen units) the spike records; a real crate would grow a list.
const MAX_MODULES: usize = 4096;

/// One module's counters or PC table: where it starts and how many entries it has.
struct Regions {
    starts: [AtomicUsize; MAX_MODULES],
    lens: [AtomicUsize; MAX_MODULES],
    count: AtomicUsize,
    calls: AtomicUsize,
}

impl Regions {
    const fn new() -> Self {
        Self {
            starts: [const { AtomicUsize::new(0) }; MAX_MODULES],
            lens: [const { AtomicUsize::new(0) }; MAX_MODULES],
            count: AtomicUsize::new(0),
            calls: AtomicUsize::new(0),
        }
    }

    /// Called from the module constructors, before `main`: atomics only, no allocation. Each
    /// module's constructor may hand over the same bounds, those of the whole merged section (on
    /// Mach-O and COFF every codegen unit's does), so a region already known is skipped.
    fn push(&self, start: usize, len: usize) {
        self.calls.fetch_add(1, Ordering::AcqRel);
        if self.get().any(|(known, _)| known == start) {
            return;
        }
        let index = self.count.fetch_add(1, Ordering::AcqRel);
        if index < MAX_MODULES {
            self.starts[index].store(start, Ordering::Release);
            self.lens[index].store(len, Ordering::Release);
        }
    }

    fn get(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
        let count = self.count.load(Ordering::Acquire).min(MAX_MODULES);
        (0..count).map(|index| {
            (
                self.starts[index].load(Ordering::Acquire),
                self.lens[index].load(Ordering::Acquire),
            )
        })
    }
}

static COUNTERS: Regions = Regions::new();
static PCS: Regions = Regions::new();

/// Each module's 8-bit counters, in the order the modules' constructors ran.
///
/// Instrumented code bumps these with plain stores; reading them as relaxed atomics is how a
/// search reads them while the code runs on the same thread.
pub fn counters() -> Vec<&'static [AtomicU8]> {
    COUNTERS
        .get()
        .map(|(start, len)| {
            // SAFETY: `start` and `len` came from `__sanitizer_cov_8bit_counters_init`, whose
            // arguments bound a section the compiler emitted and the program keeps for its life.
            // `AtomicU8` has the same layout as `u8`.
            unsafe { std::slice::from_raw_parts(start as *const AtomicU8, len) }
        })
        .collect()
}

/// How many times the counters' init callback was called, against the regions it named.
pub fn init_calls() -> usize {
    COUNTERS.calls.load(Ordering::Acquire)
}

/// One entry of the PC table: the address of the block a counter counts, and whether that block
/// is a function's entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pc {
    pub address: usize,
    pub function_entry: bool,
}

/// Each module's PC table, in the order the modules' constructors ran: entry `i` of module `m`
/// describes counter `i` of module `m`.
pub fn pc_table() -> Vec<Vec<Pc>> {
    PCS.get()
        .map(|(start, len)| {
            // SAFETY: as for the counters: the bounds came from `__sanitizer_cov_pcs_init`, and
            // the table is pairs of pointer-sized words, the address then the flags.
            let words = unsafe { std::slice::from_raw_parts(start as *const usize, len * 2) };
            words
                .chunks_exact(2)
                .map(|pair| Pc {
                    address: pair[0],
                    function_entry: pair[1] & 1 == 1,
                })
                .collect()
        })
        .collect()
}

/// Every counter, copied, the modules one after another: what a search compares with what it has
/// seen. Read here, in code that isn't instrumented, so reading moves no counter.
pub fn snapshot() -> Vec<u8> {
    counters()
        .iter()
        .flat_map(|module| module.iter().map(|counter| counter.load(Ordering::Relaxed)))
        .collect()
}

/// The indexes, the modules one after another, of the counters that aren't zero.
pub fn reached() -> Vec<usize> {
    let mut reached = Vec::new();
    let mut index = 0;
    for module in counters() {
        for counter in module {
            if counter.load(Ordering::Relaxed) != 0 {
                reached.push(index);
            }
            index += 1;
        }
    }
    reached
}

/// Sets every counter to zero, before an input runs.
pub fn reset() {
    for module in counters() {
        for counter in module {
            counter.store(0, Ordering::Relaxed);
        }
    }
}

/// One comparison the instrumented code made: its width in bytes, whether one side was a
/// constant (the compiler puts the constant first), and both sides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Compare {
    pub width: u8,
    pub constant: bool,
    pub left: u64,
    pub right: u64,
}

/// Decision 71 keeps up to 64 comparisons an input.
const KEPT: usize = 64;

static ARMED: AtomicBool = AtomicBool::new(false);
static NEXT: AtomicUsize = AtomicUsize::new(0);
static KINDS: [AtomicU8; KEPT] = [const { AtomicU8::new(0) }; KEPT];
static LEFTS: [AtomicU64; KEPT] = [const { AtomicU64::new(0) }; KEPT];
static RIGHTS: [AtomicU64; KEPT] = [const { AtomicU64::new(0) }; KEPT];

/// Starts or stops keeping comparisons. Off a search nothing is kept, and each callback costs a
/// load and a branch.
pub fn arm_compares(armed: bool) {
    NEXT.store(0, Ordering::Relaxed);
    ARMED.store(armed, Ordering::Relaxed);
}

/// The comparisons kept since the last call, the first 64 of them, and starts again.
pub fn take_compares() -> Vec<Compare> {
    let kept = NEXT.swap(0, Ordering::Relaxed).min(KEPT);
    (0..kept)
        .map(|index| {
            let kind = KINDS[index].load(Ordering::Relaxed);
            Compare {
                width: kind & 0x7f,
                constant: kind & 0x80 != 0,
                left: LEFTS[index].load(Ordering::Relaxed),
                right: RIGHTS[index].load(Ordering::Relaxed),
            }
        })
        .collect()
}

#[inline(always)]
fn keep(width: u8, constant: bool, left: u64, right: u64) {
    if !ARMED.load(Ordering::Relaxed) {
        return;
    }
    let index = NEXT.fetch_add(1, Ordering::Relaxed);
    if index < KEPT {
        KINDS[index].store(width | if constant { 0x80 } else { 0 }, Ordering::Relaxed);
        LEFTS[index].store(left, Ordering::Relaxed);
        RIGHTS[index].store(right, Ordering::Relaxed);
    }
}

/// Called once for each instrumented module, from its constructor, with its counters.
#[unsafe(no_mangle)]
pub extern "C" fn __sanitizer_cov_8bit_counters_init(start: *mut u8, stop: *mut u8) {
    COUNTERS.push(start as usize, stop as usize - start as usize);
}

/// Called once for each instrumented module, from its constructor, with its PC table.
#[unsafe(no_mangle)]
pub extern "C" fn __sanitizer_cov_pcs_init(start: *const usize, stop: *const usize) {
    let words = (stop as usize - start as usize) / std::mem::size_of::<usize>();
    PCS.push(start as usize, words / 2);
}

macro_rules! compares {
    ($($name:ident, $const_name:ident, $ty:ty, $width:literal;)*) => {$(
        #[unsafe(no_mangle)]
        pub extern "C" fn $name(left: $ty, right: $ty) {
            keep($width, false, left as u64, right as u64);
        }

        #[unsafe(no_mangle)]
        pub extern "C" fn $const_name(left: $ty, right: $ty) {
            keep($width, true, left as u64, right as u64);
        }
    )*};
}

/// link.exe has no `__start_`/`__stop_` symbols for a section, which the instrumented code's
/// constructors refer to. It does sort the parts of a section named `name$suffix` by suffix, so,
/// as compiler-rt's runtime does, a marker goes before (`$A`) and after (`$Z`) the compiler's
/// `$M` parts. LLVM adds 8 to the start, so each start is a `u64`. The counters' markers are
/// `static mut` so that their section is writable, as the counters' is.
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

compares! {
    __sanitizer_cov_trace_cmp1, __sanitizer_cov_trace_const_cmp1, u8, 1;
    __sanitizer_cov_trace_cmp2, __sanitizer_cov_trace_const_cmp2, u16, 2;
    __sanitizer_cov_trace_cmp4, __sanitizer_cov_trace_const_cmp4, u32, 4;
    __sanitizer_cov_trace_cmp8, __sanitizer_cov_trace_const_cmp8, u64, 8;
}

/// A `match` the compiler kept as a switch: `cases` is the count, the width in bits, then each
/// case's value. Kept as a constant comparison against each case.
///
/// # Safety
///
/// Only the compiler calls it, with a table it emitted.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __sanitizer_cov_trace_switch(value: u64, cases: *const u64) {
    if !ARMED.load(Ordering::Relaxed) {
        return;
    }
    // SAFETY: the compiler's table starts with the count and the width, then that many cases.
    let header = unsafe { std::slice::from_raw_parts(cases, 2) };
    let table = unsafe { std::slice::from_raw_parts(cases.add(2), header[0] as usize) };
    let width = (header[1] / 8) as u8;
    for case in table {
        keep(width, true, *case, value);
    }
}
