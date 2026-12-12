//! Filling: what's left of a sum moved into the last item it fits.

use super::{Shrinker, Test};

impl<T: Test> Shrinker<'_, T> {
    /// Moves as much of each choice as fits into the next of its bound, the last two first: items
    /// that must reach 1,500 shrink to 500 and 1,000 rather than 700 and 800, as lowering either
    /// alone drops the sum below. Each is one run a round.
    pub(super) async fn fill_later(&mut self) -> bool {
        let mut progress = false;
        for from in (0..self.len()).rev() {
            progress |= self.fill_next(from).await;
        }
        progress
    }

    /// As much of the choice at `from` as fits moved into the next of its bound.
    async fn fill_next(&mut self, from: usize) -> bool {
        let Some(to) = self.next_of_its_bound(from) else {
            return false;
        };
        let room = self.bound(to) - self.value(to);
        let moved = self.value(from).min(room);
        let filled = [
            (from, self.value(from) - moved),
            (to, self.value(to) + moved),
        ];
        moved > 0 && self.try_values(&filled).await
    }

    /// The next choice of the bound the one at `at` has, a number's and not a flag's; none past the
    /// end of a best that grew shorter. Java's sums are signed, so no choice of a bound past the
    /// largest signed one is filled.
    fn next_of_its_bound(&self, at: usize) -> Option<usize> {
        let bound = self.current.choices.get(at)?.bound;
        let filled = (2..=i64::MAX as u64).contains(&bound);
        let next = (at + 1..self.len()).find(|&next| self.bound(next) == bound);
        next.filter(|_| filled)
    }
}
