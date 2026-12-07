use super::*;

/// Whether a range holds an `i8`, as `integers::<i8>()` bounds it.
fn holds_i8(range: &WrittenRange<i8>) -> bool {
    range.holds(i8::MIN, i8::MAX, |end| end.checked_sub(1))
}

/// The error for `range`, if it holds no `i8`.
fn refused(range: impl Into<WrittenRange<i8>>) -> Option<String> {
    let range = range.into();
    range
        .refusal(holds_i8, "i8")
        .map(|refusal| refusal.of_domain(&range))
}

impl<T: Copy> From<RangeInclusive<T>> for WrittenRange<T> {
    fn from(range: RangeInclusive<T>) -> Self {
        Self::from(&range)
    }
}

impl<T: Copy> From<Range<T>> for WrittenRange<T> {
    fn from(range: Range<T>) -> Self {
        Self::from(&range)
    }
}

impl<T: Copy> From<RangeFrom<T>> for WrittenRange<T> {
    fn from(range: RangeFrom<T>) -> Self {
        Self::from(&range)
    }
}

impl<T: Copy> From<RangeTo<T>> for WrittenRange<T> {
    fn from(range: RangeTo<T>) -> Self {
        Self::from(&range)
    }
}

impl<T: Copy> From<RangeToInclusive<T>> for WrittenRange<T> {
    fn from(range: RangeToInclusive<T>) -> Self {
        Self::from(&range)
    }
}

#[test]
#[expect(
    clippy::reversed_empty_ranges,
    reason = "a backward range is said as written"
)]
fn each_form_is_said_as_written() {
    assert_eq!(WrittenRange::from(10..=1).to_string(), "10..=1");
    assert_eq!(WrittenRange::from(10..1).to_string(), "10..1");
    assert_eq!(WrittenRange::from(2..).to_string(), "2..");
    assert_eq!(WrittenRange::from(..8).to_string(), "..8");
    assert_eq!(WrittenRange::from(..=8).to_string(), "..=8");
    assert_eq!(WrittenRange::from(1.0..=2.5).to_string(), "1.0..=2.5");
}

#[test]
fn a_range_with_values_is_not_refused() {
    assert_eq!(refused(1..=10), None);
    assert_eq!(refused(1..=1), None);
    assert_eq!(refused(1..2), None);
    assert_eq!(refused(i8::MAX..), None);
    assert_eq!(refused(..=i8::MIN), None);
    assert_eq!(refused(..-127), None);
}

#[test]
#[expect(
    clippy::reversed_empty_ranges,
    reason = "an empty range is what's refused"
)]
fn a_backward_range_is_offered_its_ends_swapped() {
    assert_eq!(
        refused(10..=1).unwrap(),
        "proptastic: 10..=1 has no values, because 10 is above 1.\nSwap the bounds, or drop \
         one:\n  1..=10"
    );
    assert_eq!(
        refused(10..1).unwrap(),
        "proptastic: 10..1 has no values, because 10 is above 1.\nSwap the bounds, or drop \
         one:\n  1..10"
    );
}

#[test]
fn a_range_that_stops_where_it_starts_is_offered_its_end() {
    assert_eq!(
        refused(5..5).unwrap(),
        "proptastic: 5..5 has no values, because it stops before 5, where it starts.\nTake its \
         end in:\n  5..=5"
    );
    assert_eq!(
        refused(..i8::MIN).unwrap(),
        "proptastic: ..-128 has no values, because no i8 is below -128.\nTake its end in:\n  \
         ..=-128"
    );
}

#[test]
fn a_range_nothing_near_mends_is_refused_without_a_fix() {
    let holds_finite =
        |range: &WrittenRange<f64>| range.holds(-f64::MAX, f64::MAX, |end| Some(end - 1.0));
    let nan = WrittenRange::from(f64::NAN..=1.0);
    let refusal = nan.refusal(holds_finite, "f64").unwrap();
    assert_eq!(
        refusal.of_domain(&nan),
        "proptastic: NaN..=1.0 has no values, because no f64 is between its bounds."
    );
    let past = WrittenRange::from(..f64::NEG_INFINITY);
    let refusal = past.refusal(holds_finite, "f64").unwrap();
    assert_eq!(refusal.fix, None);
    assert_eq!(refusal.reason, "no f64 is between its bounds");
}
