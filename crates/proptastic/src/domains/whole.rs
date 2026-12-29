//! [`Whole`], whole numbers in a range from one index: 0, 1, -1, 2, -2…, so a smaller choice is a
//! simpler number.

use std::rc::Rc;

use crate::Source;

/// How often a range's near end is drawn at random: as often as any choice is its largest.
const NEAR_END: f64 = 1.0 / 16.0;

/// A signed type's 0, as its key: the top bit, so the least is key 0.
const SIGN: u128 = 1 << 127;

/// Whole numbers in `[min, max]` from one index, each number by its key, an unsigned image of it
/// that keeps its order: index 0 is the number nearest 0, then they go outwards, the positive one
/// before the negative, 0, 1, -1, 2, -2…, until the nearer end, then on to the farther. So lowering
/// the index simplifies the number, which is all shrinking needs (Java's `Whole`).
///
/// An index fits a 64-bit choice for a range of up to 2^64 numbers, and past it takes two: so
/// every integer type from `i8` to `u128` draws by the one law. At random both ends are drawn
/// often, where bugs live: the far end as every choice's largest is, and the near end as often.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Whole {
    origin: u128,
    near: u128,
    span: u128,
    upper: bool,
    /// Whether the keys are a signed type's, 0 keyed as the top bit, where an unsigned type's 0
    /// is key 0: how a number a comparison saw becomes a key (decision 71).
    signed: bool,
    /// The indices of the numbers [`without`](Self::without) left out, in order: a draw's index
    /// steps over each, so none is drawn and a shrink never lands on one (decision 92).
    skipped: Rc<[u128]>,
    /// Whether the random draw leans to the widths in range, as a whole-number domain's does
    /// (decision 149); a range that only counts, as a date's offset, doesn't.
    widths: bool,
}

/// The widths where narrowing, overflow and doubles break, in the contract's order: each signed
/// width's most and least and one past each, each unsigned width's most and one past it, and 2^53
/// and one either side, either way (decision 149).
pub(crate) const WIDTHS: [i128; 24] = [
    127,
    128,
    -128,
    -129,
    255,
    256,
    32_767,
    32_768,
    -32_768,
    -32_769,
    65_535,
    65_536,
    2_147_483_647,
    2_147_483_648,
    -2_147_483_648,
    -2_147_483_649,
    4_294_967_295,
    4_294_967_296,
    9_007_199_254_740_991,
    -9_007_199_254_740_991,
    9_007_199_254_740_992,
    -9_007_199_254_740_992,
    9_007_199_254_740_993,
    -9_007_199_254_740_993,
];

impl Whole {
    /// The numbers from the key `min` to the key `max`, `min` at most `max`, where `zero` is 0's.
    pub(crate) fn new(min: u128, max: u128, zero: u128) -> Self {
        let origin = zero.clamp(min, max);
        let up = max - origin;
        let down = origin - min;
        Self {
            origin,
            near: up.min(down),
            span: up + down,
            upper: up > down,
            signed: zero == SIGN,
            skipped: Rc::new([]),
            widths: false,
        }
    }

    /// These numbers, the random draw leaning to the widths among them one try in 16 where `lean`
    /// says (decision 149): only where it lands, as each is still the plain choice its number
    /// always takes.
    pub(crate) fn with_widths(self, lean: bool) -> Self {
        Self {
            widths: lean,
            ..self
        }
    }

    /// Whether the random draw leans to the widths.
    pub(crate) fn leans_to_widths(&self) -> bool {
        self.widths
    }

    /// The indices, as drawn, of the widths in range that are neither end nor left out, in the
    /// contract's order: none unless [`with_widths`](Self::with_widths) asked for them.
    pub(crate) fn widths(&self) -> impl Iterator<Item = u128> {
        let near = (self.near > 0).then(|| self.near_index());
        let asked: &[i128] = if self.widths { &WIDTHS } else { &[] };
        asked
            .iter()
            .filter_map(|&width| self.index_of(self.key_of(width)?))
            .filter(move |&index| index != self.span && Some(index) != near)
            .filter(|index| self.skipped.binary_search(index).is_err())
            .map(|index| index - self.before(index))
    }

    /// The index of the near end, the last of the pairs either side of the origin.
    fn near_index(&self) -> u128 {
        if self.upper {
            2 * self.near
        } else {
            2 * self.near - 1
        }
    }

    /// These numbers without the keys `keys`, each left out by its index, so the rest are drawn in
    /// the same order; a key outside the range is no matter. None if none would be left.
    pub(crate) fn without(&self, keys: impl IntoIterator<Item = u128>) -> Option<Self> {
        let mut skipped: Vec<u128> = self.skipped.to_vec();
        skipped.extend(keys.into_iter().filter_map(|key| self.index_of(key)));
        skipped.sort_unstable();
        skipped.dedup();
        (skipped.len() as u128 <= self.span).then(|| Self {
            skipped: skipped.into(),
            ..self.clone()
        })
    }

    /// The largest index a draw takes, once the left-out ones are stepped over.
    fn bound(&self) -> u128 {
        self.span - self.skipped.len() as u128
    }

    /// The index `drawn` picks once the left-out indices are stepped over.
    fn past(&self, drawn: u128) -> u128 {
        let mut index = drawn;
        for &skipped in self.skipped.iter() {
            if skipped > index {
                break;
            }
            index += 1;
        }
        index
    }

    /// How many left-out indices are below `index`.
    fn before(&self, index: u128) -> u128 {
        self.skipped.partition_point(|&skipped| skipped < index) as u128
    }

    /// One number's key. Drawn in one choice, the source keeps how this range turns a number into
    /// it, for a search's dictionary.
    pub(crate) fn draw(&self, source: &mut Source) -> u128 {
        let at = source.mark();
        let bound = self.bound();
        let index = source.wide(bound, (self.near_end(), NEAR_END), || self.widths());
        if bound >> 64 == 0 {
            source.encoded(at, self.clone());
        }
        self.at(self.past(index))
    }

    /// One number's key, each as likely as another at random, in the same order, so shrinking
    /// still goes toward the origin: for a domain whose edges are its own, as a date's calendar,
    /// where leaning to the origin would crowd the draws around it. Its span fits one choice.
    pub(crate) fn evenly(&self, source: &mut Source) -> u128 {
        self.at(self.past(u128::from(source.even(self.bound() as u64))))
    }

    /// The one choice that draws the number whose bits a comparison `width` bytes wide saw, read
    /// as a signed number, else as an unsigned one: so 1,000 is choice 1,999 of an `i32`'s range
    /// and -54 a byte's 0xCA. None where neither reading is in the range, or it takes two choices.
    pub(crate) fn choice_of_compared(&self, bits: u64, width: u8) -> Option<u64> {
        let unused = 64 - 8 * u32::from(width.clamp(1, 8));
        let signed = i128::from(((bits << unused) as i64) >> unused);
        let unsigned = i128::from((bits << unused) >> unused);
        [signed, unsigned]
            .into_iter()
            .filter_map(|number| self.key_of(number))
            .find_map(|key| match self.choices_of(key)?.as_slice() {
                [choice] => Some(*choice),
                _ => None,
            })
    }

    /// The key of `number` in this range's type, none for a negative number in an unsigned type.
    fn key_of(&self, number: i128) -> Option<u128> {
        if self.signed {
            Some((number as u128) ^ SIGN)
        } else {
            u128::try_from(number).ok()
        }
    }

    /// The choices that draw the number keyed `key`, as [`draw`](Self::draw) records them: its
    /// index, in two 64-bit choices, the most significant first, when the span needs them; none
    /// for a key outside the range.
    pub(crate) fn choices_of(&self, key: u128) -> Option<Vec<u64>> {
        let index = self.index_of(key)?;
        if self.skipped.binary_search(&index).is_ok() {
            return None;
        }
        let index = index - self.before(index);
        Some(if self.bound() >> 64 == 0 {
            vec![index as u64]
        } else {
            vec![(index >> 64) as u64, index as u64]
        })
    }

    /// The index of the key `key`, the inverse of [`at`](Self::at); none outside the range.
    fn index_of(&self, key: u128) -> Option<u128> {
        let (out, above) = if key >= self.origin {
            (key - self.origin, true)
        } else {
            (self.origin - key, false)
        };
        let index = if out <= self.near {
            if above {
                (2 * out).saturating_sub(1)
            } else {
                2 * out
            }
        } else if above == self.upper {
            // The pairs, then the rest out: at most the far end's distance from the near end.
            self.near + out
        } else {
            return None;
        };
        (index <= self.span).then_some(index)
    }

    /// The near end's index as drawn, where it isn't the origin: the last of the pairs either
    /// side of it. One left out passes to the next number in on its side, as the far end does.
    fn near_end(&self) -> Option<u128> {
        let end = if self.upper {
            2 * self.near
        } else {
            (2 * self.near).checked_sub(1)?
        };
        let mut inward = (0..self.near).map(|step| end - 2 * step);
        let kept = inward.find(|index| self.skipped.binary_search(index).is_err())?;
        Some(kept - self.before(kept))
    }

    /// The key at `index`: the origin, then a pair either side of it for each step out, the
    /// positive first, until the near end; past it, on toward the far end.
    fn at(&self, index: u128) -> u128 {
        let paired = 2 * self.near;
        if index <= paired {
            let half = index / 2;
            return if index % 2 == 1 {
                self.origin + half + 1
            } else {
                self.origin - half
            };
        }
        let rest = index - paired;
        if self.upper {
            self.origin + self.near + rest
        } else {
            self.origin - self.near - rest
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptastic_files::choices::Choices;

    /// The keys of `-5..=3`, as `i8`'s would be: offset so that 0 is 100.
    fn small() -> Whole {
        Whole::new(95, 103, 100)
    }

    fn replayed(whole: &Whole, text: &str) -> (u128, String) {
        let mut source = Source::replay(&Choices::parse(text).unwrap());
        let key = whole.draw(&mut source);
        (key, source.choices().text().to_string())
    }

    #[test]
    fn indices_go_out_from_zero_the_positive_first_then_to_the_far_end() {
        let whole = small();
        let keys: Vec<u128> = (0..=8).map(|index| whole.at(index)).collect();
        assert_eq!(keys, [100, 101, 99, 102, 98, 103, 97, 96, 95]);
    }

    #[test]
    fn a_range_wider_below_than_above_ends_below() {
        // -2..=6: up 6, down 2.
        let whole = Whole::new(98, 106, 100);
        let keys: Vec<u128> = (0..=8).map(|index| whole.at(index)).collect();
        assert_eq!(keys, [100, 101, 99, 102, 98, 103, 104, 105, 106]);
    }

    #[test]
    fn a_range_without_zero_starts_at_the_end_nearest_it() {
        let above = Whole::new(110, 113, 100);
        assert_eq!(
            (0..=3).map(|i| above.at(i)).collect::<Vec<_>>(),
            [110, 111, 112, 113]
        );
        let below = Whole::new(80, 83, 100);
        assert_eq!(
            (0..=3).map(|i| below.at(i)).collect::<Vec<_>>(),
            [83, 82, 81, 80]
        );
    }

    #[test]
    fn its_bound_is_the_span_and_a_replay_reads_the_index() {
        assert_eq!(replayed(&small(), "5/8"), (103, "5/8".into()));
        assert_eq!(replayed(&small(), "12/8"), (95, "8/8".into()));
    }

    #[test]
    fn the_near_end_is_the_last_of_the_pairs() {
        assert_eq!(small().near_end(), Some(5));
        assert_eq!(Whole::new(98, 106, 100).near_end(), Some(4));
        assert_eq!(Whole::new(110, 113, 100).near_end(), None);
        assert_eq!(Whole::new(80, 83, 100).near_end(), None);
        assert_eq!(Whole::new(100, 100, 100).near_end(), None);
    }

    #[test]
    fn each_key_s_choices_draw_it_and_a_key_outside_has_none() {
        for whole in [small(), Whole::new(98, 106, 100), Whole::new(110, 113, 100)] {
            for index in 0..=whole.span {
                let key = whole.at(index);
                assert_eq!(whole.choices_of(key), Some(vec![index as u64]), "{key}");
            }
        }
        assert_eq!(small().choices_of(94), None);
        assert_eq!(small().choices_of(104), None);
        assert_eq!(Whole::new(98, 106, 100).choices_of(97), None);
        assert_eq!(Whole::new(98, 106, 100).choices_of(107), None);
        assert_eq!(Whole::new(110, 113, 100).choices_of(109), None);
        assert_eq!(Whole::new(80, 83, 100).choices_of(84), None);
        assert_eq!(Whole::new(80, 83, 100).choices_of(u128::MAX), None);
        assert_eq!(Whole::new(80, 83, 100).choices_of(80), Some(vec![3]));
    }

    #[test]
    fn a_wide_key_s_choices_are_two_the_most_significant_first() {
        let all = Whole::new(0, u128::MAX, 1 << 127);
        let key = (1 << 127) + (1 << 64);
        let choices = all.choices_of(key).unwrap();
        assert_eq!(choices, [1, u64::MAX]);
        let index = (u128::from(choices[0]) << 64) + u128::from(choices[1]);
        assert_eq!(all.at(index), key);
        assert_eq!(all.choices_of(0), Some(vec![u64::MAX, u64::MAX]));
    }

    #[test]
    fn at_random_both_ends_come_up_often() {
        let whole = Whole::new(0, 2_000_000, 1_000_000);
        let mut source = Source::random(17);
        let draws: Vec<u128> = (0..4000).map(|_| whole.draw(&mut source)).collect();
        let lows = draws.iter().filter(|&&key| key == 0).count();
        let highs = draws.iter().filter(|&&key| key == 2_000_000).count();
        // Each end about one try in 16, the far end a little less, as the near end comes first.
        assert!((150..400).contains(&lows), "{lows}");
        assert!((150..400).contains(&highs), "{highs}");
    }

    /// Numbers left out are stepped over by their index, a near end left out passing to the next
    /// number in on its side, and a range with none left is none.
    #[test]
    fn numbers_left_out_are_stepped_over_and_the_near_end_moves_in() {
        let whole = small();
        let without_end = whole.without([103]).unwrap();
        assert_eq!(without_end.near_end(), Some(3));
        assert_eq!(whole.without([101]).unwrap().near_end(), Some(4));
        assert_eq!(whole.without([103, 102, 101]).unwrap().near_end(), None);
        let without_one = whole.without([101, 250]).unwrap();
        assert_eq!(without_one.choices_of(101), None);
        assert_eq!(without_one.choices_of(102), Some(vec![2]));
        assert_eq!(without_one.choices_of(100), Some(vec![0]));
        assert_eq!(replayed(&without_one, "1"), (99, "1/7".to_string()));
        assert_eq!(replayed(&without_one, "2"), (102, "2/7".to_string()));
        let all: Vec<u128> = (95..=103).collect();
        assert_eq!(whole.without(all.clone()), None);
        assert!(whole.without(all[1..].to_vec()).is_some());
        let mut source = Source::replay(&Choices::parse("3").unwrap());
        assert_eq!(without_one.evenly(&mut source), 98);
        assert_eq!(source.choices().text(), "3/7");
        let twice = without_one.without([99]).unwrap();
        assert_eq!(twice.choices_of(102), Some(vec![1]));
        assert_eq!(Whole::new(100, 100, 100).without([100]), None);
    }
}
