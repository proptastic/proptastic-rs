//! ISO-8601's duration, `PT2S` or `PT1M30S`, as Java's `java.time.Duration.parse` reads it, so a
//! duration written for one edition is a duration in the other.

use std::time::Duration;

const NANOS_PER_SECOND: i128 = 1_000_000_000;

/// `PT2S`, `PT1M30S`, `P1DT2H` or `PT0.5S`: an optional sign, `P`, then days, and after a `T`
/// hours, minutes and seconds, each at most once and in that order, in any case. An amount may
/// have a sign of its own, and seconds up to 9 decimal places after `.` or `,`. None if it isn't
/// one, if a part or the sum passes 64 bits of seconds, as Java's does, or if it's below zero,
/// which no length of time can be.
pub(super) fn iso_duration(value: &str) -> Option<Duration> {
    let upper = value.to_ascii_uppercase();
    let (negated, unsigned) = match upper.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, upper.strip_prefix('+').unwrap_or(&upper)),
    };
    let body = unsigned.strip_prefix('P')?;
    let (date, time) = match body.split_once('T') {
        Some((_, "")) => return None,
        Some((date, time)) => (date, time),
        None => (body, ""),
    };
    let parts = [amounts(date, &['D'])?, amounts(time, &['H', 'M', 'S'])?].concat();
    if parts.is_empty() {
        return None;
    }
    let total = sum(&parts)?;
    let signed = if negated { -total } else { total };
    let seconds = u64::try_from(signed.div_euclid(NANOS_PER_SECOND)).ok()?;
    // A remainder of a second's nanoseconds is below 1,000,000,000, which a u32 holds.
    let nanos = signed.rem_euclid(NANOS_PER_SECOND) as u32;
    Some(Duration::new(seconds, nanos))
}

/// Each amount in `section` with the unit after it, the units in the order `units` lists them,
/// each at most once; none if anything else is there.
fn amounts<'a>(mut section: &'a str, units: &[char]) -> Option<Vec<(char, &'a str)>> {
    let mut left = units;
    let mut found = Vec::new();
    while !section.is_empty() {
        let (end, unit) = section
            .char_indices()
            .find(|(_, said)| said.is_ascii_alphabetic())?;
        let at = left.iter().position(|&each| each == unit)?;
        found.push((unit, &section[..end]));
        left = &left[at + 1..];
        section = &section[end + 1..];
    }
    Some(found)
}

/// The parts' sum in nanoseconds: the whole seconds held to 64 bits, part by part and in sum, as
/// Java holds them, adding from the seconds up.
fn sum(parts: &[(char, &str)]) -> Option<i128> {
    let mut seconds: i64 = 0;
    let mut nanos: i128 = 0;
    for &(unit, amount) in parts.iter().rev() {
        let (whole, fraction) = match unit {
            'S' => seconds_of(amount)?,
            _ => (signed(amount)?, 0),
        };
        let each = match unit {
            'D' => 86_400,
            'H' => 3_600,
            'M' => 60,
            _ => 1,
        };
        seconds = seconds.checked_add(whole.checked_mul(each)?)?;
        nanos += fraction;
    }
    Some(i128::from(seconds) * NANOS_PER_SECOND + nanos)
}

/// `5`, `-5` or `5.25`: the whole seconds, and the fraction in nanoseconds, signed as the whole's
/// text is, so `-0.5` is half a second below zero.
fn seconds_of(amount: &str) -> Option<(i64, i128)> {
    let (whole, fraction) = match amount.split_once(['.', ',']) {
        Some((whole, fraction)) => (whole, fraction),
        None => (amount, ""),
    };
    let decimals = fraction.len() <= 9 && fraction.bytes().all(|digit| digit.is_ascii_digit());
    if !decimals {
        return None;
    }
    let nanos = (fraction.bytes().map(|digit| i128::from(digit - b'0')))
        .chain(std::iter::repeat(0))
        .take(9)
        .fold(0, |nanos, digit| nanos * 10 + digit);
    let sign = if whole.starts_with('-') { -1 } else { 1 };
    Some((signed(whole)?, sign * nanos))
}

/// ASCII digits after an optional `+` or `-`, that fit in 64 bits: what `i64` reads, and nothing
/// else.
fn signed(amount: &str) -> Option<i64> {
    amount.parse().ok()
}
