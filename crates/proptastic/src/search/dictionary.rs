//! The values a search's inputs were compared with (decision 71): integers and `match` cases the
//! instrumented code compared, each counted across inputs, at most [`MOST`] of them. One input in
//! three a search makes takes one of the [`TOP`] most compared, as written or byte-swapped at the
//! comparison's width, as an optimised build compares a word it read big-endian with the constant
//! swapped (RS2). It goes into an integer's choice as the choice that draws it, else into a choice
//! whose bound holds it, or, negative at its width, in two's complement into a choice 8, 16, 32 or
//! 64 bits wide. Strings longer than a word aren't compared where the probes can see (R23).

use std::collections::{BTreeMap, BTreeSet};

use proptastic_probes::Compare;

use super::changes::below;
use super::input::Input;
use crate::domains::Whole;
use crate::splittable::Splittable;

/// The values kept at most; past it, the least compared go.
pub(crate) const MOST: usize = 4_096;

/// How many of the most compared values a change picks among.
pub(crate) const TOP: usize = 16;

/// The widths, in bits, a negative compared number goes into a choice at, in two's complement.
const WIDTHS: [u32; 4] = [8, 16, 32, 64];

/// A value the code compared: its bits, and the comparison's width in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Compared {
    pub bits: u64,
    pub width: u8,
}

impl Compared {
    /// The value with its bytes the other way round, at its width.
    pub(crate) fn swapped(self) -> Self {
        let unused = 64 - 8 * u32::from(self.width.clamp(1, 8));
        Self {
            bits: self.bits.swap_bytes() >> unused,
            ..self
        }
    }

    /// The value read signed at its width.
    fn signed(self) -> i64 {
        let unused = 64 - 8 * u32::from(self.width.clamp(1, 8));
        ((self.bits << unused) as i64) >> unused
    }
}

/// Each value compared, and in how many inputs.
#[derive(Debug, Default)]
pub(crate) struct Dictionary {
    counts: BTreeMap<Compared, u64>,
}

impl Dictionary {
    /// Counts what one input's comparisons kept, each value once: the constant a comparison with
    /// one was made with, else both sides. A constant the code compares with comes up input after
    /// input while the input's own side changes, so the most compared are worth most. A comparison
    /// of a value with itself is passed already, and has nothing to offer, as the Java edition's
    /// `Compares` keeps none: a debug build's overflow checks, and a length checked against the
    /// length it is, would otherwise come up every input and push the values a branch waits for
    /// out of the [`TOP`].
    pub(crate) fn add(&mut self, compares: &[Compare]) {
        let mut values = BTreeSet::new();
        let differing = |compare: &&Compare| compare.width > 0 && compare.left != compare.right;
        for compare in compares.iter().filter(differing) {
            let at = |bits| Compared {
                bits,
                width: compare.width,
            };
            values.insert(at(compare.left));
            if !compare.constant {
                values.insert(at(compare.right));
            }
        }
        for value in values {
            *self.counts.entry(value).or_default() += 1;
            if self.counts.len() > MOST {
                self.drop_least();
            }
        }
    }

    /// Drops the least compared value, the lowest of those compared as few times.
    fn drop_least(&mut self) {
        let least = self
            .counts
            .iter()
            .min_by_key(|(value, count)| (**count, **value))
            .map(|(value, _)| *value);
        if let Some(least) = least {
            self.counts.remove(&least);
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.counts.is_empty()
    }

    /// `from` with one of the most compared values put in, as written or byte-swapped, where it
    /// fits; as it was when none fits.
    pub(crate) fn put_into(&self, random: &mut Splittable, from: Input) -> Input {
        let top = self.top();
        if top.is_empty() {
            return from;
        }
        let mut value = top[below(random, top.len())];
        // A byte swapped is itself, so it's as likely either way.
        if random.below(2) == 0 {
            value = value.swapped();
        }
        let fits: Vec<(usize, u64)> = (0..from.len())
            .filter_map(|at| fitted(value, &from, at).map(|choice| (at, choice)))
            .collect();
        if fits.is_empty() {
            return from;
        }
        let (at, choice) = fits[below(random, fits.len())];
        from.with(at, choice)
    }

    /// The [`TOP`] most compared values, the most first, then the lowest.
    pub(crate) fn top(&self) -> Vec<Compared> {
        let mut ranked: Vec<(&Compared, &u64)> = self.counts.iter().collect();
        ranked.sort_by_key(|(value, count)| (std::cmp::Reverse(**count), **value));
        ranked
            .into_iter()
            .take(TOP)
            .map(|(value, _)| *value)
            .collect()
    }
}

/// `value` as the choice at `at` of `input`: the choice that draws it where an integer was drawn
/// there, else as [`raw`] has it.
pub(crate) fn fitted(value: Compared, input: &Input, at: usize) -> Option<u64> {
    match input.encoding(at) {
        Some(whole) => encoded(value, whole),
        None => raw(value, input.choice(at).bound),
    }
}

fn encoded(value: Compared, whole: &Whole) -> Option<u64> {
    whole.choice_of_compared(value.bits, value.width)
}

/// `value` as a choice of `bound`: as it is where the bound holds it, or, negative at its width, in
/// two's complement where the choice is 8, 16, 32 or 64 bits wide and holds it so: an `i32`
/// compared with -54, `0xFFFF_FFCA`, goes into a byte's choice as `0xCA`. None where it can't be,
/// and for a flag's choice.
pub(crate) fn raw(value: Compared, bound: u64) -> Option<u64> {
    if bound == 1 {
        return None;
    }
    if value.bits <= bound {
        return Some(value.bits);
    }
    let signed = value.signed();
    if !signed.is_negative() {
        return None;
    }
    WIDTHS
        .into_iter()
        .find(|&bits| u64::MAX >> (64 - bits) == bound && signed >= least(bits))
        .map(|_| signed as u64 & bound)
}

/// The least number `bits` hold in two's complement.
fn least(bits: u32) -> i64 {
    i64::MIN >> (64 - bits)
}

#[cfg(test)]
mod tests;
