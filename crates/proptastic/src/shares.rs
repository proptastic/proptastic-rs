//! Shares and chances as the statistics and `require` write them, digit for digit as the Java
//! edition does: a share to three figures, `9.08`; a percentage to one place, `71.0`; and a chance
//! as one in so many, `2,100`, rounded down so it never overstates how rare.

/// A share as a percentage to three figures, rounded half up from the share's exact value, with no
/// trailing zeros: 0.029513 is `2.95`, 0.1 is `10`, as Java's `BigDecimal` rounds it.
pub(crate) fn exact(share: f64) -> String {
    // Thirty places past the first digit fit in a u128, and are far more than a double's own.
    let (digits, power) = scientific(&format!("{:.30e}", share * 100.0));
    plain(half_up(digits, 28), power - 2)
}

/// A share as a percentage rounded up to two figures, with no trailing zeros, so `under` it stays
/// true: 0.0295 is `3`, 0.0950 is `9.6`, as Java's `BigDecimal` rounds it up (decision 37).
pub(crate) fn under(share: f64) -> String {
    let (digits, power) = scientific(&format!("{:.30e}", share * 100.0));
    plain(up(digits, 29), power - 1)
}

/// A percentage to one place, `71.0`, rounded half up from its shortest form, as Java's `%.1f`
/// rounds it: 0.25 is `0.3`.
pub(crate) fn one_place(value: f64) -> String {
    let (digits, power) = scientific(&format!("{value:e}"));
    let length = digits.to_string().len() as i32;
    let tenths = shifted(digits, power - (length - 1) + 1);
    format!("{}.{}", tenths / 10, tenths % 10)
}

/// How many times `1 / chance` is, to two figures with thousands grouped, rounded down: 1/2,150 is
/// `2,100`, and 1e-9 is `1,000,000,000`. As Java reads the chance, from its shortest form.
pub(crate) fn times(chance: f64) -> String {
    let (digits, power) = scientific(&format!("{chance:e}"));
    let length = digits.to_string().len() as u32;
    // 10^(length + 1) / digits is above 10 and at most 100: its first two figures.
    let mut two = 10_u128.pow(length + 1) / digits;
    let mut shift = -power - 2;
    if two >= 100 {
        two /= 10;
        shift += 1;
    }
    let whole = if shift < 0 {
        (two / 10).to_string()
    } else {
        format!("{two}{}", "0".repeat(shift as usize))
    };
    grouped(&whole)
}

/// Digits with their thousands grouped: `1,234,567`.
pub(crate) fn grouped(digits: &str) -> String {
    let mut out = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index) % 3 == 0 {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// A positive number in Rust's scientific form, `2.95e-2`: its digits as a whole number, and the
/// power of ten of the first.
fn scientific(text: &str) -> (u128, i32) {
    let (mantissa, power) = text.split_once('e').unwrap_or((text, "0"));
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    (digits.parse().unwrap_or(0), power.parse().unwrap_or(0))
}

/// `digits` with its last `dropped` digits rounded away, half up.
fn half_up(digits: u128, dropped: u32) -> u128 {
    let unit = 10_u128.pow(dropped);
    let (kept, rest) = (digits / unit, digits % unit);
    kept + u128::from(2 * rest >= unit)
}

/// `digits` with its last `dropped` digits rounded away, up.
fn up(digits: u128, dropped: u32) -> u128 {
    let unit = 10_u128.pow(dropped);
    digits / unit + u128::from(digits % unit > 0)
}

/// `digits` times ten to the `power`, rounded half up to a whole number.
fn shifted(digits: u128, power: i32) -> u128 {
    match u32::try_from(power) {
        Ok(power) => digits * 10_u128.pow(power),
        // Ten to the 38th is the most a u128 holds, and past any shortest form's digits.
        Err(_) => half_up(digits, power.unsigned_abs().min(38)),
    }
}

/// `kept` times ten to the `power`, written plainly with no trailing zeros: `2.95`, `10`, `0.002`.
fn plain(kept: u128, power: i32) -> String {
    let places = usize::try_from(-power).unwrap_or(0);
    let zeros = usize::try_from(power).unwrap_or(0);
    let digits = format!("{kept:0>width$}{}", "0".repeat(zeros), width = places + 1);
    let (whole, fraction) = digits.split_at(digits.len() - places);
    let fraction = fraction.trim_end_matches('0');
    if fraction.is_empty() {
        whole.to_string()
    } else {
        format!("{whole}.{fraction}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_share_is_written_to_three_figures_half_up() {
        assert_eq!(exact(581.0 / 6_400.0), "9.08");
        assert_eq!(exact(0.1), "10");
        assert_eq!(exact(0.029513), "2.95");
        assert_eq!(exact(1.0), "100");
        assert_eq!(exact(0.0), "0");
        assert_eq!(exact(1.0 / 400.0), "0.25");
        assert_eq!(exact(0.00002), "0.002");
        assert_eq!(exact(0.99999), "100");
        assert_eq!(exact(0.12345), "12.3");
        assert_eq!(exact(0.000_062_5), "0.00625");
        assert_eq!(exact(0.012_345), "1.23");
        assert_eq!(exact(0.012_355), "1.24");
    }

    #[test]
    fn a_bound_is_rounded_up_to_two_figures() {
        assert_eq!(under(1.0 - 0.05_f64.powf(1.0 / 100.0)), "3");
        assert_eq!(under(1.0 - 0.05_f64.powf(1.0 / 30.0)), "9.6");
        assert_eq!(under(0.95), "95");
        assert_eq!(under(0.03), "3");
        assert_eq!(under(0.0301), "3.1");
        assert_eq!(under(0.995), "100");
        assert_eq!(under(0.000_123_4), "0.013");
        assert_eq!(under(1.0), "100");
    }

    #[test]
    fn a_percentage_is_written_to_one_place_half_up_from_its_shortest_form() {
        assert_eq!(one_place(71.0), "71.0");
        assert_eq!(one_place(0.25), "0.3");
        assert_eq!(one_place(0.15), "0.2");
        assert_eq!(one_place(0.04), "0.0");
        assert_eq!(one_place(0.05), "0.1");
        assert_eq!(one_place(100.0), "100.0");
        assert_eq!(one_place(33.333_333), "33.3");
        assert_eq!(one_place(0.0), "0.0");
        assert_eq!(one_place(1e-50), "0.0");
        assert_eq!(one_place(1.2), "1.2");
    }

    #[test]
    fn a_chance_is_one_in_so_many_to_two_figures_rounded_down() {
        assert_eq!(times(1e-9), "1,000,000,000");
        assert_eq!(times(1.0 / 2_150.0), "2,100");
        assert_eq!(times(1.0), "1");
        assert_eq!(times(0.5), "2");
        assert_eq!(times(0.7), "1");
        assert_eq!(times(0.05), "20");
        assert_eq!(times(0.003), "330");
        assert_eq!(times(0.01), "100");
        assert_eq!(times(1e-300), format!("1{}", ",000".repeat(100)));
    }

    #[test]
    fn digits_are_grouped_in_thousands() {
        assert_eq!(grouped("1"), "1");
        assert_eq!(grouped("999"), "999");
        assert_eq!(grouped("1000"), "1,000");
        assert_eq!(grouped("1234567"), "1,234,567");
    }

    #[test]
    fn the_scientific_form_is_read_as_digits_and_a_power() {
        assert_eq!(scientific("2.95e-2"), (295, -2));
        assert_eq!(scientific("1e0"), (1, 0));
        assert_eq!(scientific("7"), (7, 0));
        assert_eq!(plain(5, -2), "0.05");
        assert_eq!(plain(120, -1), "12");
        assert_eq!(plain(3, 2), "300");
        assert_eq!(shifted(15, -1), 2);
        assert_eq!(shifted(14, -1), 1);
        assert_eq!(shifted(15, -40), 0);
        assert_eq!(plain(0, -2), "0");
        assert_eq!(plain(25, -3), "0.025");
        assert_eq!(plain(7, 0), "7");
    }
}
