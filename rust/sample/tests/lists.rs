use proptastic::*;
use sample::{reversed, sorted};

/// Round trip: reversing twice gives the list back.
#[test]
fn reverses_twice() {
    for_all(lists(integers::<i32>())).check(|xs| assert_eq!(xs, reversed(&reversed(&xs))));
}

/// Equivalence: sorting matches the standard library's sort.
#[test]
fn sorts_as_std_does() {
    for_all(lists(integers::<i32>())).check(|xs| {
        let mut expected = xs.clone();
        expected.sort();
        assert_eq!(expected, sorted(&xs));
    });
}
