//! Wide indices as their 64-bit limbs, the most significant first: how [`Source::wider`] draws a
//! number of any width at random by the law a single choice follows (decision 87).
//!
//! [`Source::wider`]: super::Source::wider

use super::{SplitMix64, leaning};

/// `number`'s limbs, the most significant first: one for a number that fits 64 bits, else two.
pub(crate) fn limbs_of(number: u128) -> Vec<u64> {
    if number >> 64 == 0 {
        vec![number as u64]
    } else {
        vec![(number >> 64) as u64, number as u64]
    }
}

/// `number` written in `count` limbs, one or two, the most significant first.
pub(crate) fn limbs_as(number: u128, count: usize) -> Vec<u64> {
    let both = [(number >> 64) as u64, number as u64];
    both[2 - count..].to_vec()
}

/// The limbs `next` gives up to `bound`, each asked for one up to its own bound: `bound`'s limb
/// there while every one before it is `bound`'s, else any.
pub(crate) fn replayed(bound: &[u64], mut next: impl FnMut(u64) -> u64) -> Vec<u64> {
    let mut on_bound = true;
    let limb = |&most: &u64| {
        let limb = next(if on_bound { most } else { u64::MAX });
        on_bound &= limb == most;
        limb
    };
    bound.iter().map(limb).collect()
}

/// How often a whole number is one of its widths at random, besides its near end (decision 149).
const WIDTH: f64 = 1.0 / 16.0;

/// A wide index at random, as many limbs as `bound`: `near` with chance `p`, and one of `widths`
/// one time in 16 besides; else `bound` one time in 16, or uniform up to 3, 255 or `bound`, each a
/// third of the rest, as a single choice leans. One draw decides between `near`, a width and the
/// rest, so the near end keeps its share and a range with no widths draws as it always did.
pub(crate) fn at_random(
    random: &mut SplitMix64,
    bound: &[u64],
    (near, p): (Option<&[u64]>, f64),
    widths: &[Vec<u64>],
) -> Vec<u64> {
    if near.is_some() || !widths.is_empty() {
        let unit = random.unit();
        if let Some(near) = near.filter(|_| unit < p) {
            return near.to_vec();
        }
        let past_near = if near.is_some() { unit - p } else { unit };
        if !widths.is_empty() && past_near < WIDTH {
            return widths[random.up_to(widths.len() as u64 - 1) as usize].clone();
        }
    }
    let bucket = random.next() % 16;
    if bucket == 0 {
        return bound.to_vec();
    }
    let most = match bucket % 3 {
        0 => small(3, bound),
        1 => small(255, bound),
        _ => bound.to_vec(),
    };
    up_to(random, &most)
}

/// An index of one choice at random, by the law [`at_random`] draws a wide one by, from the same
/// draws: so a number draws the same however its index is kept. `widths` is asked for only where
/// the draw turns on them.
pub(crate) fn one_at_random<W: Iterator<Item = u128>>(
    random: &mut SplitMix64,
    bound: u64,
    (near, p): (Option<u64>, f64),
    widths: impl Fn() -> W,
) -> u64 {
    if near.is_some() || widths().next().is_some() {
        let unit = random.unit();
        if let Some(near) = near.filter(|_| unit < p) {
            return near;
        }
        let past_near = if near.is_some() { unit - p } else { unit };
        if past_near < WIDTH {
            let widths: Vec<u128> = widths().collect();
            if !widths.is_empty() {
                return widths[random.up_to(widths.len() as u64 - 1) as usize] as u64;
            }
        }
    }
    leaning(random, bound)
}

/// `number`, a small one, in as many limbs as `bound`, or `bound` where it's less.
fn small(number: u64, bound: &[u64]) -> Vec<u64> {
    let mut limbs = vec![0; bound.len()];
    if let Some(last) = limbs.last_mut() {
        *last = number;
    }
    limbs.min(bound.to_vec())
}

/// Uniform in `0..=bound`, as many limbs as `bound`. Below the first limb that isn't 0 the rest
/// are drawn: one alone as a single choice is, several as fresh 64-bit values, the first cut to
/// its limb's width, redrawn while they're past `bound`.
fn up_to(random: &mut SplitMix64, bound: &[u64]) -> Vec<u64> {
    let zeros = bound
        .iter()
        .position(|&limb| limb != 0)
        .unwrap_or(bound.len() - 1);
    let (lead, rest) = bound.split_at(zeros);
    let drawn = if let [only] = rest {
        vec![random.up_to(*only)]
    } else {
        let mask = u64::MAX >> rest[0].leading_zeros();
        loop {
            let mut bits: Vec<u64> = rest.iter().map(|_| random.next()).collect();
            bits[0] &= mask;
            if bits.as_slice() <= rest {
                break bits;
            }
        }
    };
    lead.iter().copied().chain(drawn).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_s_limbs_are_one_or_two_the_most_significant_first() {
        assert_eq!(limbs_of(0), [0]);
        assert_eq!(limbs_of(u128::from(u64::MAX)), [u64::MAX]);
        assert_eq!(limbs_of(1 << 64), [1, 0]);
        assert_eq!(limbs_as(5, 2), [0, 5]);
        assert_eq!(limbs_as(5, 1), [5]);
        assert_eq!(limbs_as((7 << 64) + 5, 2), [7, 5]);
    }

    #[test]
    fn a_small_bound_is_the_bound_where_it_s_less() {
        assert_eq!(small(255, &[0, 9]), [0, 9]);
        assert_eq!(small(255, &[1, 0]), [0, 255]);
        assert_eq!(small(3, &[3]), [3]);
    }

    #[test]
    fn uniform_draws_stay_in_the_bound_and_reach_it() {
        let mut random = SplitMix64(7);
        for bound in [
            vec![0, 0, 2],
            vec![0, 1, u64::MAX],
            vec![1, 0, 0],
            vec![3, u64::MAX],
        ] {
            // The leading limb that isn't 0 reaches its bound's, but for 1 alone above zeros.
            let lead = bound.iter().position(|&limb| limb != 0).unwrap();
            let mut reached = false;
            for _ in 0..2000 {
                let drawn = up_to(&mut random, &bound);
                assert_eq!(drawn.len(), bound.len());
                assert!(drawn <= bound, "{drawn:?} past {bound:?}");
                assert_eq!(drawn[..lead], bound[..lead]);
                reached |= drawn[lead] == bound[lead];
            }
            assert_eq!(reached, bound != [1, 0, 0], "{bound:?}");
        }
    }

    /// A number of one choice draws what the wide law would, near end, widths and all, and leaves
    /// the random stream where it would.
    #[test]
    fn one_choice_draws_as_one_limb_does() {
        let listed: [&[u128]; 2] = [&[], &[127, 255, 200]];
        for (bound, near, widths) in [2, 300, u64::MAX]
            .into_iter()
            .flat_map(|bound| {
                let nears = [None, Some(1)];
                nears.map(|near| listed.map(|widths| (bound, near, widths)))
            })
            .flatten()
        {
            let (mut one, mut wide) = (SplitMix64(5), SplitMix64(5));
            let limbs: Vec<Vec<u64>> = widths.iter().map(|&width| vec![width as u64]).collect();
            let near_limbs = near.map(|near| vec![near]);
            for _ in 0..500 {
                let near = (near, 1.0 / 16.0);
                let drawn = one_at_random(&mut one, bound, near, || widths.iter().copied());
                let near = (near_limbs.as_deref(), 1.0 / 16.0);
                assert_eq!(
                    [drawn].as_slice(),
                    at_random(&mut wide, &[bound], near, &limbs)
                );
            }
            assert_eq!(one.0, wide.0);
        }
    }

    #[test]
    fn a_wide_draw_leans_to_small_indices_and_the_bound() {
        let bound = [1_u64 << 40, 0, 0];
        let mut random = SplitMix64(3);
        let draws: Vec<Vec<u64>> = (0..3200)
            .map(|_| at_random(&mut random, &bound, (Some(&[0, 0, 9]), 1.0 / 16.0), &[]))
            .collect();
        let count = |wanted: &dyn Fn(&Vec<u64>) -> bool| draws.iter().filter(|d| wanted(d)).count();
        // The near end and the bound each about one try in 16; up to 3 or 255 each about 30%.
        assert!((120..300).contains(&count(&|d| d == &[0, 0, 9])));
        assert!((120..300).contains(&count(&|d| d == &bound)));
        assert!((700..1300).contains(&count(&|d| d[..2] == [0, 0] && d[2] <= 3)));
        assert!((1600..2400).contains(&count(&|d| d[..2] == [0, 0] && d[2] <= 255)));
    }
}
