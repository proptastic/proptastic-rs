//! [`ByType`], what one draw of `any::<T>()` hands each type it draws: the fields given their own
//! domains, and how deep it is in a type that holds itself. [`Parts`], the types a type holds.

use std::any::TypeId;
use std::cell::{Cell, RefCell};
use std::marker::PhantomData;

use super::{Arbitrary, Overrides};
use crate::domains::{MORE, picked};
use crate::spans::Label;
use crate::{Domain, Source};

/// How many levels deep a type that holds itself is drawn before an enum of it draws only the
/// variants that end it, and a collection of it draws its fewest (Java's `ByType.DEEP`).
pub(crate) const DEEP: usize = 4;

/// One draw by type: what `any::<T>()` hands [`Arbitrary::arbitrary`], to draw each part by its
/// type with [`draw`](Self::draw), so the fields [`with`](super::Any::with) names are reached
/// wherever they are.
pub struct ByType<'a> {
    overrides: &'a Overrides,
    /// The derived types being drawn, outermost first, each with whether it was already being
    /// drawn further out: a way back into itself.
    drawing: RefCell<Vec<(TypeId, bool)>>,
    /// How many ways back into a type the draw is inside.
    deep: Cell<usize>,
}

impl<'a> ByType<'a> {
    pub(crate) fn new(overrides: &'a Overrides) -> Self {
        Self {
            overrides,
            drawing: RefCell::new(Vec::new()),
            deep: Cell::new(0),
        }
    }

    /// A value of `T`, by its type.
    pub fn draw<T: Arbitrary>(&self, source: &mut Source) -> T {
        T::arbitrary(source, self)
    }

    /// A value of `T` in a field's span: a tuple's part, or an enum variant's field.
    #[doc(hidden)]
    pub fn part<T: Arbitrary>(&self, source: &mut Source) -> T {
        source.draw_in(Label::Field, &Drawn::new(self))
    }

    /// `field` of a struct in a field's span: from the domain a `with` gave it, else by its type.
    #[doc(hidden)]
    pub fn field<S: Arbitrary, F: Arbitrary>(
        &self,
        source: &mut Source,
        field: super::Field<S, F>,
    ) -> F {
        let given = self
            .overrides
            .get(&(TypeId::of::<S>(), field.index))
            .and_then(|given| given.downcast_ref::<Box<dyn Domain<F>>>());
        match given {
            Some(domain) => source.draw_in(Label::Field, domain),
            None => self.part(source),
        }
    }

    /// The fields `make` draws, in a record's span.
    #[doc(hidden)]
    pub fn fields<T>(&self, source: &mut Source, make: impl FnOnce(&mut Source) -> T) -> T {
        let record = source.open(Label::Record);
        let value = make(source);
        source.close(record);
        value
    }

    /// A struct `S`, its fields drawn by `make` in a record's span, inside `S`.
    #[doc(hidden)]
    pub fn record<S: Arbitrary>(
        &self,
        source: &mut Source,
        make: impl FnOnce(&mut Source) -> S,
    ) -> S {
        let back = self.enter::<S>();
        let value = self.fields(source, make);
        self.leave(back);
        value
    }

    /// An enum `S`: one of `variants`, as `one_of` picks, by weight, the first the simplest. Past
    /// [`DEEP`] levels inside a type that holds itself, only the variants that hold no type being
    /// drawn are picked.
    #[doc(hidden)]
    pub fn one_of<S: Arbitrary>(&self, source: &mut Source, variants: &[Variant<S>]) -> S {
        let back = self.enter::<S>();
        let deep = self.deep.get() >= DEEP;
        let parts: Vec<Picked<'_, '_, S>> = variants
            .iter()
            .filter(|variant| !deep || !self.reaches_back(variant.holds))
            .map(|variant| Picked {
                variant,
                by_type: self,
            })
            .collect();
        if parts.is_empty() {
            let name = super::short(std::any::type_name::<S>());
            panic!(
                "proptastic: any::<{name}>() can't end a draw, because each variant of {name} \
                 holds a type being drawn: add one that doesn't"
            );
        }
        let domains: Vec<&dyn Domain<S>> =
            parts.iter().map(|part| part as &dyn Domain<S>).collect();
        let value = picked(&domains, source);
        self.leave(back);
        value
    }

    /// A collection of `T`'s chance of one more element: as a list's, unless `T` holds a type
    /// being drawn, when each level deep draws a quarter as many on average, so a tree's expected
    /// size is finite: 7 at the top, then under 2, then under 1.
    pub(crate) fn more<T: Arbitrary>(&self) -> f64 {
        if !self.reaches_back(T::holds) {
            return MORE;
        }
        // At the top, level 0, a quarter to the 0th power: as many as a list's, 7.
        let level = self.deep.get().min(DEEP - 1) as i32;
        let average = MORE / (1.0 - MORE) / 4_f64.powi(level);
        average / (1.0 + average)
    }

    /// Whether an optional `T` is past [`DEEP`] levels and holds a type being drawn: then it's
    /// `None`, so a struct that holds itself through an `Option` ends.
    pub(crate) fn too_deep<T: Arbitrary>(&self) -> bool {
        self.deep.get() >= DEEP && self.reaches_back(T::holds)
    }

    /// Whether what `holds` adds, or `T` itself, reaches a type being drawn.
    fn reaches_back(&self, holds: fn(&mut Parts)) -> bool {
        let mut parts = Parts::default();
        holds(&mut parts);
        let drawing = self.drawing.borrow();
        drawing.iter().any(|(id, _)| parts.reached(*id))
    }

    /// Notes that `S` is being drawn, and whether that is a way back into it.
    fn enter<S: 'static>(&self) -> bool {
        let id = TypeId::of::<S>();
        let mut drawing = self.drawing.borrow_mut();
        let back = drawing.iter().any(|(drawn, _)| *drawn == id);
        drawing.push((id, back));
        if back {
            self.deep.set(self.deep.get() + 1);
        }
        back
    }

    /// Notes that the type [`enter`](Self::enter) noted is drawn.
    fn leave(&self, back: bool) {
        self.drawing.borrow_mut().pop();
        if back {
            self.deep.set(self.deep.get() - 1);
        }
    }
}

/// The types a type holds, at any depth, each once: what [`Arbitrary::holds`] adds to.
#[derive(Debug, Default)]
pub struct Parts {
    reached: Vec<TypeId>,
    /// The variants of the type asked, if it's an enum by its derive.
    pub(crate) cases: usize,
}

impl Parts {
    /// Adds `T`, and the types it holds, unless it's here already.
    pub fn holds<T: Arbitrary>(&mut self) {
        let id = TypeId::of::<T>();
        if !self.reached(id) {
            self.reached.push(id);
            let cases = self.cases;
            T::holds(self);
            self.cases = cases;
        }
    }

    /// Says the type is an enum of `cases` variants: what the derive writes.
    #[doc(hidden)]
    pub fn cases(&mut self, cases: usize) {
        self.cases = cases;
    }

    /// Whether the type `id` is here.
    pub(crate) fn reached(&self, id: TypeId) -> bool {
        self.reached.contains(&id)
    }
}

/// One variant of a derived enum: its weight, the types it holds, and how it's drawn.
#[doc(hidden)]
pub struct Variant<S> {
    weight: u32,
    holds: fn(&mut Parts),
    draw: fn(&mut Source, &ByType<'_>) -> S,
}

impl<S> Variant<S> {
    /// What the derive writes for each variant.
    pub fn new(
        weight: u32,
        holds: fn(&mut Parts),
        draw: fn(&mut Source, &ByType<'_>) -> S,
    ) -> Self {
        Self {
            weight,
            holds,
            draw,
        }
    }
}

/// A variant as a part of a `one_of`.
struct Picked<'v, 'b, S> {
    variant: &'v Variant<S>,
    by_type: &'b ByType<'b>,
}

impl<S> Domain<S> for Picked<'_, '_, S> {
    fn draw(&self, source: &mut Source) -> S {
        (self.variant.draw)(source, self.by_type)
    }

    fn weight(&self) -> u64 {
        u64::from(self.variant.weight)
    }
}

/// `T` by its type, as a domain, for the domains that draw in spans.
pub(crate) struct Drawn<'b, 'a, T> {
    by_type: &'b ByType<'a>,
    of: PhantomData<fn() -> T>,
}

impl<'b, 'a, T> Drawn<'b, 'a, T> {
    pub(crate) fn new(by_type: &'b ByType<'a>) -> Self {
        Self {
            by_type,
            of: PhantomData,
        }
    }
}

impl<T: Arbitrary> Domain<T> for Drawn<'_, '_, T> {
    fn draw(&self, source: &mut Source) -> T {
        self.by_type.draw(source)
    }
}

#[cfg(test)]
mod tests;
