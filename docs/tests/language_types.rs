//! Types only some languages have: Rust draws each width itself, so the page's Java cases are a
//! line each here, and a counter kept in signed bits still has its bug.

mod support;

use proptastic::{Domain, any, for_all, integers};
use support::Failing;

// snippet: unsigned-64
/// Every unsigned 64-bit value, drawn as itself.
fn unsigned64() -> impl Domain<u64> {
    integers::<u64>()
}
// end snippet

// snippet: signed-compare
/// Whether counter `a` is past `b`, both unsigned, kept in `i64`s.
fn is_past(a: i64, b: i64) -> bool {
    a > b
}
// end snippet

/// The bits of `counter`, as code that keeps it in an `i64` holds them.
fn bits(counter: u64) -> i64 {
    i64::from_ne_bytes(counter.to_ne_bytes())
}

#[ignore = "fails on purpose: the page shows its failure"]
// snippet: unsigned-past
#[test]
#[proptastic::property]
fn a_larger_counter_is_past() {
    for_all((unsigned64(), unsigned64())).check(|(later, earlier)| {
        let past = is_past(bits(later), bits(earlier));
        assert_eq!(past, later > earlier);
    });
}
// end snippet

// snippet: byte-recipe
fn flags() -> impl Domain<i8> {
    integers::<i8>()
}
// end snippet

// snippet: result
fn results() -> impl Domain<Result<i32, String>> {
    any::<Result<i32, String>>()
}
// end snippet

/// The recipes draw what the page says: every `i8`, and both sides of a result.
#[test]
#[proptastic::property]
fn the_recipes_draw_what_the_page_says() {
    for_all((flags(), results())).check(|(flag, result)| {
        assert!((i8::MIN..=i8::MAX).contains(&flag));
        let _ = result.map_or_else(
            |message| message.len(),
            |value| value.unsigned_abs() as usize,
        );
    });
}

#[test]
fn the_failure_is_the_pages() {
    support::failures(
        "language-types",
        &[Failing {
            name: "unsigned-past",
            test: "a_larger_counter_is_past",
            seed: "0x5eed",
            under: &[],
        }],
    );
}
