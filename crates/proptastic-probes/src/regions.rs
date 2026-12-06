//! Where the instrumented code's counters and PC table are: the regions the compiler's module
//! constructors hand over, each kept once.
//!
//! The constructors run before `main`, one after another, so keeping a region is atomics only,
//! with no allocation and no lock. A binary's instrumented code is one region on Linux, macOS and
//! Windows, but macOS hands it over once for each codegen unit (137 times in RS2's test binary),
//! each time with the same bounds: a region already kept is skipped.

use std::sync::atomic::{AtomicUsize, Ordering};

/// The most regions kept: one for the binary, and one for each instrumented library it loads.
pub(crate) const MOST: usize = 64;

/// The regions handed over so far: where each starts, and how many entries it has.
pub(crate) struct Regions {
    starts: [AtomicUsize; MOST],
    lens: [AtomicUsize; MOST],
    kept: AtomicUsize,
    calls: AtomicUsize,
}

impl Regions {
    pub(crate) const fn new() -> Self {
        Self {
            starts: [const { AtomicUsize::new(0) }; MOST],
            lens: [const { AtomicUsize::new(0) }; MOST],
            kept: AtomicUsize::new(0),
            calls: AtomicUsize::new(0),
        }
    }

    /// Keeps the region at `start` with `len` entries, unless one at `start` is already kept or
    /// [`MOST`] are; whether it was kept.
    ///
    /// Only the module constructors call it, one at a time, so the slot is filled before the
    /// count that makes it seen.
    pub(crate) fn keep(&self, start: usize, len: usize) -> bool {
        self.calls.fetch_add(1, Ordering::AcqRel);
        let index = self.kept.load(Ordering::Acquire);
        if index == MOST || self.iter().any(|(known, _)| known == start) {
            return false;
        }
        self.starts[index].store(start, Ordering::Release);
        self.lens[index].store(len, Ordering::Release);
        self.kept.store(index + 1, Ordering::Release);
        true
    }

    /// Each region kept, `(start, len)`, in the order they were handed over.
    pub(crate) fn iter(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
        let kept = self.kept.load(Ordering::Acquire);
        (0..kept).map(|index| {
            (
                self.starts[index].load(Ordering::Acquire),
                self.lens[index].load(Ordering::Acquire),
            )
        })
    }

    /// How many times a region was handed over, kept or not.
    pub(crate) fn calls(&self) -> usize {
        self.calls.load(Ordering::Acquire)
    }
}

#[cfg(test)]
mod tests;
