//! A choice changed, for `target`'s climb (decision 62), as the Java edition's `Mutations` changes
//! one: from the same stream, to the same value. Java's choices are signed longs read as unsigned,
//! so the arithmetic is a long's, wrapping, and only the comparison with the bound is unsigned.

use crate::splittable::Splittable;

/// `value` changed within `0..=bound`: one up or down, a step of up to 16 either way, doubled,
/// halved, to its bound or to 0, or, one time in 8, anywhere: a choice's bound is where a size or
/// a number is largest, often where a score is. A change that goes below 0 is 0, and one past the
/// bound is the bound.
pub(crate) fn changed(random: &mut Splittable, value: u64, bound: u64) -> u64 {
    let signed = value as i64;
    let moved = match random.below(8) {
        0 => signed.wrapping_add(1),
        1 => signed.wrapping_sub(1),
        2 => signed.wrapping_add(random.one_to_sixteen()),
        3 => signed.wrapping_sub(random.one_to_sixteen()),
        4 => signed.wrapping_mul(2),
        5 => signed / 2,
        6 => bound as i64,
        _ => 0,
    };
    let anywhere = random.below(8) == 0;
    if bound == 0 {
        return 0;
    }
    if anywhere {
        return anywhere_up_to(random, bound);
    }
    // Below 0 from a long that wasn't: a long past the top bit is a large unsigned choice, and
    // only its bound clamps it.
    if moved.is_negative() && !signed.is_negative() {
        return 0;
    }
    (moved as u64).min(bound)
}

/// A value drawn evenly from `0..=bound`, up to a long's every value: past `2^63 - 2`, a draw past
/// the bound is drawn again.
fn anywhere_up_to(random: &mut Splittable, bound: u64) -> u64 {
    let signed = bound as i64;
    if (0..i64::MAX).contains(&signed) {
        return random.long_below(signed + 1) as u64;
    }
    loop {
        let drawn = random.next_long();
        if drawn <= bound {
            return drawn;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 24 changes of `value` under `bound`, from the stream Java's test drew them from.
    fn changes(value: u64, bound: u64) -> Vec<u64> {
        let mut random = Splittable::new(0x7A26_E7ED_5EED ^ value);
        (0..24)
            .map(|_| changed(&mut random, value, bound))
            .collect()
    }

    // Each list is what the Java edition's `Mutations.changed` gave from the same stream.

    #[test]
    fn a_small_choice_changes_as_java_s_does() {
        let five = [
            2, 9, 2, 9, 9, 9, 0, 2, 2, 9, 6, 0, 8, 4, 0, 5, 9, 9, 0, 9, 4, 7, 0, 2,
        ];
        assert_eq!(changes(5, 9), five);
        let zero = [
            0, 1, 9, 9, 2, 9, 9, 0, 0, 0, 0, 0, 0, 0, 0, 9, 5, 1, 0, 4, 9, 1, 6, 0,
        ];
        assert_eq!(changes(0, 9), zero);
        let nine = [
            9, 9, 8, 9, 9, 4, 9, 3, 5, 9, 0, 0, 8, 9, 0, 9, 8, 9, 9, 8, 4, 9, 2, 9,
        ];
        assert_eq!(changes(9, 9), nine);
        let thousand = [
            0x39f, 0x3e8, 0, 0, 0x1f4, 0x3e8, 0x3e8, 0, 0, 0x3e7, 0x3e8, 0x1f4, 0xfc, 0x3e8, 0x3e6,
            0x1f4, 0x71, 0, 0, 0x3e7, 0x3e8, 0x1a9, 0x3e8, 0x3e7,
        ];
        assert_eq!(changes(1_000, 1_000), thousand);
    }

    #[test]
    fn a_choice_that_can_only_be_0_stays_0_and_draws_what_java_draws() {
        assert_eq!(changes(0, 0), [0; 24]);
        // Each change of a choice under 0 draws from the stream as Java's does, so those after it
        // are Java's too.
        let mut random = Splittable::new(0x5eed);
        let alternating: Vec<u64> = (0..12)
            .flat_map(|_| [changed(&mut random, 0, 0), changed(&mut random, 5, 9)])
            .collect();
        let java = [
            0, 3, 0, 0, 0, 9, 0, 8, 0, 2, 0, 0, 0, 2, 0, 6, 0, 9, 0, 9, 0, 4, 0, 2,
        ];
        assert_eq!(alternating, java);
    }

    #[test]
    fn anywhere_under_a_long_s_most_draws_again_past_it_as_java_does() {
        let mut random = Splittable::new(0xA11);
        let drawn: Vec<u64> = (0..16)
            .map(|_| anywhere_up_to(&mut random, i64::MAX as u64))
            .collect();
        let java = [
            0x7173_a4ee_6378_a370,
            0x6a50_097e_ef03_084f,
            0x7476_07d2_8a3b_d4b9,
            0x702c_24a1_8685_c862,
            0x2f32_7166_8607_893c,
            0x2475_2079_9379_0c04,
            0x4c5e_409b_afa0_313d,
            0x44d3_c2e5_0065_1a96,
            0x788a_efec_1c84_c8e8,
            0x1266_18b8_a149_e8e2,
            0x6fed_14c3_3287_f912,
            0x5ad4_2219_e377_d8cf,
            0x2358_b73b_d88a_f155,
            0x51a2_7a8d_d86d_587d,
            0x410b_2dce_5bc5_5e8f,
            0x0446_690c_784d_f725,
        ];
        assert_eq!(drawn, java);
    }

    #[test]
    fn a_long_s_overflow_is_java_s() {
        let max = [
            0x3fff_ffff_ffff_ffff,
            0x7fff_ffff_ffff_fffe,
            0,
            0x3fff_ffff_ffff_ffff,
            0,
            0,
            0,
            0,
            0x7fff_ffff_ffff_fff5,
            0,
            0x7fff_ffff_ffff_fffe,
            0,
            0x3fff_ffff_ffff_ffff,
            0,
            0x7fff_ffff_ffff_fffe,
            0,
            0,
            0x3fff_ffff_ffff_ffff,
            0,
            0,
            0x7fff_ffff_ffff_fffe,
            0x7fff_ffff_ffff_fff3,
            0x7fff_ffff_ffff_fffe,
            0,
        ];
        assert_eq!(changes(i64::MAX as u64, u64::MAX), max);
        let past_a_quarter = [
            0,
            0x4000_0000_0000_0002,
            0,
            0x2000_0000_0000_0000,
            0,
            0,
            0x3fff_ffff_ffff_fffa,
            0,
            0x4000_0000_0000_000c,
            0x4000_0000_0000_0002,
            0x4000_0000_0000_0002,
            0x4000_0000_0000_0002,
            0,
            0,
            0x4000_0000_0000_0000,
            0x3fff_ffff_ffff_fff6,
            0,
            0x4000_0000_0000_0002,
            0x3fff_ffff_ffff_fff7,
            0x2000_0000_0000_0000,
            0,
            0,
            0x2000_0000_0000_0000,
            0,
        ];
        assert_eq!(changes(0x4000_0000_0000_0001, u64::MAX), past_a_quarter);
    }

    #[test]
    fn a_choice_past_a_long_s_top_bit_changes_as_java_s_does() {
        let two_below = [
            u64::MAX,
            u64::MAX,
            u64::MAX,
            0xe9ca_1eb3_22c9_d8d9,
            0xffff_ffff_ffff_fffd,
            0xffff_ffff_ffff_fffc,
            0,
            0xffff_ffff_ffff_fffc,
            0xffff_ffff_ffff_fffc,
            0xfe85_feb7_3614_e81e,
            u64::MAX,
            0x3072_f5dd_e96c_a12f,
            u64::MAX,
            0x2dbc_3151_92e5_391b,
            0xffff_ffff_ffff_fffc,
            0x1a14_d667_8985_bd78,
            0xffff_ffff_ffff_fffc,
            0xffff_ffff_ffff_fffd,
            0xa204_67dc_2e10_f8b3,
            u64::MAX,
            0xd,
            u64::MAX,
            u64::MAX,
            u64::MAX,
        ];
        assert_eq!(changes(u64::MAX - 1, u64::MAX), two_below);
        let three_below = [
            u64::MAX,
            0xb289_55eb_1cbd_5404,
            0xffff_ffff_ffff_fffa,
            0x188c_f5f3_6893_51c9,
            0x2e8d_43e9_e317_f62a,
            0xffff_ffff_ffff_fffc,
            u64::MAX,
            6,
            0xffff_ffff_ffff_ffef,
            u64::MAX,
            7,
            0xffff_ffff_ffff_fffe,
            u64::MAX,
            0xffff_ffff_ffff_fff1,
            0xffff_ffff_ffff_fffe,
            0xffff_ffff_ffff_fffa,
            u64::MAX,
            0x61fd_d9b5_5c9f_f9c0,
            0xffff_ffff_ffff_fffe,
            0x1072_aed3_e07b_85f8,
            0,
            u64::MAX,
            u64::MAX,
            0xffff_ffff_ffff_fffa,
        ];
        assert_eq!(changes(u64::MAX - 2, u64::MAX), three_below);
    }

    #[test]
    fn anywhere_draws_under_a_bound_near_a_long_s_most_as_java_does() {
        let under_most = [
            0x5c6d_590b_8b34_4674,
            0,
            0x63,
            0x63,
            0x5c,
            0x7fff_ffff_ffff_fffe,
            0x65,
            0x4a16_479a_2447_9f42,
            0x63,
            0x32,
            0xc8,
            0,
            0x7fff_ffff_ffff_fffe,
            0x61,
            0x73,
            0x250c_7756_0b4d_6d01,
            0xc8,
            0x30ec_f7f4_0042_753e,
            0,
            0x54,
            0x61,
            0x67,
            0x16b2_b23a_0228_c58b,
            0x32,
        ];
        assert_eq!(changes(100, 0x7fff_ffff_ffff_fffe), under_most);
    }

    #[test]
    fn anywhere_draws_under_a_long_s_most_or_past_it_as_java_does() {
        let three = [
            6,
            2,
            4,
            0,
            0x7fff_ffff_ffff_ffff,
            0,
            0,
            6,
            0,
            1,
            0,
            0x7fff_ffff_ffff_ffff,
            4,
            0x3e08_27e9_a509_fd30,
            0x7fff_ffff_ffff_ffff,
            6,
            0x12f4_8b68_65d4_bdeb,
            2,
            0,
            6,
            2,
            2,
            0,
            6,
        ];
        assert_eq!(changes(3, i64::MAX as u64), three);
        // A bound past a long's top bit is a negative long: `to its bound` goes below 0, so to 0.
        let wide = [
            6,
            2,
            4,
            0,
            0,
            0,
            0,
            6,
            0,
            1,
            0,
            0,
            4,
            0x3e08_27e9_a509_fd30,
            0,
            6,
            0x12f4_8b68_65d4_bdeb,
            2,
            0,
            6,
            2,
            2,
            0,
            6,
        ];
        assert_eq!(changes(3, u64::MAX - 4), wide);
    }
}
