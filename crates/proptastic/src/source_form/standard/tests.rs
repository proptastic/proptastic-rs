use std::net::IpAddr;
use std::num::{NonZeroI32, NonZeroU8, NonZeroU64};
use std::rc::Rc;
use std::sync::Arc;

use crate::SourceForm;

/// A tuple struct, whose source doesn't name its fields.
#[derive(Debug, SourceForm)]
struct Point(i64, i64);

/// A value with no source form.
#[derive(Debug)]
struct Opaque;

impl SourceForm for Opaque {}

/// The value's source on one line, and as people are shown it.
fn written(value: &impl SourceForm) -> (Option<String>, String) {
    (
        value.source_form().map(|form| form.flat()),
        value.shown().flat(),
    )
}

/// The shapes `value` names whose fields aren't.
fn unnamed(value: &impl SourceForm) -> Vec<String> {
    let mut shapes = Vec::new();
    value.unnamed(&mut shapes);
    shapes
}

#[test]
fn a_pointer_is_written_as_its_constructor_and_shown_as_its_value() {
    assert_eq!(
        written(&Rc::new(5_u8)),
        (Some("Rc::new(5_u8)".into()), "5".into())
    );
    assert_eq!(
        written(&Arc::new(-1_i8)),
        (Some("Arc::new(-1_i8)".into()), "-1".into())
    );
    assert_eq!(written(&Rc::new(Opaque)).0, None);
    assert_eq!(unnamed(&Arc::new(Point(1, 2))), ["Point(i64, i64)"]);
}

#[test]
fn a_result_is_written_as_its_variant() {
    let ok: Result<u8, bool> = Ok(5);
    let err: Result<u8, bool> = Err(true);
    assert_eq!(written(&ok), (Some("Ok(5_u8)".into()), "Ok(5)".into()));
    assert_eq!(
        written(&err),
        (Some("Err(true)".into()), "Err(true)".into())
    );
    let opaque: Result<Opaque, Opaque> = Err(Opaque);
    assert_eq!(written(&opaque).0, None);
    assert_eq!(written(&Ok::<Opaque, u8>(Opaque)).0, None);
    let points: Result<Point, Point> = Ok(Point(1, 2));
    assert_eq!(unnamed(&points), ["Point(i64, i64)"]);
    let points: Result<u8, Point> = Err(Point(1, 2));
    assert_eq!(unnamed(&points), ["Point(i64, i64)"]);
}

#[test]
fn an_array_is_written_as_its_literal() {
    assert_eq!(
        written(&[1_u8, 2]),
        (Some("[1_u8, 2_u8]".into()), "[1, 2]".into())
    );
    let empty: [u8; 0] = [];
    assert_eq!(written(&empty), (Some("[]".into()), "[]".into()));
    assert_eq!(written(&[Opaque]).0, None);
    assert_eq!(unnamed(&[Point(1, 2)]), ["Point(i64, i64)"]);
}

#[test]
fn a_non_zero_integer_is_written_as_its_constructor() {
    let five = NonZeroU8::new(5).unwrap();
    assert_eq!(
        written(&five),
        (Some("NonZeroU8::new(5_u8).unwrap()".into()), "5".into())
    );
    let least = NonZeroI32::new(i32::MIN).unwrap();
    assert_eq!(
        written(&least),
        (
            Some("NonZeroI32::new(i32::MIN).unwrap()".into()),
            "i32::MIN".into()
        )
    );
}

#[test]
fn a_non_zero_number_at_its_bound_is_named_by_it() {
    let most = NonZeroU64::new(u64::MAX).unwrap();
    assert_eq!(
        written(&most),
        (
            Some("NonZeroU64::new(u64::MAX).unwrap()".into()),
            "u64::MAX".into()
        )
    );
}

#[test]
fn an_ip_address_is_written_as_its_text_parsed() {
    let loopback: IpAddr = "127.0.0.1".parse().unwrap();
    assert_eq!(
        written(&loopback),
        (
            Some("\"127.0.0.1\".parse::<IpAddr>().unwrap()".into()),
            "127.0.0.1".into()
        )
    );
    let mapped: IpAddr = "::ffff:127.0.0.1".parse().unwrap();
    assert_eq!(
        written(&mapped),
        (
            Some("\"::ffff:127.0.0.1\".parse::<IpAddr>().unwrap()".into()),
            "::ffff:127.0.0.1".into()
        )
    );
}
