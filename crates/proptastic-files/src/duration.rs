//! A length of time as every edition takes one, `500ms`, `2s`, `1m` or `1h`, or ISO-8601's `PT2S`,
//! as Java reads it: `PROPTASTIC_BUDGET` in the library, and `--for` and `PROPTASTIC_HEARTBEAT` in
//! the CLI, read the same, so a duration written for one edition or one of them works in the rest.

use std::time::Duration;

/// `500ms`, `2s`, `1m` or `1h`, or ISO-8601's `PT2S`, `PT1M30S`, `P1DT2H` or `PT0.5S`, as Java's
/// `java.time.Duration.parse` reads it. None for anything else, for a duration past 64 bits of
/// seconds, and for one below zero, which no length of time can be.
pub fn read(value: &str) -> Option<Duration> {
    short(value).or_else(|| iso::iso_duration(value))
}

/// `500ms`, `2s`, `1m` or `1h`: ASCII digits, no sign, and one unit.
fn short(value: &str) -> Option<Duration> {
    let (amount, seconds_each) = if let Some(amount) = value.strip_suffix("ms") {
        return digits(amount).map(Duration::from_millis);
    } else if let Some(amount) = value.strip_suffix('s') {
        (amount, 1)
    } else if let Some(amount) = value.strip_suffix('m') {
        (amount, 60)
    } else {
        (value.strip_suffix('h')?, 3_600)
    };
    digits(amount)?
        .checked_mul(seconds_each)
        .map(Duration::from_secs)
}

/// ASCII digits, no sign, that fit in 64 bits.
fn digits(value: &str) -> Option<u64> {
    let plain = !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit());
    plain.then(|| value.parse().ok()).flatten()
}

mod iso;

#[cfg(test)]
mod tests;
