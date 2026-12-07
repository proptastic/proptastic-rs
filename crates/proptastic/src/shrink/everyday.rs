//! Everyday characters: each character past printable ASCII swapped for as many `a`s as it has
//! bytes, so a failure that turns on a string's length in bytes ends in everyday characters,
//! `"aaaaaa"` for `len() > 5`, though a character of four bytes reaches it in fewer (decision 43,
//! E17). Java swaps one for two, as its strings count a character past the Basic Multilingual
//! Plane as two; Rust's `len()` counts UTF-8's bytes, up to four.

use proptastic_files::choices::Choice;

use super::{Shrinker, Test};
use crate::domains::{CHARACTER_BOUND, char_at};
use crate::typed::is_unusual;

impl<T: Test> Shrinker<'_, T> {
    /// Swaps each character past printable ASCII for as many `a`s as it has bytes: each `a` after
    /// the first a string's flag and character, or, where a string's least length draws no flag,
    /// a character alone.
    pub(super) async fn everyday_each(&mut self) -> bool {
        let mut progress = false;
        let mut at = 0;
        while at < self.len() && !self.spent() {
            let choice = self.current.choices[at];
            if is_unusual(&choice) {
                let more = char_at(choice.value).len_utf8() - 1;
                let flagged = [(1, 1), (0, CHARACTER_BOUND)].repeat(more);
                let unflagged = [(0, CHARACTER_BOUND)].repeat(more);
                progress |= self.try_inserting(at, &flagged).await
                    || self.try_inserting(at, &unflagged).await;
            }
            at += 1;
        }
        progress
    }

    /// The best with the choice at `at` made an `a`, and `choices`, each a value and its bound,
    /// after it.
    async fn try_inserting(&mut self, at: usize, choices: &[(u64, u64)]) -> bool {
        let mut candidate = self.current.choices.clone();
        candidate[at].value = 0;
        let inserted = choices
            .iter()
            .map(|&(value, bound)| Choice { value, bound });
        candidate.splice(at + 1..at + 1, inserted);
        self.try_it(candidate).await
    }
}
