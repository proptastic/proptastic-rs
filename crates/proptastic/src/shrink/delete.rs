//! Deleting and zeroing: runs of choices, then draws' spans too long to go as a run.

use super::{LONGEST, Shrinker, Test, without};

impl<T: Test> Shrinker<'_, T> {
    /// Deletes each run of choices, of each length from the longest to 1.
    pub(super) async fn delete_spans(&mut self) -> bool {
        let mut progress = false;
        for count in (1..=LONGEST).rev() {
            progress |= self.delete_runs(count).await;
        }
        progress
    }

    /// Deletes each run of `count` choices, trying the same place again after one goes.
    async fn delete_runs(&mut self, count: usize) -> bool {
        let mut progress = false;
        let mut at = 0;
        while at + count <= self.len() && !self.spent() {
            if self.try_it(without(&self.current.choices, at, count)).await {
                progress = true;
            } else {
                at += 1;
            }
        }
        progress
    }

    /// Deletes each draw's span longer than the longest run, outermost first: a record of more
    /// than 8 choices goes in one deletion.
    pub(super) async fn delete_long_spans(&mut self) -> bool {
        let mut progress = false;
        let mut span = 0;
        while span < self.current.spans.len() && !self.spent() {
            let spans = &self.current.spans;
            let (from, length) = (spans.from(span), spans.length(span));
            if length > LONGEST
                && from + length <= self.len()
                && self
                    .try_it(without(&self.current.choices, from, length))
                    .await
            {
                // The spans are the candidate's now: the one at this place is the next to try.
                progress = true;
            } else {
                span += 1;
            }
        }
        progress
    }

    /// Sets each run of choices to 0, of each length from the longest to 1, where any isn't.
    pub(super) async fn zero_spans(&mut self) -> bool {
        let mut progress = false;
        for count in (1..=LONGEST).rev() {
            let mut at = 0;
            while at + count <= self.len() && !self.spent() {
                progress |= self.try_zero(at, at + count).await;
                at += 1;
            }
        }
        progress
    }

    /// Sets each draw's span longer than the longest run to 0, outermost first: a value of more
    /// than 8 choices made its simplest at once.
    pub(super) async fn zero_long_spans(&mut self) -> bool {
        let mut progress = false;
        let mut span = 0;
        while span < self.current.spans.len() && !self.spent() {
            let spans = &self.current.spans;
            let from = spans.from(span);
            let to = spans.to(span).min(self.len());
            if to.saturating_sub(from) > LONGEST {
                progress |= self.try_zero(from, to).await;
            }
            span += 1;
        }
        progress
    }

    /// The best with the choices from `from` up to `to` set to 0, unless they all are.
    async fn try_zero(&mut self, from: usize, to: usize) -> bool {
        let choices = &self.current.choices[from..to];
        if choices.iter().all(|choice| choice.value == 0) {
            return false;
        }
        let mut candidate = self.current.choices.clone();
        for choice in &mut candidate[from..to] {
            choice.value = 0;
        }
        self.try_it(candidate).await
    }
}
