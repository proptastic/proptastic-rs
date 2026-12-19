//! `offsets::<T>()`, fixed offsets from UTC (decision 81, E24): each crate's offset type drawn as
//! whole minutes from -18:00 to +18:00, the type only a conversion from seconds east of UTC. With
//! the `jiff` feature, `jiff::tz::Offset`.

use std::fmt::Debug;

use crate::calendar;
use crate::source_form::SourceForm;
use crate::source_form::by_domain::writes_by_type;
use crate::{Domain, Source, Writes};

/// A type of fixed offset from UTC `offsets::<T>()` draws: with the `jiff` feature,
/// `jiff::tz::Offset`. Sealed: proptastic draws its own.
pub trait Offset: Copy + Debug + PartialEq + 'static + sealed::East {}

pub(crate) mod sealed {
    /// An offset by its seconds east of UTC.
    pub trait East: Sized {
        fn seconds_east(self) -> i32;
        /// The offset `seconds` east of UTC, within 18 hours either way.
        fn of_seconds_east(seconds: i32) -> Self;
    }
}

/// Fixed offsets from UTC of type `T`, in whole minutes from -18:00 to +18:00, the ones every
/// edition holds; about one try in five an edge, UTC, +05:30, +05:45, -03:30, -09:30, +12:45,
/// +14:00, -12:00, +18:00 or -18:00, nearest UTC first. A counterexample shrinks toward UTC.
///
/// # Examples
///
/// ```
/// # #[cfg(feature = "jiff")] {
/// use jiff::tz::Offset;
/// use proptastic::{for_all, offsets};
///
/// for_all(offsets::<Offset>())
///     .id("an_offset_is_whole_minutes")
///     .check(|offset| assert_eq!(offset.seconds() % 60, 0));
/// # }
/// ```
#[cfg_attr(docsrs, doc(cfg(feature = "jiff")))]
pub fn offsets<T: Offset>() -> Offsets<T> {
    Offsets {
        drawn: calendar::Offsets::new(),
        of: std::marker::PhantomData,
    }
}

/// Fixed offsets from UTC of type `T`: made by [`offsets`].
#[cfg_attr(docsrs, doc(cfg(feature = "jiff")))]
#[derive(Debug, Clone)]
pub struct Offsets<T> {
    drawn: calendar::Offsets,
    of: std::marker::PhantomData<fn() -> T>,
}

impl<T: Offset> Domain<T> for Offsets<T> {
    fn draw(&self, source: &mut Source) -> T {
        T::of_seconds_east(self.drawn.draw(source))
    }

    fn plain_choices(&self, offset: &T) -> Option<Vec<u64>> {
        self.drawn.plain_choices(&offset.seconds_east())
    }
}

impl<T: Offset + SourceForm> Writes<T> for Offsets<T> {
    writes_by_type!(self, T);
}

#[cfg(test)]
mod tests;
