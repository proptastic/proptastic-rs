//! The values a domain said how to write, `.written_as(…)` (decision 95): noted as they're drawn
//! for a failure's pin line, and found again wherever the value ends up, in a list or a struct
//! another domain builds, or returned unchanged by `.map`.
//!
//! Rust's values move, so it can't follow one by its address as Java follows it by identity: it
//! follows it by its type and by its `Debug`, the two things a value carries wherever it goes,
//! and the two a value of any type has, so a value of another crate's type is followed too
//! (decision 127). A value `.map` makes anew is another value, shown otherwise, so it has no form.

use std::any::type_name;
use std::cell::RefCell;
use std::fmt::Debug;

use crate::attempt::caught;
use crate::checker::Scope;
use crate::form::Form;

/// A value noted while writing: its type's name, its `Debug`, and its source, none when the
/// domain's form panicked.
struct Noted {
    kind: &'static str,
    debug: String,
    source: Option<Form>,
}

thread_local! {
    /// The values noted since writing began on this thread, or none when it isn't writing: only
    /// a failure's pin line is, so a passing try never asks a form.
    static NOTED: RefCell<Option<Vec<Noted>>> = const { RefCell::new(None) };
}

/// Runs `run` writing: each value a domain with `.written_as(…)` draws in it is noted with its
/// source, which the values it shows find again. What was noted before is back after, even when
/// `run` panics.
pub(crate) fn writing<R>(run: impl FnOnce() -> R) -> R {
    struct Restore(Option<Vec<Noted>>);

    impl Drop for Restore {
        fn drop(&mut self) {
            let outer = self.0.take();
            NOTED.with(|noted| *noted.borrow_mut() = outer);
        }
    }

    let _restore = Restore(NOTED.with(|noted| noted.borrow_mut().replace(Vec::new())));
    run()
}

/// A pin line being written, as [`writing`] writes it, for a part of the run that waits: a
/// [`Scope`] the run enters around it, noting each value from nothing.
pub(crate) struct Writing(Option<Vec<Noted>>);

impl Writing {
    pub(crate) fn new() -> Self {
        Self(Some(Vec::new()))
    }
}

impl Scope for Writing {
    fn swap(&mut self) {
        NOTED.with(|noted| std::mem::swap(&mut *noted.borrow_mut(), &mut self.0));
    }
}

/// Whether a pin line is being written on this thread.
pub(crate) fn is_writing() -> bool {
    NOTED.with(|noted| noted.borrow().is_some())
}

/// `value` as `form` writes it: none when `form` panics.
pub(crate) fn formed<T>(value: &T, form: &impl Fn(&T) -> String) -> Option<Form> {
    caught(|| form(value)).ok().map(Form::text)
}

/// Notes `value` as `form` writes it, when writing; a `form` that panics leaves it with no source.
pub(crate) fn note<T: Debug>(value: &T, form: &impl Fn(&T) -> String) {
    if !is_writing() {
        return;
    }
    let noted = Noted {
        kind: type_name::<T>(),
        debug: format!("{value:?}"),
        source: formed(value, form),
    };
    NOTED.with(|all| all.borrow_mut().as_mut().map(|all| all.push(noted)));
}

/// The source noted for a value of the type `kind` whose `Debug` `debug` gives, the first noted
/// when several are: `Some(None)` when its form panicked, and none when no value like it was
/// noted.
pub(crate) fn noted(kind: &str, debug: impl FnOnce() -> String) -> Option<Option<Form>> {
    NOTED.with(|noted| {
        let noted = noted.borrow();
        let of_kind: Vec<&Noted> = noted.iter().flatten().filter(|n| n.kind == kind).collect();
        if of_kind.is_empty() {
            return None;
        }
        let debug = debug();
        let found = of_kind.into_iter().find(|n| n.debug == debug)?;
        Some(found.source.clone())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cents(amount: &u32) -> String {
        format!("Cents::of({amount})")
    }

    #[test]
    fn a_value_is_noted_only_while_writing() {
        note(&7_u32, &cents);
        assert_eq!(writing(|| noted("u32", || "7".to_string())), None);
        let found = writing(|| {
            note(&7_u32, &cents);
            noted(type_name::<u32>(), || "7".to_string())
        });
        assert_eq!(found, Some(Some(Form::text("Cents::of(7)"))));
        assert_eq!(noted(type_name::<u32>(), || "7".to_string()), None);
    }

    #[test]
    fn a_value_is_found_by_its_type_and_its_debug() {
        writing(|| {
            note(&7_u32, &cents);
            note(&8_u32, &|_: &u32| "first".to_string());
            note(&8_u32, &|_: &u32| "second".to_string());
            assert_eq!(noted(type_name::<u64>(), || "7".to_string()), None);
            assert_eq!(noted(type_name::<u32>(), || "9".to_string()), None);
            let eight = noted(type_name::<u32>(), || "8".to_string());
            assert_eq!(eight, Some(Some(Form::text("first"))));
        });
    }

    #[test]
    fn a_value_is_shown_only_when_one_of_its_type_was_noted() {
        writing(|| {
            note(&7_u32, &cents);
            let unshown = || -> String { panic!("shown with none of its type noted") };
            assert_eq!(noted(type_name::<u64>(), unshown), None);
        });
    }

    #[test]
    fn a_form_that_panics_leaves_no_source() {
        let found = writing(|| {
            note(&7_u32, &|_: &u32| -> String { panic!("can't write it") });
            noted(type_name::<u32>(), || "7".to_string())
        });
        assert_eq!(found, Some(None));
    }

    /// Writes, notes 8 and panics.
    fn noting_eight_then_panicking() {
        writing(|| {
            note(&8_u32, &cents);
            panic!("inside");
        });
    }

    #[test]
    fn writing_inside_writing_leaves_the_outer_notes_as_they_were() {
        writing(|| {
            note(&7_u32, &cents);
            assert!(std::panic::catch_unwind(noting_eight_then_panicking).is_err());
            assert!(noted(type_name::<u32>(), || "7".to_string()).is_some());
            assert_eq!(noted(type_name::<u32>(), || "8".to_string()), None);
        });
    }
}
