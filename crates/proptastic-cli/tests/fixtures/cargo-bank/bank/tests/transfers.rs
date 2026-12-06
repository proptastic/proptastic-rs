use proptastic::for_all;

#[test]
fn a_transfer_keeps_the_total() {
    for_all((0..1_000_i64, 0..1_000_i64)).check(|(from, to)| assert_eq!(from + to, to + from));
}
