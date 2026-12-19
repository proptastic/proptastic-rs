//! The source form of `num_bigint::BigInt`, which `big_integers()` draws, behind the `num-bigint`
//! feature.

use num_bigint::BigInt;

use super::SourceForm;
use crate::form::Form;

/// The shortest source that builds it and compiles at any size: `BigInt::from(5)`, an `i32`'s
/// literal; `BigInt::from(5_000_000_000_i128)` past it, and `BigInt::from(i128::MIN)` at `i128`'s
/// least, as its own literal names it; and `"…".parse::<BigInt>().unwrap()` past `i128`. Shown
/// as written, `5`.
impl SourceForm for BigInt {
    fn source_form(&self) -> Option<Form> {
        Some(Form::text(if let Ok(small) = i32::try_from(self) {
            format!("BigInt::from({small})")
        } else if let Ok(wide) = i128::try_from(self) {
            // in decimal, as a big integer is never named by a bound nor in hex (decision 188)
            if wide == i128::MIN {
                "BigInt::from(i128::MIN)".to_string()
            } else {
                format!("BigInt::from({wide}_i128)")
            }
        } else {
            format!("\"{self}\".parse::<BigInt>().unwrap()")
        }))
    }

    fn shown(&self) -> Form {
        Form::text(self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn written(number: BigInt) -> (String, String) {
        (number.source_form().unwrap().flat(), number.shown().flat())
    }

    #[test]
    fn a_big_integer_is_written_by_the_smallest_type_it_fits() {
        assert_eq!(
            written(BigInt::from(-5)),
            ("BigInt::from(-5)".into(), "-5".into())
        );
        assert_eq!(
            written(BigInt::from(i32::MIN)),
            ("BigInt::from(-2147483648)".into(), "-2147483648".into())
        );
        assert_eq!(
            written(BigInt::from(1_i64 << 31)),
            ("BigInt::from(2147483648_i128)".into(), "2147483648".into())
        );
        assert_eq!(
            written(BigInt::from(i128::MIN)).0,
            "BigInt::from(i128::MIN)"
        );
        assert_eq!(
            written(BigInt::from(i128::MAX) + 1),
            (
                "\"170141183460469231731687303715884105728\".parse::<BigInt>().unwrap()".into(),
                "170141183460469231731687303715884105728".into()
            )
        );
    }
}
