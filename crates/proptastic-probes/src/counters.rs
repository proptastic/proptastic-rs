//! The counters and the PC table, read safely: how many there are, how many the binary loaded,
//! what an input reached, and starting again before the next.
//!
//! The instrumented code bumps its counters with plain adds, one byte for each edge. They are read
//! and reset here, in code that isn't instrumented, so reading them moves none, a word at a time
//! where the region is aligned to one: a binary has thousands, and a search reads them after every
//! input.

use std::sync::atomic::{AtomicU8, AtomicUsize, Ordering};

use crate::features::Features;
use crate::owned;
use crate::regions::Regions;

/// The regions of counters the compiler handed over: one byte for each edge.
pub(crate) static COUNTERS: Regions = Regions::new();

/// The regions of the PC table the compiler handed over: two words for each counter.
pub(crate) static PCS: Regions = Regions::new();

/// A word's bytes, read or written at once.
const WORD: usize = size_of::<usize>();

/// Addresses below this are in the first page, which no code is ever loaded into.
const FIRST_PAGE: usize = 4096;

/// How many counters the binary has: one for each edge of its instrumented code, 0 when it was
/// built without sanitizer coverage, which is the sign to run rounds instead of searching.
pub fn counters() -> usize {
    COUNTERS.iter().map(|(_, len)| len).sum()
}

/// The branches loaded, the denominator of the branches a search has reached: the counters, less
/// the PC table's entries the linker dropped, whose code isn't in the binary and whose counters
/// no input can reach, and less those of proptastic's own code (decision 165): its generic engine
/// and std's code compiled for its types, which the crate under test holds but the person can't
/// act on.
///
/// They include std's code inlined into the workspace's crates for their own types: its generic
/// and inline functions are compiled into the crates that call them, so they're instrumented with
/// them, and the denominator is larger than the workspace's own code alone. Where the binary's
/// symbols can't be read ([`attributable`](crate::attributable)), proptastic's own count too.
pub fn loaded() -> usize {
    loaded_of(owned::owned(), &pc_table(), counters())
}

/// The branches loaded of `counters` with the PC table `pcs`: those `owned` says count, else the
/// counters less the entries the linker dropped.
fn loaded_of(owned: Option<&[bool]>, pcs: &[Pc], counters: usize) -> usize {
    match owned {
        Some(owned) => owned.iter().filter(|counts| **counts).count(),
        None => {
            let dropped = pcs.iter().filter(|pc| pc.dropped()).count();
            counters.saturating_sub(dropped)
        }
    }
}

/// The branches `features` has reached that count, the numerator over [`loaded`]: every edge
/// reached, less those of proptastic's own code, where the binary's symbols can be read.
pub fn edges(features: &Features) -> usize {
    edges_of(owned::owned(), features)
}

/// The edges `features` has reached that `owned` says count; every one without it.
fn edges_of(owned: Option<&[bool]>, features: &Features) -> usize {
    match owned {
        Some(owned) => features
            .reached()
            .filter(|&probe| owned.get(probe).copied().unwrap_or(true))
            .count(),
        None => features.edges(),
    }
}

/// Every counter's count since the last [`reset`], the regions one after another: entry `i` is
/// probe `i`'s, valid for this build. A count wraps at 256.
pub fn snapshot() -> Vec<u8> {
    let mut counts = Vec::with_capacity(counters());
    snapshot_into(&mut counts);
    counts
}

/// [`snapshot`] into `counts`, emptied first, so a search reading after each input reuses one
/// buffer.
pub fn snapshot_into(counts: &mut Vec<u8>) {
    counts.clear();
    for region in regions() {
        counts.extend(
            region
                .head
                .iter()
                .map(|count| count.load(Ordering::Relaxed)),
        );
        for word in region.words {
            counts.extend_from_slice(&word.load(Ordering::Relaxed).to_ne_bytes());
        }
        counts.extend(
            region
                .tail
                .iter()
                .map(|count| count.load(Ordering::Relaxed)),
        );
    }
}

/// Sets to 0 the counts, a [`snapshot`]'s, of the branches that don't guide a search: those of
/// proptastic's own code (decision 165), and of core's checks of an address. Both can branch on
/// where the process's memory falls, as std's slice iterators compare a pointer with the end of
/// their slice for proptastic's types, and a debug build checks two ranges don't overlap: guided
/// by them, the same seed would search another way for a path or a setting of another length.
pub fn leave_out_unguiding(counts: &mut [u8]) {
    leave_out(owned::guides(), counts);
}

/// Sets to 0 the counts `guides` says don't guide a search; none where it can't say.
fn leave_out(guides: Option<&[bool]>, counts: &mut [u8]) {
    let Some(guides) = guides else {
        return;
    };
    for (count, guides_here) in counts.iter_mut().zip(guides) {
        if !guides_here {
            *count = 0;
        }
    }
}

/// The probes reached since the last [`reset`]: the indexes of the counters that aren't 0.
pub fn reached() -> Vec<usize> {
    snapshot()
        .iter()
        .enumerate()
        .filter(|(_, count)| **count != 0)
        .map(|(index, _)| index)
        .collect()
}

/// Sets every counter to 0, before an input runs.
pub fn reset() {
    for region in regions() {
        region
            .head
            .iter()
            .for_each(|count| count.store(0, Ordering::Relaxed));
        region
            .words
            .iter()
            .for_each(|word| word.store(0, Ordering::Relaxed));
        region
            .tail
            .iter()
            .for_each(|count| count.store(0, Ordering::Relaxed));
    }
}

/// How many times the compiler handed a region of counters over, the same one again included:
/// once on Linux and Windows, once for each codegen unit on macOS.
pub fn init_calls() -> usize {
    COUNTERS.calls()
}

/// One entry of the PC table: the address of the block a counter counts, and whether that block
/// is a function's entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pc {
    /// The address of the block the counter counts.
    pub address: usize,
    /// Whether the block is a function's entry.
    pub function_entry: bool,
}

impl Pc {
    /// Whether the linker dropped this entry's block, as unused or merged into another: its
    /// address points at nothing, and its counter can never be reached.
    pub fn dropped(&self) -> bool {
        self.address < FIRST_PAGE
    }
}

/// The PC table, the regions one after another. Entry `i` describes counter `i` on Linux and
/// macOS; on Windows link.exe pads between a section's parts, so the table can run a few entries
/// short of the counters and the two needn't line up.
pub fn pc_table() -> Vec<Pc> {
    PCS.iter()
        .flat_map(|(start, len)| pcs(start, len))
        .map(|pair| Pc {
            address: pair[0],
            function_entry: pair[1] & 1 == 1,
        })
        .collect()
}

/// One region of the PC table, as pairs of words: the address, then the flags.
#[expect(
    unsafe_code,
    reason = "the PC table's bounds come from the compiler, as raw addresses"
)]
fn pcs(start: usize, len: usize) -> std::slice::ChunksExact<'static, usize> {
    // SAFETY: `start` and `len` came from `__sanitizer_cov_pcs_init`, whose arguments bound the
    // PC table, `len` pairs of pointer-sized words in a section the compiler emitted, aligned
    // and kept for the program's life, and never written.
    let words: &'static [usize] =
        unsafe { std::slice::from_raw_parts(start as *const usize, len * 2) };
    words.chunks_exact(2)
}

/// One region of counters, split where it can be read a word at a time: the bytes before the
/// first aligned word, the words, and the bytes after them.
struct Region {
    head: &'static [AtomicU8],
    words: &'static [AtomicUsize],
    tail: &'static [AtomicU8],
}

/// Each region of counters, split.
fn regions() -> impl Iterator<Item = Region> {
    COUNTERS.iter().map(|(start, len)| region(start, len))
}

/// The lengths of a region's head, words and tail, for `len` bytes from `start`.
fn split(start: usize, len: usize) -> (usize, usize, usize) {
    let head = (start.wrapping_neg() % WORD).min(len);
    let words = (len - head) / WORD;
    (head, words, len - head - words * WORD)
}

#[expect(
    unsafe_code,
    reason = "the counters' bounds come from the compiler, as raw addresses"
)]
fn region(start: usize, len: usize) -> Region {
    let (head, words, tail) = split(start, len);
    let words_start = start + head;
    let tail_start = words_start + words * WORD;
    // SAFETY: `start` and `len` came from `__sanitizer_cov_8bit_counters_init`, whose arguments
    // bound the counters, `len` bytes in a section the compiler emitted and the program keeps for
    // its life. `AtomicU8` has `u8`'s layout, and `AtomicUsize` `usize`'s, valid for any bytes;
    // `split` puts the words at an address aligned to one and the three parts end to end inside
    // the bounds, so no byte is read as two types. The instrumented code's own adds are plain,
    // as in every sanitizer-coverage runtime: a count raced is a count off by one.
    unsafe {
        Region {
            head: std::slice::from_raw_parts(start as *const AtomicU8, head),
            words: std::slice::from_raw_parts(words_start as *const AtomicUsize, words),
            tail: std::slice::from_raw_parts(tail_start as *const AtomicU8, tail),
        }
    }
}

#[cfg(test)]
mod tests;
