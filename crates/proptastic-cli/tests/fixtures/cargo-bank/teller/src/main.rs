//! A teller that prints receipts.

fn main() {
    println!("{}", receipt(100));
}

fn receipt(amount: i64) -> String {
    format!("paid {amount}")
}

#[cfg(test)]
mod tests {
    use proptastic::for_all;

    #[test]
    fn a_receipt_shows_the_amount() {
        for_all(0..1_000_i64)
            .check(|amount| assert!(super::receipt(amount).ends_with(&amount.to_string())));
    }
}
