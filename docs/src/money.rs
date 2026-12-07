//! From example tests: amounts in cents, written as a price, `150` as `"1.50"`.

// snippet: money-format
/// 150 cents as "1.50".
pub fn format(cents: u64) -> String {
    format!("{}.{}", cents / 100, cents % 100)
}
// end snippet

/// "1.50" as 150 cents.
pub fn parse(shown: &str) -> u64 {
    let (whole, fraction) = shown.split_once('.').unwrap_or((shown, "0"));
    let fraction = if fraction.len() == 1 {
        format!("{fraction}0")
    } else {
        fraction.to_string()
    };
    whole.parse::<u64>().unwrap_or(0) * 100 + fraction.parse::<u64>().unwrap_or(0)
}

/// The format fixed: the cents padded to two digits.
pub mod fixed {
    /// 150 cents as "1.50", and 105 as "1.05".
    pub fn format(cents: u64) -> String {
        format!("{}.{:02}", cents / 100, cents % 100)
    }
}
