use jiff::tz::Offset;

use super::*;
use crate::any;
use crate::domains::replayed;

/// What Java's `offsets()` draws from each text's choices, printed by Java's edition, in seconds
/// east of UTC: whether it's an edge, then which, or its minutes from UTC.
#[test]
fn an_offset_draws_from_its_choices_as_java_s_edition_does() {
    let goldens = [
        ("", 0),
        ("0 1", 60),
        ("0 2", -60),
        ("0 1080", -9 * 3_600),
        ("0 2160", -18 * 3_600),
        ("1 0", 0),
        ("1 1", -(3 * 3_600 + 30 * 60)),
        ("1 2", 5 * 3_600 + 30 * 60),
        ("1 9", -18 * 3_600),
        ("0 18446744073709551615", -18 * 3_600),
    ];
    for (choices, seconds) in goldens {
        let drawn: Offset = replayed(offsets(), choices).0;
        assert_eq!(drawn.seconds(), seconds, "{choices}");
        assert_eq!(replayed(any::<Offset>(), choices).0, drawn);
    }
    assert_eq!(
        offsets::<Offset>().plain_choices(&Offset::constant(-9)),
        Some(vec![0, 1_080])
    );
}

/// An offset is pinned as source that compiles and makes it again, and shown as jiff writes it.
#[test]
fn an_offset_is_pinned_as_the_constant_or_the_seconds_that_make_it() {
    let pinned = [
        (Offset::constant(5), "Offset::constant(5)"),
        (Offset::constant(-12), "Offset::constant(-12)"),
        (
            Offset::from_seconds(19_800).unwrap(),
            "Offset::from_seconds(19800).unwrap()",
        ),
        (
            Offset::from_seconds(-12_600).unwrap(),
            "Offset::from_seconds(-12600).unwrap()",
        ),
    ];
    for (offset, form) in pinned {
        assert_eq!(offsets().source(&offset).unwrap().flat(), form);
    }
    assert_eq!(
        offsets()
            .shown(&Offset::from_seconds(19_800).unwrap())
            .flat(),
        "+05:30"
    );
}
