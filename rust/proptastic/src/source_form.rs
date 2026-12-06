//! Values printed as the Rust source that builds them, for the `pin it:`
//! line. `Debug` isn't enough: a `Vec` debugs as `[0, 0]`, not
//! `vec![0, 0]`, and a `String` lacks its `.to_string()`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Debug;

/// A value that can print itself as Rust source. Derive it with
/// `#[derive(SourceForm)]` (or `#[derive(Arbitrary)]`, which derives both),
/// and a struct prints as its literal: `Trade { symbol: "AAPL".to_string(),
/// quantity: 1000, side: Side::Buy }`.
///
/// `impl SourceForm for T {}` says a type has no source form; a failure
/// then pins the seed instead: `pin it: .seed(0x…)`.
pub trait SourceForm: Debug {
    /// The source, or `None` when this value has no source form.
    fn source_form(&self) -> Option<String> {
        None
    }

    /// The parts of a tuple, as `Debug` shows them (`{:#?}` when
    /// `pretty`), so several draws print as `a = 1, b = 2`. `None` for
    /// anything else.
    #[doc(hidden)]
    fn debug_parts(&self, pretty: bool) -> Option<Vec<String>> {
        let _ = pretty;
        None
    }
}

macro_rules! by_debug {
    ($($t:ty),*) => {$(
        impl SourceForm for $t {
            fn source_form(&self) -> Option<String> {
                Some(format!("{self:?}"))
            }
        }
    )*};
}

by_debug!(
    u8,
    u16,
    u32,
    u64,
    u128,
    usize,
    i8,
    i16,
    i32,
    i64,
    i128,
    isize,
    bool,
    char,
    &str,
    ()
);

impl SourceForm for f64 {
    fn source_form(&self) -> Option<String> {
        Some(if self.is_nan() {
            "f64::NAN".into()
        } else if self.is_infinite() {
            if *self > 0.0 {
                "f64::INFINITY"
            } else {
                "f64::NEG_INFINITY"
            }
            .into()
        } else {
            format!("{self:?}")
        })
    }
}

impl SourceForm for String {
    fn source_form(&self) -> Option<String> {
        Some(format!("{self:?}.to_string()"))
    }
}

impl<T: SourceForm> SourceForm for Vec<T> {
    fn source_form(&self) -> Option<String> {
        Some(format!(
            "vec![{}]",
            joined(self.iter().map(T::source_form))?
        ))
    }
}

impl<T: SourceForm> SourceForm for Option<T> {
    fn source_form(&self) -> Option<String> {
        match self {
            Some(x) => Some(format!("Some({})", x.source_form()?)),
            None => Some("None".into()),
        }
    }
}

impl<T: SourceForm + ?Sized> SourceForm for Box<T> {
    fn source_form(&self) -> Option<String> {
        Some(format!("Box::new({})", (**self).source_form()?))
    }
}

impl<T: SourceForm> SourceForm for BTreeSet<T> {
    fn source_form(&self) -> Option<String> {
        if self.is_empty() {
            return Some("BTreeSet::new()".into());
        }
        let items = joined(self.iter().map(T::source_form))?;
        Some(format!("BTreeSet::from([{items}])"))
    }
}

impl<K: SourceForm, V: SourceForm> SourceForm for BTreeMap<K, V> {
    fn source_form(&self) -> Option<String> {
        if self.is_empty() {
            return Some("BTreeMap::new()".into());
        }
        let entries = self
            .iter()
            .map(|(k, v)| Some(format!("({}, {})", k.source_form()?, v.source_form()?)));
        Some(format!("BTreeMap::from([{}])", joined(entries)?))
    }
}

/// Joins the parts, or `None` if any part has no source form.
fn joined(parts: impl Iterator<Item = Option<String>>) -> Option<String> {
    Some(parts.collect::<Option<Vec<_>>>()?.join(", "))
}

macro_rules! tuples {
    ($(($($t:ident $i:tt),+)),*) => {$(
        impl<$($t: SourceForm),+> SourceForm for ($($t,)+) {
            fn source_form(&self) -> Option<String> {
                let parts = [$(self.$i.source_form()?),+];
                Some(if parts.len() == 1 {
                    format!("({},)", parts[0])
                } else {
                    format!("({})", parts.join(", "))
                })
            }

            fn debug_parts(&self, pretty: bool) -> Option<Vec<String>> {
                Some(if pretty {
                    vec![$(format!("{:#?}", self.$i)),+]
                } else {
                    vec![$(format!("{:?}", self.$i)),+]
                })
            }
        }
    )*};
}

tuples!(
    (A 0),
    (A 0, B 1),
    (A 0, B 1, C 2),
    (A 0, B 1, C 2, E 3),
    (A 0, B 1, C 2, E 3, F 4),
    (A 0, B 1, C 2, E 3, F 4, G 5)
);

#[cfg(test)]
mod tests {
    use super::*;

    fn code(value: impl SourceForm) -> String {
        value.source_form().expect("a source form")
    }

    #[test]
    fn values_print_as_the_source_that_builds_them() {
        assert_eq!(code(vec![0, 0]), "vec![0, 0]");
        assert_eq!(code("a\"b".to_string()), r#""a\"b".to_string()"#);
        assert_eq!(code("AAPL"), r#""AAPL""#);
        assert_eq!(code((0, -1)), "(0, -1)");
        assert_eq!(code((7,)), "(7,)");
        assert_eq!(code(Some('x')), "Some('x')");
        assert_eq!(code(None::<u8>), "None");
        assert_eq!(code(1.0f64), "1.0");
        assert_eq!(code(f64::NAN), "f64::NAN");
        assert_eq!(code(BTreeSet::from([2, 1])), "BTreeSet::from([1, 2])");
        assert_eq!(code(BTreeSet::<u8>::new()), "BTreeSet::new()");
        assert_eq!(
            code(BTreeMap::from([(1, true)])),
            "BTreeMap::from([(1, true)])"
        );
    }

    #[test]
    fn one_part_with_no_source_form_leaves_the_whole_without() {
        #[derive(Debug)]
        struct Opaque;
        impl SourceForm for Opaque {}
        assert_eq!(vec![Opaque].source_form(), None);
        assert_eq!((1, Opaque).source_form(), None);
        assert_eq!(Vec::<Opaque>::new().source_form(), Some("vec![]".into()));
    }

    #[test]
    fn tuples_split_into_debug_parts() {
        assert_eq!(
            (1, "x".to_string()).debug_parts(false),
            Some(vec!["1".into(), "\"x\"".into()])
        );
        assert_eq!(vec![1].debug_parts(false), None);
    }
}
