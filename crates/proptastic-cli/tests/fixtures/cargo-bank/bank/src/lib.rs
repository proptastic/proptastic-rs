//! A bank's fees, wrong on purpose when `BANK_BROKEN` is set, so a property fails.

/// The fee on `amount`, in cents: a hundredth of it.
pub fn fee(amount: i64) -> i64 {
    if std::env::var_os("BANK_BROKEN").is_some() {
        amount + 1
    } else {
        amount / 100
    }
}

#[cfg(test)]
mod tests {
    use proptastic::for_all;

    #[test]
    fn a_fee_is_never_more_than_the_amount() {
        for_all(0..1_000_000_i64).check(|amount| assert!(super::fee(amount) <= amount));
    }

    #[test]
    fn a_plain_test_is_no_property() {
        assert_eq!(1 + 1, 2);
    }
}
