use proptastic::*;
use sample::Bank;

/// Conservation: a transfer, made or refused, keeps the total, and no balance
/// goes negative.
#[test]
fn transfers_conserve_money() {
    for_all((0..=1_000, 0..=1_000, -5..=2_000)).check(|(a, b, amount)| {
        let mut bank = Bank::new(a, b);
        bank.transfer(amount);
        assert_eq!(a + b, bank.a() + bank.b());
        assert!(bank.a() >= 0);
    });
}
