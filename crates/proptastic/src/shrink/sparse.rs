//! Lowering a choice where only a few values below it fail: a binary search finds a choice's least
//! failing value only where every value above it fails too, and halving or stepping down can't
//! cross a gap of passing values. A year failing every 400th stops at 2800, and a date failing on
//! the month ends `+ 1.month()` clamps at a 31 May.

use super::{Shrinker, Test};

/// What a choice is divided by, the lowest result first: 2800 by 7 is 400. Not by 2, which halving
/// tries already.
const DIVISORS: [u64; 6] = [8, 7, 6, 5, 4, 3];

/// The values from 1 up that each choice is tried at, below this one.
const SCANNED_BELOW: u64 = 64;

impl<T: Test> Shrinker<'_, T> {
    /// Tries each choice divided by 8, then 7, down to 3, the lowest first, and keeps the first
    /// that fails: a multiple of a sparse failure's step shrinks to a smaller multiple.
    pub(super) async fn divide_each(&mut self) -> bool {
        let mut progress = false;
        let mut at = 0;
        while at < self.len() && !self.spent() {
            progress |= self.divided(at).await;
            at += 1;
        }
        progress
    }

    /// Whether the choice at `at` fails divided by one of 8 down to 3.
    async fn divided(&mut self, at: usize) -> bool {
        let value = self.value(at);
        for divisor in DIVISORS {
            let lower = value / divisor;
            if !self.spent() && lower > 0 && self.try_at(at, lower).await {
                return true;
            }
        }
        false
    }

    /// Tries each choice at 1, then 2, up to 63 or the value below its own, and keeps the first
    /// that fails: the least failing value among the lowest, wherever between them it is.
    pub(super) async fn scan_each_up(&mut self) -> bool {
        let mut progress = false;
        let mut at = 0;
        while at < self.len() && !self.spent() {
            progress |= self.scanned(at).await;
            at += 1;
        }
        progress
    }

    /// Whether the choice at `at` fails at a value from 1 up to 63, below its own.
    async fn scanned(&mut self, at: usize) -> bool {
        let value = self.value(at);
        for lower in 1..value.min(SCANNED_BELOW) {
            if !self.spent() && self.try_at(at, lower).await {
                return true;
            }
        }
        false
    }
}
