//! A property over values only their domain can write, as another crate's type is (decision 127):
//! its `.check(…)` shows and pins each input as the domain writes it ([`Writes`]).

use std::fmt::Debug;

use super::{Chain, checked};
use crate::Writes;
use crate::attempt::CheckResult;
use crate::checker::Asynchronous;
use crate::report::{ByDomain, ByLaws};
use crate::search::armed::Armed;
use crate::settings::Settings;

// These are the property's `Chain`'s, which it reaches by `Deref`, so that method lookup, which
// tries the property's own first, finds the `.check(…)` of a property over `SourceForm` values
// before this wherever that applies, and a value that is one is written by its type, as before.
// A property kept in a variable to run later is `let mut`.
impl<T: Debug, D: Writes<T>> Chain<T, D> {
    /// Runs the property now, as [`check`](super::Property::check) runs one over values that are
    /// [`SourceForm`](trait@crate::SourceForm)s, a failure showing and pinning its input as the
    /// domain writes it: a value of another crate's type, `.written_as(…)`, or a list or tuple of
    /// them.
    #[track_caller]
    pub fn check<R: CheckResult>(&mut self, check: impl FnMut(T) -> R) {
        self.one_value(".check(…)");
        let settings = Settings::from_env().map_err(|refused| self.reseeded(refused));
        if let Err(failure) = self.run_written(settings, check) {
            panic!("{failure}");
        }
    }

    /// Runs the property as [`check_async`](super::Property::check_async) does, a failure
    /// showing and pinning its input as the domain writes it.
    #[track_caller]
    pub fn check_async<R: CheckResult>(
        &mut self,
        check: impl AsyncFnMut(T) -> R,
    ) -> impl Future<Output = ()> {
        self.one_value(".check_async(…)");
        let settings = Settings::from_env().map_err(|refused| self.reseeded(refused));
        let begun = self.begun(settings);
        let check = Asynchronous::new(check);
        checked(self.running::<ByDomain>(begun, Armed::taken, check, None))
    }

    /// The property run under `settings`, writing its input as its domain does: what it failed
    /// with, if it did.
    pub(crate) fn run_written<R: CheckResult>(
        &mut self,
        settings: Result<Settings, String>,
        check: impl FnMut(T) -> R,
    ) -> Result<(), String> {
        self.ran_through::<ByDomain, R>(settings, Armed::taken, check, None)
            .map(|_| ())
    }

    /// The property run under `settings`, a law's three values each written as its domain
    /// writes it and pinned as one three-value example: what it failed with, if it did.
    pub(crate) fn ran_laws<R: CheckResult>(
        &mut self,
        settings: Result<Settings, String>,
        check: impl FnMut(T) -> R,
    ) -> Result<(), String> {
        self.ran_through::<ByLaws, R>(settings, Armed::taken, check, None)
            .map(|_| ())
    }
}
