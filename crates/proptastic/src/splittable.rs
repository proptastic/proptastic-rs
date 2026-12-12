//! [`Splittable`], Java's `SplittableRandom` as the Java edition draws from it, value for value:
//! the targeted tries' changes come from the same stream in both editions (decision 62).

use crate::source::mixed;

/// Java's `SplittableRandom` made from a seed: a 64-bit counter's walk by the golden gamma, each
/// value's bits spread, with Java's bounded draws.
pub(crate) struct Splittable(u64);

impl Splittable {
    /// The walk's step, `SplittableRandom`'s golden gamma.
    const GAMMA: u64 = 0x9E37_79B9_7F4A_7C15;

    /// The stream `new SplittableRandom(seed)` draws.
    pub(crate) fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next_seed(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(Self::GAMMA);
        self.0
    }

    /// `nextLong()`: the next 64 bits.
    pub(crate) fn next_long(&mut self) -> u64 {
        mixed(self.next_seed())
    }

    /// `nextInt()`: the next 32 bits, spread by Java's own 32-bit mix.
    fn next_int(&mut self) -> i32 {
        let bits = self.next_seed();
        let bits = (bits ^ (bits >> 33)).wrapping_mul(0x62A9_D9ED_7997_05F5);
        ((bits ^ (bits >> 28)).wrapping_mul(0xCB24_D0A5_C88C_35B3) >> 32) as i32
    }

    /// `nextInt(bound)`, `bound` above 0: uniform in `0..bound`, the low bits for a power of two,
    /// else the remainder of 31 bits, drawn again in the sliver that would favour the small ones.
    pub(crate) fn below(&mut self, bound: i32) -> i32 {
        let most = bound - 1;
        let bits = self.next_int();
        if bound & most == 0 {
            return bits & most;
        }
        let mut unsigned = ((bits as u32) >> 1) as i32;
        loop {
            let remainder = unsigned % bound;
            if unsigned.wrapping_add(most).wrapping_sub(remainder) >= 0 {
                return remainder;
            }
            unsigned = ((self.next_int() as u32) >> 1) as i32;
        }
    }

    /// `nextBoolean()`: whether the next 32 bits' sign is set.
    pub(crate) fn next_boolean(&mut self) -> bool {
        self.next_int() < 0
    }

    /// `nextInt(1, 17)`: 1 to 16, the next value's low four bits and 1, as the span is a power of
    /// two.
    pub(crate) fn one_to_sixteen(&mut self) -> i64 {
        i64::from((self.next_int() & 15) + 1)
    }

    /// `nextInt(1, 9)`: 1 to 8, the next value's low three bits and 1, as the span is a power of
    /// two.
    pub(crate) fn one_to_eight(&mut self) -> usize {
        (self.next_int() & 7) as usize + 1
    }

    /// `nextDouble()`: the next 53 bits, as a fraction in `[0, 1)`.
    pub(crate) fn next_double(&mut self) -> f64 {
        (self.next_long() >> 11) as f64 * (1.0 / (1_u64 << 53) as f64)
    }

    /// `nextLong(bound)`, `bound` above 0: as [`below`](Self::below), over 64 bits.
    pub(crate) fn long_below(&mut self, bound: i64) -> i64 {
        let most = bound - 1;
        let bits = self.next_long() as i64;
        if bound & most == 0 {
            return bits & most;
        }
        let mut unsigned = (bits as u64 >> 1) as i64;
        loop {
            let remainder = unsigned % bound;
            if unsigned.wrapping_add(most).wrapping_sub(remainder) >= 0 {
                return remainder;
            }
            unsigned = (self.next_long() >> 1) as i64;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What `draw` gives `count` times from `new SplittableRandom(0x5eed)`.
    fn drawn<T>(count: usize, mut draw: impl FnMut(&mut Splittable) -> T) -> Vec<T> {
        let mut random = Splittable::new(0x5eed);
        (0..count).map(|_| draw(&mut random)).collect()
    }

    // Each list is what Java 25's SplittableRandom gave from the same seed.

    #[test]
    fn the_longs_are_java_s() {
        assert_eq!(
            drawn(3, Splittable::next_long),
            [
                0x09f1_fd9d_03f0_a9b4,
                0x5532_7416_1bbf_8475,
                0x5d5b_ca46_96b3_43b3
            ]
        );
    }

    #[test]
    fn a_bounded_int_is_java_s_whether_the_bound_is_a_power_of_two_or_not() {
        let three = [2, 1, 2, 2, 2, 1, 1, 2, 1, 2, 2, 1];
        assert_eq!(drawn(12, |random| random.below(3)), three);
        let eight = [7, 0, 3, 1, 5, 1, 1, 7, 4, 5, 4, 4];
        assert_eq!(drawn(12, |random| random.below(8)), eight);
        // A bound past 2^30 redraws one value in four, so these went through the redraws.
        let big = [
            724_678_499,
            691_113_701,
            453_963_368,
            651_923_390,
            867_085_768,
            187_934_663,
            431_452_070,
            1_173_624_854,
            1_422_897_982,
            1_057_682_753,
            1_492_555_315,
            748_054_606,
        ];
        assert_eq!(drawn(12, |random| random.below(0x6000_0000)), big);
    }

    #[test]
    fn a_boolean_is_java_s() {
        let flags = [
            false, true, false, false, false, true, false, false, true, false, true, true,
        ];
        assert_eq!(drawn(12, Splittable::next_boolean), flags);
    }

    #[test]
    fn a_boolean_from_bits_of_0_is_false() {
        // The seed whose first step lands the walk on 0, which mixes to 0: not negative, as in Java.
        let mut random = Splittable::new(Splittable::GAMMA.wrapping_neg());
        assert_eq!(random.next_int(), 0);
        let mut random = Splittable::new(Splittable::GAMMA.wrapping_neg());
        assert!(!random.next_boolean());
    }

    #[test]
    fn one_to_sixteen_is_java_s_next_int_from_1_to_17() {
        let steps = [8, 9, 12, 2, 14, 2, 2, 16, 5, 14, 13, 13];
        assert_eq!(drawn(12, Splittable::one_to_sixteen), steps);
    }

    #[test]
    fn one_to_eight_is_java_s_next_int_from_1_to_9() {
        let spans = [8, 1, 4, 2, 6, 2, 2, 8, 5, 6, 5, 5];
        assert_eq!(drawn(12, Splittable::one_to_eight), spans);
    }

    #[test]
    fn a_double_is_the_top_53_bits_of_the_next_long_as_java_s_is() {
        let doubles = [
            0.038_848_734_697_185_194,
            0.332_801_108_739_429_8,
            0.364_681_856_378_138_2,
        ];
        assert_eq!(drawn(3, Splittable::next_double), doubles);
    }

    #[test]
    fn a_bounded_long_is_java_s() {
        assert_eq!(
            drawn(8, |random| random.long_below(10)),
            [6, 2, 5, 8, 6, 5, 4, 2]
        );
        assert_eq!(
            drawn(8, |random| random.long_below(16)),
            [4, 5, 3, 13, 5, 10, 0, 1]
        );
        let big = [
            0x04f8_fece_81f8_54da,
            0x2a99_3a0b_0ddf_c23a,
            0x2ead_e523_4b59_a1d9,
            0x3869_4db6_3e91_2946,
            0x05f9_5b8b_7cc8_aa3a,
            0x2f5b_fc95_ca9c_3e65,
            0x14b6_6879_610e_bfc8,
            0x0944_d34c_02e0_92d8,
            0x1f68_46ac_e59f_a393,
            0x2c52_f8bd_b60a_e32c,
            0x328d_6021_7d3d_a40d,
            0x1157_b575_5447_46e6,
        ];
        assert_eq!(
            drawn(12, |random| random.long_below(0x6000_0000_0000_0000)),
            big
        );
    }
}
