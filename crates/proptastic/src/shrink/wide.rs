//! Lowering a wide value as one number: a run of full 64-bit choices, the most significant first,
//! where lowering one choice alone can't borrow from the one before, so `[1, 0]` reaches `[0, 2]`.

use super::{STEPS, Shrinker, Test};

/// A number written as 64-bit limbs, the most significant first; a run's limbs are all one length,
/// so comparing two compares the numbers.
type Limbs = Vec<u64>;

impl<T: Test> Shrinker<'_, T> {
    /// Each run of two or more full 64-bit choices lowered as one number: by halving, then by
    /// stepping down a few.
    pub(super) async fn lower_wide_each(&mut self) -> bool {
        let mut progress = false;
        let mut at = 0;
        while at + 1 < self.len() && !self.spent() {
            if self.bound(at) == u64::MAX && self.bound(at + 1) == u64::MAX {
                progress |= self.lower_wide(at, self.full_from(at)).await;
            }
            at += 1;
        }
        progress
    }

    /// How many full 64-bit choices there are in a row from `at`.
    fn full_from(&self, at: usize) -> usize {
        (at..self.len())
            .take_while(|&place| self.bound(place) == u64::MAX)
            .count()
    }

    /// The `count` choices from `at` lowered as one number: to 0, else by binary search, then by
    /// stepping down a few at a time from the least failing value it found.
    async fn lower_wide(&mut self, at: usize, count: usize) -> bool {
        let value: Limbs = self.current.choices[at..at + count]
            .iter()
            .map(|choice| choice.value)
            .collect();
        let zero = vec![0; count];
        if value == zero || self.try_wide(at, &zero).await {
            return value != zero;
        }
        let (mut low, mut high) = (zero, value.clone());
        while more_than_one_apart(&low, &high) && !self.spent() {
            let mid = midpoint(&low, &high);
            if self.try_wide(at, &mid).await {
                high = mid;
            } else {
                low = mid;
            }
        }
        let mut step = 1;
        while step <= STEPS && !self.spent() {
            match less(&high, step) {
                Some(lower) if self.try_wide(at, &lower).await => {
                    high = lower;
                    step = 1;
                }
                _ => step += 1,
            }
        }
        high < value
    }

    /// The best with the choices from `at` written as `limbs`, if they're all still in it.
    async fn try_wide(&mut self, at: usize, limbs: &[u64]) -> bool {
        let values: Vec<(usize, u64)> = limbs
            .iter()
            .enumerate()
            .map(|(place, &limb)| (at + place, limb))
            .collect();
        self.try_values(&values).await
    }
}

/// Whether `high` is more than one above `low`.
fn more_than_one_apart(low: &[u64], high: &[u64]) -> bool {
    less(high, 1).is_some_and(|below| below.as_slice() > low)
}

/// Halfway from `low` to `high`, rounded down.
fn midpoint(low: &[u64], high: &[u64]) -> Limbs {
    let mut sum = vec![0; low.len()];
    let mut carry = false;
    for place in (0..low.len()).rev() {
        let (partial, first) = low[place].overflowing_add(high[place]);
        let (total, second) = partial.overflowing_add(u64::from(carry));
        sum[place] = total;
        carry = first || second;
    }
    let mut half = vec![0; low.len()];
    let mut above = u64::from(carry);
    for (place, limb) in sum.into_iter().enumerate() {
        half[place] = (above << 63) | (limb >> 1);
        above = limb & 1;
    }
    half
}

/// `number` less `small`, if that isn't below 0.
fn less(number: &[u64], small: u64) -> Option<Limbs> {
    let mut out = number.to_vec();
    let mut borrow = small;
    for limb in out.iter_mut().rev() {
        let (difference, under) = limb.overflowing_sub(borrow);
        *limb = difference;
        borrow = u64::from(under);
    }
    (borrow == 0).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limbs_halve_and_step_as_numbers_do() {
        assert_eq!(midpoint(&[0, 0], &[1, 0]), [0, 1 << 63]);
        assert_eq!(midpoint(&[0, 3], &[0, 8]), [0, 5]);
        assert_eq!(
            midpoint(&[u64::MAX, u64::MAX], &[u64::MAX, u64::MAX]),
            [u64::MAX, u64::MAX]
        );
        assert_eq!(midpoint(&[1, 1], &[0, u64::MAX]), [1, 0]);
        assert_eq!(less(&[1, 0], 1), Some(vec![0, u64::MAX]));
        assert_eq!(less(&[0, 7], 8), None);
        assert_eq!(less(&[2, 7], 7), Some(vec![2, 0]));
        assert!(more_than_one_apart(&[0, 0], &[0, 2]));
        assert!(!more_than_one_apart(&[0, 1], &[0, 2]));
        assert!(!more_than_one_apart(&[0, 0], &[0, 0]));
        assert!(more_than_one_apart(&[0, u64::MAX], &[1, 1]));
    }
}
