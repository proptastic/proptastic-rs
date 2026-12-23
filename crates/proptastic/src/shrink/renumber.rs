//! Every number made its rank among those of its bound, all in one step (decision 203): numbers that
//! only have to stay in order, such as the keys of a tree, go down a notch at a time when each is
//! lowered alone, as the next one is in the way.

use proptastic_files::choices::Choice;

use super::{Shrinker, Test};

impl<T: Test> Shrinker<'_, T> {
    /// The odd and the even numbers ranked apart, which keeps each whole number's sign and their
    /// order, as choices step between the signs; else ranked together.
    pub(super) async fn renumber(&mut self) {
        for parities in [2, 1] {
            let ranked = ranked(&self.current.choices, parities);
            if ranked != self.current.choices && self.try_it(ranked).await {
                return;
            }
        }
    }
}

/// `choices` with each made its rank among those of its bound, and of its parity where there are
/// two: 0 stays 0, and a flag as it is.
fn ranked(choices: &[Choice], parities: u64) -> Vec<Choice> {
    let kind = |choice: &Choice| (choice.bound, choice.value % parities);
    let mut lowest: Vec<Choice> = choices.to_vec();
    // 0 is the lowest even number, whether or not it's there.
    lowest.extend(choices.iter().map(|choice| Choice {
        value: 0,
        ..*choice
    }));
    lowest.sort_unstable_by_key(|choice| (kind(choice), choice.value));
    lowest.dedup();
    let rank = |choice: &Choice| {
        let first = lowest.partition_point(|other| kind(other) < kind(choice));
        let below = lowest[first..]
            .partition_point(|other| kind(other) == kind(choice) && other.value < choice.value);
        below as u64 * parities + choice.value % parities
    };
    let each = choices.iter();
    each.map(|choice| Choice {
        value: rank(choice),
        ..*choice
    })
    .collect()
}

#[cfg(test)]
mod tests;
