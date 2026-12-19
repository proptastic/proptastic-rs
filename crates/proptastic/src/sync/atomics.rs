//! std's atomics, which steps on threads see: each operation on one is a point first, on a
//! schedule, named by its place, `paused before it stores at counter.rs:12`. Anywhere but on a
//! schedule each is std's, at std's cost.

use std::fmt::{self, Debug};
use std::panic::Location;
use std::sync::atomic::Ordering;

use crate::threads::points;

/// A point before `verb` at the caller's caller.
macro_rules! point {
    ($verb:literal) => {
        points::point_at($verb, Location::caller())
    };
}

/// What every atomic has: `new`, `load`, `store`, `swap`, `compare_exchange` and the rest, each
/// operation a point on a schedule.
macro_rules! atomic {
    ($name:ident, $value:ty) => {
        #[doc = concat!("std's `", stringify!($name), "`, each operation a point on a schedule, named by its place: `paused before it loads at counter.rs:12`.")]
        #[derive(Default)]
        pub struct $name {
            inner: std::sync::atomic::$name,
        }

        impl $name {
            /// One holding `value`.
            pub const fn new(value: $value) -> Self {
                Self {
                    inner: std::sync::atomic::$name::new(value),
                }
            }

            /// What it holds, through the only reference to it.
            pub fn get_mut(&mut self) -> &mut $value {
                self.inner.get_mut()
            }

            /// What it holds.
            pub fn into_inner(self) -> $value {
                self.inner.into_inner()
            }

            /// What it holds: `loads` on a schedule.
            #[track_caller]
            pub fn load(&self, order: Ordering) -> $value {
                point!("loads");
                self.inner.load(order)
            }

            /// Holds `value`: `stores` on a schedule.
            #[track_caller]
            pub fn store(&self, value: $value, order: Ordering) {
                point!("stores");
                self.inner.store(value, order);
            }

            /// Holds `value`, giving what it held: `swaps` on a schedule.
            #[track_caller]
            pub fn swap(&self, value: $value, order: Ordering) -> $value {
                point!("swaps");
                self.inner.swap(value, order)
            }

            /// Holds `new` if it holds `current`: `compares and swaps` on a schedule.
            ///
            /// # Errors
            ///
            /// As std's: when it doesn't hold `current`, with what it holds.
            #[track_caller]
            pub fn compare_exchange(
                &self,
                current: $value,
                new: $value,
                success: Ordering,
                failure: Ordering,
            ) -> Result<$value, $value> {
                point!("compares and swaps");
                self.inner.compare_exchange(current, new, success, failure)
            }

            /// Holds `new` if it holds `current`, perhaps failing when it does, as std's may:
            /// `compares and swaps` on a schedule.
            ///
            /// # Errors
            ///
            /// As std's: when it doesn't hold `current`, or fails spuriously, with what it holds.
            #[track_caller]
            pub fn compare_exchange_weak(
                &self,
                current: $value,
                new: $value,
                success: Ordering,
                failure: Ordering,
            ) -> Result<$value, $value> {
                point!("compares and swaps");
                self.inner
                    .compare_exchange_weak(current, new, success, failure)
            }

            /// Holds what `f` makes of what it holds, trying again while another thread changes
            /// it between: `updates` on a schedule, once.
            ///
            /// # Errors
            ///
            /// As std's: when `f` gives `None`, with what it holds.
            #[track_caller]
            pub fn fetch_update<F>(
                &self,
                set_order: Ordering,
                fetch_order: Ordering,
                mut f: F,
            ) -> Result<$value, $value>
            where
                F: FnMut($value) -> Option<$value>,
            {
                point!("updates");
                // std's own loop, as std's `fetch_update` is deprecated on new toolchains for a
                // `try_update` 1.85 hasn't.
                let mut held = self.inner.load(fetch_order);
                while let Some(next) = f(held) {
                    match self
                        .inner
                        .compare_exchange_weak(held, next, set_order, fetch_order)
                    {
                        Ok(held) => return Ok(held),
                        Err(now) => held = now,
                    }
                }
                Err(held)
            }

            /// `&`s `value` into it, giving what it held: `ands` on a schedule.
            #[track_caller]
            pub fn fetch_and(&self, value: $value, order: Ordering) -> $value {
                point!("ands");
                self.inner.fetch_and(value, order)
            }

            /// `!&`s `value` into it, giving what it held: `nands` on a schedule.
            #[track_caller]
            pub fn fetch_nand(&self, value: $value, order: Ordering) -> $value {
                point!("nands");
                self.inner.fetch_nand(value, order)
            }

            /// `|`s `value` into it, giving what it held: `ors` on a schedule.
            #[track_caller]
            pub fn fetch_or(&self, value: $value, order: Ordering) -> $value {
                point!("ors");
                self.inner.fetch_or(value, order)
            }

            /// `^`s `value` into it, giving what it held: `xors` on a schedule.
            #[track_caller]
            pub fn fetch_xor(&self, value: $value, order: Ordering) -> $value {
                point!("xors");
                self.inner.fetch_xor(value, order)
            }
        }

        impl From<$value> for $name {
            fn from(value: $value) -> Self {
                Self::new(value)
            }
        }

        /// As std's: what it holds.
        impl Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.inner.fmt(f)
            }
        }
    };
}

/// What an atomic whole number has besides: adding, subtracting, the most and the least.
macro_rules! atomic_number {
    ($name:ident, $value:ty) => {
        atomic!($name, $value);

        impl $name {
            /// Adds `value`, wrapping, giving what it held: `adds` on a schedule.
            #[track_caller]
            pub fn fetch_add(&self, value: $value, order: Ordering) -> $value {
                point!("adds");
                self.inner.fetch_add(value, order)
            }

            /// Subtracts `value`, wrapping, giving what it held: `subtracts` on a schedule.
            #[track_caller]
            pub fn fetch_sub(&self, value: $value, order: Ordering) -> $value {
                point!("subtracts");
                self.inner.fetch_sub(value, order)
            }

            /// Holds the greater of `value` and what it held, giving what it held: `takes the
            /// greater` on a schedule.
            #[track_caller]
            pub fn fetch_max(&self, value: $value, order: Ordering) -> $value {
                point!("takes the greater");
                self.inner.fetch_max(value, order)
            }

            /// Holds the lesser of `value` and what it held, giving what it held: `takes the
            /// lesser` on a schedule.
            #[track_caller]
            pub fn fetch_min(&self, value: $value, order: Ordering) -> $value {
                point!("takes the lesser");
                self.inner.fetch_min(value, order)
            }
        }
    };
}

atomic!(AtomicBool, bool);
atomic_number!(AtomicI8, i8);
atomic_number!(AtomicI16, i16);
atomic_number!(AtomicI32, i32);
atomic_number!(AtomicI64, i64);
atomic_number!(AtomicIsize, isize);
atomic_number!(AtomicU8, u8);
atomic_number!(AtomicU16, u16);
atomic_number!(AtomicU32, u32);
atomic_number!(AtomicU64, u64);
atomic_number!(AtomicUsize, usize);

impl AtomicBool {
    /// Holds the opposite of what it held, giving what it held: `flips` on a schedule.
    #[track_caller]
    pub fn fetch_not(&self, order: Ordering) -> bool {
        point!("flips");
        self.inner.fetch_not(order)
    }
}

/// std's `fence`: a point first, on a schedule, `fences at counter.rs:12`.
#[track_caller]
pub fn fence(order: Ordering) {
    point!("fences");
    std::sync::atomic::fence(order);
}

#[cfg(test)]
mod tests;
