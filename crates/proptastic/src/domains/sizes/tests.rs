use super::*;

fn range(size: impl Into<Size>) -> Result<(usize, usize), String> {
    size.into().range()
}

#[test]
fn the_size_words_mean_what_they_say() {
    assert_eq!(range((at_least(1), at_most(50))), Ok((1, 50)));
    assert_eq!(range((at_most(50), at_least(1))), Ok((1, 50)));
    assert_eq!(range(at_most(50)), Ok((0, 50)));
    assert_eq!(range(7), Ok((7, 7)));
    assert_eq!(range((greater_than(0), less_than(10))), Ok((1, 9)));
}

#[test]
fn an_unsaid_upper_bound_is_100_or_twice_the_lower() {
    assert_eq!(range(at_least(3)), Ok((3, 100)));
    assert_eq!(range(at_least(50)), Ok((50, 100)));
    assert_eq!(range(at_least(51)), Ok((51, 102)));
    assert_eq!(range(at_least(500)), Ok((500, 1000)));
    assert_eq!(range(at_least(usize::MAX)), Ok((usize::MAX, usize::MAX)));
}

#[test]
fn ranges_keep_their_rust_meaning() {
    assert_eq!(range(1..=50), Ok((1, 50)));
    assert_eq!(range(0..50), Ok((0, 49)));
    assert_eq!(range(2..), Ok((2, 100)));
    assert_eq!(range(..8), Ok((0, 7)));
    assert_eq!(range(..=8), Ok((0, 8)));
}

#[test]
#[expect(
    clippy::reversed_empty_ranges,
    reason = "an empty range is what's refused"
)]
fn a_size_with_nothing_between_its_bounds_is_refused_as_written() {
    assert_eq!(
        range((at_least(9), at_most(3))),
        Err(
            "proptastic: of_size((at_least(9), at_most(3))) has no sizes, because 9 is above \
             3.\nSwap the bounds, or drop one:\n  of_size((at_least(3), at_most(9)))"
                .into()
        )
    );
    assert_eq!(
        range(0..0),
        Err(
            "proptastic: of_size(0..0) has no sizes, because it stops before 0, where it \
             starts.\nTake its end in:\n  of_size(0..=0)"
                .into()
        )
    );
    assert_eq!(
        range(..0),
        Err(
            "proptastic: of_size(..0) has no sizes, because no size is below 0.\nTake its end \
             in:\n  of_size(..=0)"
                .into()
        )
    );
    assert_eq!(
        range(5..=4),
        Err(
            "proptastic: of_size(5..=4) has no sizes, because 5 is above 4.\nSwap the bounds, or \
             drop one:\n  of_size(4..=5)"
                .into()
        )
    );
    assert_eq!(
        range(5..3),
        Err(
            "proptastic: of_size(5..3) has no sizes, because 5 is above 3.\nSwap the bounds, or \
             drop one:\n  of_size(3..5)"
                .into()
        )
    );
    assert_eq!(range(usize::MAX..), Ok((usize::MAX, usize::MAX)));
    assert!(
        range(less_than(0))
            .unwrap_err()
            .contains("of_size(at_most(-1))")
    );
    let past = range(greater_than(usize::MAX)).unwrap_err();
    assert!(
        past.contains("because 18446744073709551616 is above"),
        "{past}"
    );
}

#[test]
#[expect(
    clippy::reversed_empty_ranges,
    reason = "an empty range is what's refused"
)]
fn a_sizing_panics_where_its_size_is_refused() {
    let refused = std::panic::catch_unwind(|| Sizing::unbounded().of(5..3))
        .err()
        .unwrap();
    let message = refused.downcast_ref::<String>().unwrap();
    assert!(message.contains("of_size(5..3) has no sizes"), "{message}");
    assert_eq!(Sizing::unbounded().of(2..=4), sizing(2, 4));
}

#[test]
fn non_empty_raises_both_ends_to_one() {
    assert_eq!(Sizing::unbounded().of(0).non_empty(), sizing(1, 1));
    assert_eq!(Sizing::unbounded().of(3..=5).non_empty(), sizing(3, 5));
    assert_eq!(Sizing::unbounded().non_empty(), sizing(1, 100));
}

/// A sizing from `least` to `most`, with no average asked for.
fn sizing(least: usize, most: usize) -> Sizing {
    Sizing {
        least,
        most,
        average: None,
    }
}
