use super::*;
use crate::steps::{Pins, named_said};

#[test]
fn a_step_s_last_is_its_action_and_its_arguments_as_tla_values() {
    let plain = named_said("reserve", &3_u8, Pins::default());
    assert_eq!(
        last_of(&Step::of(&[plain])),
        Value::Seq(vec![
            Value::Text("Reserve".into()),
            Value::Number("3".into())
        ])
    );
    let unplain = Step {
        action: "Reserve".into(),
        shown: vec!["Order { id: 3 }".into()],
        plain: None,
    };
    assert_eq!(
        last_of(&unplain),
        Value::Seq(vec![
            Value::Text("Reserve".into()),
            Value::Other("Order { id: 3 }".into())
        ])
    );
}

#[test]
fn a_value_is_beyond_tlc_where_a_number_or_a_key_of_digits_is_past_32_bits() {
    let number = |digits: &str| Value::Number(digits.into());
    let keyed = |key: &str, value: Value| Value::map([(key.to_string(), value)]);
    assert!(!beyond(&number("2147483647")));
    assert!(!beyond(&number("-2147483648")));
    assert!(beyond(&number("2147483648")));
    assert!(beyond(&number("-2147483649")));
    assert!(beyond(&Value::Seq(vec![number("1"), number("4294967296")])));
    assert!(beyond(&Value::Set(vec![number("4294967296")])));
    assert!(!beyond(&Value::Set(vec![number("1")])));
    assert!(beyond(&keyed("4294967296", number("1"))));
    assert!(beyond(&keyed("1", number("4294967296"))));
    assert!(!beyond(&keyed("-12", number("1"))));
    let pair = Value::map([
        ("1".to_string(), number("1")),
        ("2".to_string(), number("4294967296")),
    ]);
    assert!(beyond(&pair));
    assert!(!beyond(&keyed("x99999999999", Value::Bool(true))));
    assert!(!beyond(&Value::Text("99999999999".into())));
    assert!(!beyond(&Value::Other("99999999999".into())));
    assert!(whole("-12"));
    assert!(whole("12"));
    assert!(!whole("-"));
    assert!(!whole(""));
    assert!(!whole("1a"));
    assert!(!whole("--1"));
}

/// The tests that drive runs: a failure they reach may say more by TLC once shown, so they're the
/// end-to-end tier's, though only those that give TLC start it.
mod e2e;
