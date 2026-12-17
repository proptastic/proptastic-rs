//! Lowering choices: each alone, two equal ones together, and two nearby ones swapped.

use super::{STEPS, Shrinker, Test};

/// How far apart two choices may be for [`Shrinker::swap_closer`] to swap them.
const NEARBY: usize = 8;

impl<T: Test> Shrinker<'_, T> {
    /// Lowers each choice: to 0, else to the least failing value a binary search finds, then by
    /// halving it again while that still fails.
    pub(super) async fn lower_each(&mut self) -> bool {
        let mut progress = false;
        let mut at = 0;
        while at < self.len() && !self.spent() {
            let value = self.value(at);
            if value == 0 || self.try_at(at, 0).await {
                progress |= value != 0;
            } else {
                // 0 passes and the value fails: the least failing value is between them.
                let lowered = async |shrinker: &mut Self, mid| shrinker.try_at(at, mid).await;
                progress |= self.halve(value, lowered).await;
                progress |= self.shift_down(at).await;
            }
            at += 1;
        }
        progress
    }

    /// Between 0, which passes, and `value`, which fails: halves the gap until it finds the least
    /// value `fails` says still fails, each one it tries counted as a run.
    async fn halve(
        &mut self,
        value: u64,
        mut fails: impl AsyncFnMut(&mut Self, u64) -> bool,
    ) -> bool {
        let mut progress = false;
        let (mut low, mut high) = (0, value);
        while high - low > 1 && !self.spent() {
            let mid = low + (high - low) / 2;
            if fails(self, mid).await {
                high = mid;
                progress = true;
            } else {
                low = mid;
            }
        }
        progress
    }

    /// Halves the choice at `at` again and again, keeping each half that still fails: where a
    /// failure comes and goes between 0 and the choice, a binary search stops at the first pass
    /// in its path, and a value a power of two below can fail again.
    async fn shift_down(&mut self, at: usize) -> bool {
        let mut progress = false;
        while at < self.len() && !self.spent() {
            let value = self.value(at);
            if !self.lowered_by_halves(at, value).await {
                break;
            }
            progress = true;
            self.halve_at(at).await;
        }
        progress
    }

    /// Whether the choice at `at`, `value`, still fails halved, or halved again, before it's 0.
    async fn lowered_by_halves(&mut self, at: usize, value: u64) -> bool {
        let halves = (1..64)
            .map(|bits| value >> bits)
            .take_while(|&lower| lower != 0);
        for lower in halves {
            if !self.spent() && self.try_at(at, lower).await {
                return true;
            }
        }
        false
    }

    /// Halves the choice at `at` toward 0, if it's still there.
    async fn halve_at(&mut self, at: usize) {
        if at < self.len() {
            let lowered = async |shrinker: &mut Self, mid| shrinker.try_at(at, mid).await;
            self.halve(self.value(at), lowered).await;
        }
    }

    /// Spike: each choice divided by `most` down to 3, the smallest first.
    pub(super) async fn divide_each(&mut self, most: u64) -> bool {
        let mut progress = false;
        let mut at = 0;
        while at < self.len() && !self.spent() {
            let value = self.value(at);
            let mut by = most;
            while by >= 3 && !self.spent() {
                let lower = value / by;
                if lower > 0 && self.try_at(at, lower).await {
                    progress = true;
                    break;
                }
                by -= 1;
            }
            at += 1;
        }
        progress
    }

    /// Spike: each choice's values from 1 up, below `most`, the first that fails kept.
    pub(super) async fn scan_each_up(&mut self, most: u64) -> bool {
        let mut progress = false;
        let mut at = 0;
        while at < self.len() && !self.spent() {
            let value = self.value(at);
            let mut lower = 1;
            while lower < value.min(most) && !self.spent() {
                if self.try_at(at, lower).await {
                    progress = true;
                    break;
                }
                lower += 1;
            }
            at += 1;
        }
        progress
    }

    /// Steps each choice down a few at a time.
    pub(super) async fn step_each_down(&mut self) -> bool {
        let mut progress = false;
        let mut at = 0;
        while at < self.len() && !self.spent() {
            progress |= self.step_down(at).await;
            at += 1;
        }
        progress
    }

    /// Tries the few values just below the choice at `at`, then halves again from one that fails.
    /// A binary search reads a value its draw rejected, a filter's or an assumption's, as a pass,
    /// so under `filter(|n| n % 2 == 0)` it stops at 150 when 102 fails too: the rejected
    /// neighbours hide the failing ones from it.
    async fn step_down(&mut self, at: usize) -> bool {
        let mut progress = false;
        while at < self.len() && !self.spent() {
            let value = self.value(at);
            if !self.lowered_by_steps(at, value).await {
                break;
            }
            progress = true;
            self.halve_at(at).await;
        }
        progress
    }

    /// Whether the choice at `at`, `value`, still fails a step or a few below.
    async fn lowered_by_steps(&mut self, at: usize, value: u64) -> bool {
        for step in 1..=STEPS.min(value) {
            if !self.spent() && self.try_at(at, value - step).await {
                return true;
            }
        }
        false
    }

    /// Lowers two equal choices of one bound at once: alone, either change can make `[x, x]` pass.
    pub(super) async fn lower_together(&mut self) -> bool {
        let mut progress = false;
        let mut first = 0;
        while first < self.len() && !self.spent() {
            let mut second = first + 1;
            while second < self.len() && !self.spent() {
                progress |= self.lower_pair(first, second).await;
                second += 1;
            }
            first += 1;
        }
        progress
    }

    /// The choices at `first` and `second`, if they're equal, above 0 and of one bound, lowered
    /// together: to 0, else by binary search.
    async fn lower_pair(&mut self, first: usize, second: usize) -> bool {
        let value = self.value(first);
        if value == 0 || self.value(second) != value || self.bound(second) != self.bound(first) {
            return false;
        }
        let pair = async |shrinker: &mut Self, value| {
            shrinker
                .try_values(&[(first, value), (second, value)])
                .await
        };
        pair(self, 0).await || self.halve(value, pair).await
    }

    /// Swaps each two choices of one bound up to 8 apart when the later is lower: no lowering of
    /// one choice takes `[1, 0]` to `[0, 1]`.
    pub(super) async fn swap_closer(&mut self) -> bool {
        let mut progress = false;
        let mut first = 0;
        while first < self.len() && !self.spent() {
            let mut second = first + 1;
            while second < self.len().min(first + NEARBY + 1) && !self.spent() {
                progress |= self.swap(first, second).await;
                second += 1;
            }
            first += 1;
        }
        progress
    }

    /// The choices at `first` and `second` swapped, if they're of one bound and the later is lower.
    async fn swap(&mut self, first: usize, second: usize) -> bool {
        let (low, high) = (self.value(second), self.value(first));
        self.bound(first) == self.bound(second)
            && high > low
            && self.try_values(&[(first, low), (second, high)]).await
    }
}
