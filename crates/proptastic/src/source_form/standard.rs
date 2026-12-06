//! The source forms of the standard types `any::<T>()` draws that have no word of their own: `Rc`
//! and `Arc`, a `Result`, an array, and the `NonZero` integers; and the `IpAddr` that
//! `internet::ip_addresses()` draws.

use std::net::IpAddr;
use std::num::{
    NonZeroI8, NonZeroI16, NonZeroI32, NonZeroI64, NonZeroI128, NonZeroIsize, NonZeroU8,
    NonZeroU16, NonZeroU32, NonZeroU64, NonZeroU128, NonZeroUsize,
};
use std::rc::Rc;
use std::sync::Arc;

use super::{Plain, SourceForm};
use crate::form::Form;

/// Each pointer as `Rc::new(…)`, shown as the value it points to.
macro_rules! pointers {
    ($($pointer:ident),*) => {$(
        impl<T: SourceForm> SourceForm for $pointer<T> {
            fn source_form(&self) -> Option<Form> {
                let inner = (**self).pinned()?;
                Some(Form::call(concat!(stringify!($pointer), "::new("), vec![inner], ")"))
            }

            fn shown(&self) -> Form {
                (**self).shown()
            }

            fn unnamed(&self, shapes: &mut Vec<String>) {
                (**self).unnamed(shapes);
            }

            fn plain(&self) -> Option<Plain> {
                (**self).plain()
            }
        }
    )*};
}

pointers!(Rc, Arc);

/// `Ok(…)` or `Err(…)`, the same both ways.
impl<T: SourceForm, E: SourceForm> SourceForm for Result<T, E> {
    fn source_form(&self) -> Option<Form> {
        Some(match self {
            Ok(value) => Form::call("Ok(", vec![value.pinned()?], ")"),
            Err(error) => Form::call("Err(", vec![error.pinned()?], ")"),
        })
    }

    fn shown(&self) -> Form {
        match self {
            Ok(value) => Form::call("Ok(", vec![value.shown()], ")"),
            Err(error) => Form::call("Err(", vec![error.shown()], ")"),
        }
    }

    fn unnamed(&self, shapes: &mut Vec<String>) {
        match self {
            Ok(value) => value.unnamed(shapes),
            Err(error) => error.unnamed(shapes),
        }
    }
}

/// `[1_u8, 2_u8]`, shown `[1, 2]`.
impl<T: SourceForm, const N: usize> SourceForm for [T; N] {
    fn source_form(&self) -> Option<Form> {
        let items = self.iter().map(T::pinned).collect::<Option<_>>()?;
        Some(Form::call("[", items, "]"))
    }

    fn shown(&self) -> Form {
        Form::call("[", self.iter().map(T::shown).collect(), "]")
    }

    fn unnamed(&self, shapes: &mut Vec<String>) {
        self.iter().for_each(|item| item.unnamed(shapes));
    }
}

/// Each `NonZero` integer as `NonZeroU32::new(5_u32).unwrap()`, shown as its number.
macro_rules! non_zero {
    ($($non_zero:ident),*) => {$(
        impl SourceForm for $non_zero {
            fn source_form(&self) -> Option<Form> {
                let number = self.get().source_form()?;
                Some(Form::call(concat!(stringify!($non_zero), "::new("), vec![number], ").unwrap()"))
            }

            fn shown(&self) -> Form {
                self.get().shown()
            }

            fn plain(&self) -> Option<Plain> {
                self.get().plain()
            }
        }
    )*};
}

non_zero!(
    NonZeroI8,
    NonZeroI16,
    NonZeroI32,
    NonZeroI64,
    NonZeroI128,
    NonZeroIsize,
    NonZeroU8,
    NonZeroU16,
    NonZeroU32,
    NonZeroU64,
    NonZeroU128,
    NonZeroUsize
);

/// `"127.0.0.1".parse::<IpAddr>().unwrap()`, shown as written, `127.0.0.1`: std has no literal
/// for an address, and its text reads as the failure shows it.
impl SourceForm for IpAddr {
    fn source_form(&self) -> Option<Form> {
        Some(Form::text(format!("\"{self}\".parse::<IpAddr>().unwrap()")))
    }

    fn shown(&self) -> Form {
        Form::text(self.to_string())
    }
}

#[cfg(test)]
mod tests;
