//! Lowering a wide value as one number: a run of full 64-bit choices, the most significant first,
//! where lowering one choice alone can't borrow from the one before, so `[1, 0]` reaches `[0, 2]`.

use super::{STEPS, Shrinker, Test};

/// A number written as 64-bit limbs, the most significant first; a run's limbs are all one length,
/// so comparing two compares the numbers.
type Limbs = Vec<u64>;

impl<T: Test> Shrinker<'_, T> {
    /// Each run of two or more full 64-bit choices lowered as one number: by halving, then among
    /// the numbers of its parity, then by stepping down a few (decision 215).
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

    /// The `count` choices from `at` lowered as one number: to 0, else by halving, then among the
    /// numbers of its parity, then by stepping down a few, each step halved again.
    async fn lower_wide(&mut self, at: usize, count: usize) -> bool {
        let value: Limbs = self.current.choices[at..at + count]
            .iter()
            .map(|choice| choice.value)
            .collect();
        let zero = vec![0; count];
        if value == zero || self.try_wide(at, &zero).await {
            return value != zero;
        }
        let mut least = value.clone();
        let mut lower = Some(value.clone());
        while let Some(from) = lower {
            let halved = self.halve_wide(at, from, None).await;
            least = self.halve_alike(at, halved).await;
            lower = self.step_wide(at, &least).await;
        }
        least < value
    }

    /// The least number a binary search between 0 and `high` finds that fails, each tried as it is,
    /// or, given a `parity`, as twice it and that.
    async fn halve_wide(&mut self, at: usize, mut high: Limbs, parity: Option<u64>) -> Limbs {
        let mut low = vec![0; high.len()];
        while more_than_one_apart(&low, &high) && !self.spent() {
            let mid = midpoint(&low, &high);
            let tried = parity.map_or_else(|| mid.clone(), |odd| twice(&mid, odd));
            if self.try_wide(at, &tried).await {
                high = mid;
            } else {
                low = mid;
            }
        }
        high
    }

    /// [`Self::halve_wide`] among the odd numbers alone where `value` is odd, the even where it's
    /// even: a whole number's choices step between the signs, so half of a positive number's
    /// midpoints are negative ones, which pass, and the search goes up where it should go down.
    async fn halve_alike(&mut self, at: usize, value: Limbs) -> Limbs {
        let zero = vec![0; value.len()];
        let odd = value[value.len() - 1] & 1;
        let one = twice(&zero, 1);
        let mut half = midpoint(&zero, &value);
        if odd == 1 && value != one && self.try_wide(at, &one).await {
            // Nothing odd is below 1, so there's nothing left to halve.
            half = zero;
        }
        twice(&self.halve_wide(at, half, Some(odd)).await, odd)
    }

    /// The first number a step or a few below `value` that still fails, if one does.
    async fn step_wide(&mut self, at: usize, value: &[u64]) -> Option<Limbs> {
        for step in 1..=STEPS {
            let lower = less(value, step)?;
            if !self.spent() && self.try_wide(at, &lower).await {
                return Some(lower);
            }
        }
        None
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

/// Twice `number`, and `odd`, 0 or 1, more; `number` is below half of what its limbs hold.
fn twice(number: &[u64], odd: u64) -> Limbs {
    let mut out = number.to_vec();
    let mut carry = odd;
    for limb in out.iter_mut().rev() {
        let over = *limb >> 63;
        *limb = (*limb << 1) | carry;
        carry = over;
    }
    out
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
        assert_eq!(twice(&[0, 3], 0), [0, 6]);
        assert_eq!(twice(&[1, 1 << 63], 1), [3, 1]);
        assert_eq!(less(&[1, 0], 1), Some(vec![0, u64::MAX]));
        assert_eq!(less(&[0, 7], 8), None);
        assert_eq!(less(&[2, 7], 7), Some(vec![2, 0]));
        assert!(more_than_one_apart(&[0, 0], &[0, 2]));
        assert!(!more_than_one_apart(&[0, 1], &[0, 2]));
        assert!(!more_than_one_apart(&[0, 0], &[0, 0]));
        assert!(more_than_one_apart(&[0, u64::MAX], &[1, 1]));
    }
}
