//! The comparisons the instrumented code makes, kept while a search asks for them: the values its
//! branches wait for, which feed the search's dictionary (decision 71).
//!
//! Integer comparisons and `match`es arrive, the constant first. A `str` or a slice longer than a
//! word doesn't: its equality ends in `memcmp`, which isn't instrumented, so only the length
//! comparison is seen (R23). An optimised build may compare a word read big-endian with the
//! constant byte-swapped, so a search tries each value both ways round.

use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, AtomicUsize, Ordering};

/// Decision 71 keeps up to 64 comparisons an input.
const MOST: usize = 64;

/// A kind's bit for a comparison with a constant; the bits below it are the width.
const CONSTANT: u8 = 0x80;

/// One comparison the instrumented code made: its width in bytes, whether one side was a
/// constant, which the compiler puts first, and both sides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Compare {
    /// The width of the values compared, in bytes: 1, 2, 4 or 8.
    pub width: u8,
    /// Whether one side was a constant, which the compiler puts on the left.
    pub constant: bool,
    /// The left side's value, the constant when there is one, widened to 64 bits.
    pub left: u64,
    /// The right side's value, widened to 64 bits.
    pub right: u64,
}

/// The comparisons kept since they were last taken, the first [`MOST`]: atomics, as any thread
/// running instrumented code makes them.
pub(crate) struct Kept {
    armed: AtomicBool,
    next: AtomicUsize,
    kinds: [AtomicU8; MOST],
    lefts: [AtomicU64; MOST],
    rights: [AtomicU64; MOST],
}

/// The process's comparisons, which the callbacks keep.
pub(crate) static COMPARES: Kept = Kept::new();

impl Kept {
    pub(crate) const fn new() -> Self {
        Self {
            armed: AtomicBool::new(false),
            next: AtomicUsize::new(0),
            kinds: [const { AtomicU8::new(0) }; MOST],
            lefts: [const { AtomicU64::new(0) }; MOST],
            rights: [const { AtomicU64::new(0) }; MOST],
        }
    }

    /// Starts or stops keeping comparisons, forgetting those kept.
    pub(crate) fn arm(&self, armed: bool) {
        self.next.store(0, Ordering::Relaxed);
        self.armed.store(armed, Ordering::Relaxed);
    }

    pub(crate) fn armed(&self) -> bool {
        self.armed.load(Ordering::Relaxed)
    }

    /// Keeps one comparison, if armed and fewer than [`MOST`] are kept. Off a search, a load and a
    /// branch.
    pub(crate) fn keep(&self, compare: Compare) {
        if !self.armed() {
            return;
        }
        let index = self.next.fetch_add(1, Ordering::Relaxed);
        if index < MOST {
            let constant = if compare.constant { CONSTANT } else { 0 };
            self.kinds[index].store(compare.width | constant, Ordering::Relaxed);
            self.lefts[index].store(compare.left, Ordering::Relaxed);
            self.rights[index].store(compare.right, Ordering::Relaxed);
        }
    }

    /// A `match` the compiler kept as a switch on `value`, `bits` wide: a comparison of each case,
    /// the constant, with the value.
    pub(crate) fn switch(&self, value: u64, bits: u64, cases: &[u64]) {
        let width = (bits / 8) as u8;
        for &case in cases {
            self.keep(Compare {
                width,
                constant: true,
                left: case,
                right: value,
            });
        }
    }

    /// The comparisons kept since the last take, in the order made, and starts again.
    pub(crate) fn take(&self) -> Vec<Compare> {
        let kept = self.next.swap(0, Ordering::Relaxed).min(MOST);
        (0..kept)
            .map(|index| {
                let kind = self.kinds[index].load(Ordering::Relaxed);
                Compare {
                    width: kind & !CONSTANT,
                    constant: kind & CONSTANT != 0,
                    left: self.lefts[index].load(Ordering::Relaxed),
                    right: self.rights[index].load(Ordering::Relaxed),
                }
            })
            .collect()
    }
}

/// Starts keeping the comparisons the instrumented code makes, `true`, or stops, `false`; either
/// forgets those kept. Off a search nothing is kept.
pub fn arm_compares(armed: bool) {
    COMPARES.arm(armed);
}

/// The comparisons made since the last call or since they were armed, the first 64 of them, in
/// the order made; the next call starts again.
pub fn take_compares() -> Vec<Compare> {
    COMPARES.take()
}

#[cfg(test)]
mod tests;
