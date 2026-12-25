//! `check_eq`, `check_ord` and `check_ord_by`: checks that end a `for_all` chain with a
//! comparison's laws, or equality's and hashing's (decisions 150, 151 and 172). Each try draws three values, `a`, `b` and `c`; `b` is
//! drawn again from `a`'s own choices one try in 4, near them one in 4, and `c` from `b` the same
//! way (decision 171).

use std::cell::RefCell;
use std::cmp::Ordering;
use std::fmt::Debug;
use std::hash::{DefaultHasher, Hash, Hasher};

use proptastic_files::choices::Choice;

use crate::form::Form;
use crate::property::Property;
use crate::settings::Settings;
use crate::source_form::said;
use crate::{Domain, Source, Writes};

/// How often a value is drawn again from the choices of the one before it.
const AGAIN: f64 = 1.0 / 4.0;

/// How often a value is drawn near the one before it, of the draws that aren't again: a quarter
/// of all.
const NEAR: f64 = 1.0 / 3.0;

/// The bound of a near draw's hint, 2^63 - 1: which neighbour a leaf draws, and, by bit 61,
/// whether a leaf is asked for one or a choice is moved.
const HINTS: u64 = i64::MAX as u64;

/// The bit of a hint that, set, moves a choice instead of asking a leaf for its neighbour.
const NUDGE: u32 = 61;

/// The widest power of two a near draw moves a choice by.
const WIDEST: u32 = 62;

/// The names of the three draws, as a failure shows them.
const NAMES: [&str; 3] = ["a", "b", "c"];

// The laws end a `for_all` chain, as `.check(…)` does (decision 172): each try draws `a`, `b`
// and `c` from the chain's domain, under every setting of the chain.
impl<T: Debug, D: Writes<T>> Property<T, D> {
    /// Checks equality's and hashing's laws now, over three values the domain draws, `a`, `b` and
    /// `c`: `for_all(any::<Order>()).check_eq()`, for a type that's `Eq`, `Hash` and `Debug`.
    /// `b` is drawn again from `a`'s choices one try in 4, and near it one in 4, and `c` from `b`
    /// the same way, so equal and nearly equal values meet. Each law fails the property, named in
    /// its message:
    ///
    /// - `reflexive`: a value equals itself;
    /// - `symmetric`: `a == b` exactly when `b == a`;
    /// - `transitive`: `a == b` and `b == c` make `a == c`;
    /// - `hash`: equal values hash the same, each written to a fresh `DefaultHasher::new()`, whose
    ///   keys are fixed, so a `HashMap` finds a key again and a `HashSet` holds no two equal
    ///   values.
    ///
    /// # Examples
    ///
    /// ```
    /// use proptastic::{for_all, strings};
    ///
    /// for_all(strings()).id("strings_hash_as_they_equal").check_eq();
    /// ```
    ///
    /// A failure shrinks the three together, and is pinned as `.example_abc(a, b, c)`.
    #[track_caller]
    pub fn check_eq(self)
    where
        T: Eq + Hash,
    {
        self.three("check_eq()").laws(Equality);
    }

    /// Checks the type's own order's laws now, `Ord::cmp`'s, as
    /// [`check_ord_by`](Self::check_ord_by) checks a comparison's: `for_all(versions()).check_ord()`.
    #[track_caller]
    pub fn check_ord(self)
    where
        T: Ord,
    {
        self.three("check_ord()").laws(Order(T::cmp));
    }

    /// Checks `compare`'s laws now, over three values the domain draws, `a`, `b` and `c`, drawn as
    /// [`check_eq`](Self::check_eq) draws them: `for_all(versions()).check_ord_by(by_priority)`,
    /// for any `Fn(&T, &T) -> Ordering`, as `sort_by` takes. Each law fails the property, named in
    /// its message:
    ///
    /// - `reflexive`: comparing a value with itself gives `Equal`;
    /// - `antisymmetric`: comparing two values either way gives opposite orders, or `Equal` both
    ///   ways;
    /// - `transitive`: `a` before `b` and `b` before `c` puts `a` before `c`, and `a` level with
    ///   `b` puts them the same way from `c`.
    ///
    /// Since Rust 1.81, `sort` and `sort_by` may panic on an order that breaks them. A fourth,
    /// `consistent with equals`, comparing gives `Equal` exactly when `==` says equal, only warns,
    /// on stderr, naming the pair, and the run passes: an order may tell apart less than `==`, but
    /// a `BTreeSet` ordered so keeps only one of two values `==` tells apart.
    ///
    /// # Examples
    ///
    /// ```
    /// use proptastic::{doubles, for_all};
    ///
    /// // `total_cmp` orders NaN and -0.0 as `partial_cmp` can't.
    /// for_all(doubles::<f64>())
    ///     .id("total_cmp_is_a_total_order")
    ///     .check_ord_by(f64::total_cmp);
    /// ```
    ///
    /// The awkward values come from the domain's own edges: NaN and -0.0 from `doubles()`, `1.0`
    /// and `1.00` from `decimals()`. A failure shrinks the three together, and is pinned as
    /// `.example_abc(a, b, c)`.
    #[track_caller]
    pub fn check_ord_by<F>(self, compare: F)
    where
        T: PartialEq,
        F: Fn(&T, &T) -> Ordering,
    {
        self.three("check_ord_by(…)").laws(Order(compare));
    }
}

/// What a set of laws checks of three values.
pub(crate) trait Lawful<T> {
    /// The law `a`, `b` and `c` break, and how, if any.
    fn broken(&self, a: &T, b: &T, c: &T) -> Option<String>;

    /// What to warn of, once a run, where the values break a law that only warns.
    fn warned(&self, a: &T, b: &T, c: &T) -> Option<String> {
        let _ = (a, b, c);
        None
    }
}

impl<T: Debug, D: Writes<T>> Property<(T, T, T), Triples<D>> {
    /// Checks `laws` now: the examples, then the random tries, each three values drawn. A broken
    /// law fails the property, naming the law; a law that only warns is said once, on stderr.
    #[track_caller]
    fn laws<L: Lawful<T>>(self, laws: L) {
        let settings = Settings::from_env().map_err(|refused| self.reseeded(refused));
        let (ended, warning) = self.run_laws(settings, &laws);
        if let Some(warning) = warning {
            eprintln!("{warning}");
        }
        if let Err(failure) = ended {
            panic!("{failure}");
        }
    }

    /// `laws` run under `settings`: what they failed with, if they did, and the first warning a
    /// law that only warns gave, if any.
    pub(crate) fn run_laws<L: Lawful<T>>(
        mut self,
        settings: Result<Settings, String>,
        laws: &L,
    ) -> (Result<(), String>, Option<String>) {
        let warning = RefCell::new(None);
        let ended = self.ran_laws(settings, |(a, b, c): (T, T, T)| {
            let mut first = warning.borrow_mut();
            if first.is_none() {
                *first = laws.warned(&a, &b, &c);
            }
            laws.broken(&a, &b, &c)
                .map_or(Ok(()), |broken| Err(Broken(broken)))
        });
        (ended, warning.into_inner())
    }
}

/// A broken law's message, shown as it's written.
struct Broken(String);

impl Debug for Broken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// A comparison's laws: checked by [`Property::check_ord_by`] and [`Property::check_ord`].
pub(crate) struct Order<F>(F);

impl<T: Debug + PartialEq, F: Fn(&T, &T) -> Ordering> Lawful<T> for Order<F> {
    fn broken(&self, a: &T, b: &T, c: &T) -> Option<String> {
        let values = [a, b, c];
        reflexive(&self.0, values)
            .or_else(|| antisymmetric(&self.0, values))
            .or_else(|| transitive(&self.0, values))
    }

    /// The first pair the comparison calls `Equal` that `==` tells apart, or the reverse, and
    /// what a `BTreeSet` ordered so does with them.
    fn warned(&self, a: &T, b: &T, c: &T) -> Option<String> {
        let values = [a, b, c];
        pairs().find_map(|(x, y)| {
            let level = (self.0)(values[x], values[y]) == Ordering::Equal;
            let equal = values[x] == values[y];
            (level != equal).then(|| {
                let (one, other) = (NAMES[x], NAMES[y]);
                let (first, second) = (said(values[x]), said(values[y]));
                let (compared, kept) = inconsistency(level);
                format!(
                    "! consistent with equals: compare({one}, {other}) {compared}, but {one} == \
                     {other} is {equal}, with {one} = {first} and {other} = {second}: a \
                     BTreeSet or BTreeMap ordered so {kept}"
                )
            })
        })
    }
}

/// How a comparison and `==` disagree, where the comparison says `level` or not: what it says, and
/// what a set ordered so keeps.
fn inconsistency(level: bool) -> (&'static str, &'static str) {
    if level {
        ("is Equal", "keeps only one of them")
    } else {
        ("isn't Equal", "keeps both as different")
    }
}

/// The pairs of the three draws, by place: `a` and `b`, `b` and `c`, `a` and `c`.
fn pairs() -> impl Iterator<Item = (usize, usize)> {
    [(0, 1), (1, 2), (0, 2)].into_iter()
}

/// `reflexive`: each value compared with itself is `Equal`.
fn reflexive<T: Debug>(compare: impl Fn(&T, &T) -> Ordering, values: [&T; 3]) -> Option<String> {
    (0..3).find_map(|at| {
        let order = compare(values[at], values[at]);
        (order != Ordering::Equal).then(|| {
            let name = NAMES[at];
            format!("reflexive: compare({name}, {name}) is {order:?}, not Equal")
        })
    })
}

/// `antisymmetric`: two values compared either way give opposite orders.
fn antisymmetric<T>(compare: impl Fn(&T, &T) -> Ordering, values: [&T; 3]) -> Option<String> {
    pairs().find_map(|(x, y)| {
        let there = compare(values[x], values[y]);
        let back = compare(values[y], values[x]);
        (there != back.reverse()).then(|| {
            let (one, other) = (NAMES[x], NAMES[y]);
            format!(
                "antisymmetric: compare({one}, {other}) is {there:?} and compare({other}, {one}) \
                 is {back:?}"
            )
        })
    })
}

/// `transitive`: `a` before `b` before `c` puts `a` before `c`, either way round, and `a` level
/// with `b` puts them the same way from `c`.
fn transitive<T>(compare: impl Fn(&T, &T) -> Ordering, [a, b, c]: [&T; 3]) -> Option<String> {
    let (ab, bc, ac) = (compare(a, b), compare(b, c), compare(a, c));
    if ab == bc && ab != Ordering::Equal && ac != ab {
        return Some(format!(
            "transitive: compare(a, b) is {ab:?} and compare(b, c) is {bc:?}, but compare(a, c) \
             is {ac:?}"
        ));
    }
    (ab == Ordering::Equal && ac != bc).then(|| {
        format!(
            "transitive: compare(a, b) is Equal, but compare(a, c) is {ac:?} and compare(b, c) is \
             {bc:?}"
        )
    })
}

/// Equality's and hashing's laws: checked by [`Property::check_eq`].
pub(crate) struct Equality;

impl<T: Debug + Eq + Hash> Lawful<T> for Equality {
    /// In Java's order: reflexive, transitive, symmetric, then hash.
    fn broken(&self, a: &T, b: &T, c: &T) -> Option<String> {
        let values = [a, b, c];
        #[expect(
            clippy::eq_op,
            reason = "reflexive: a value compared with itself is the law"
        )]
        let unequal_to_itself = (0..3).find(|&at| values[at] != values[at]);
        if let Some(at) = unequal_to_itself {
            let name = NAMES[at];
            return Some(format!("reflexive: {name} == {name} is false"));
        }
        if a == b && b == c && a != c {
            return Some("transitive: a == b and b == c, but a == c is false".to_string());
        }
        let lopsided =
            pairs().find(|&(x, y)| equals(values[x], values[y]) != equals(values[y], values[x]));
        if let Some((x, y)) = lopsided {
            let (one, other) = (NAMES[x], NAMES[y]);
            let (there, back) = (values[x] == values[y], values[y] == values[x]);
            return Some(format!(
                "symmetric: {one} == {other} is {there}, but {other} == {one} is {back}"
            ));
        }
        pairs().find_map(|(x, y)| {
            let (there, back) = (hashed(values[x]), hashed(values[y]));
            (values[x] == values[y] && there != back).then(|| {
                let (one, other) = (NAMES[x], NAMES[y]);
                format!("hash: {one} == {other}, but {one} hashes to {there} and {other} to {back}")
            })
        })
    }
}

/// Whether `a == b`, by `a`'s own `eq`: either way round, as the symmetric law compares them.
fn equals<T: PartialEq>(a: &T, b: &T) -> bool {
    a == b
}

/// `value` written to a fresh `DefaultHasher::new()`, whose keys are fixed, and finished.
fn hashed<T: Hash>(value: &T) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

/// Three values from one domain, each but the first drawn again from the one before it one try
/// in 4, near it one try in 4, or on its own (decision 171).
pub(crate) struct Triples<D>(pub(crate) D);

/// What a value was drawn from, for the values drawn again or near it: the choices it took and
/// the hints its leaves took, in order.
struct Drawn {
    choices: Vec<Choice>,
    hints: Vec<u64>,
}

impl<T, D: Domain<T>> Domain<(T, T, T)> for Triples<D> {
    /// The three, each a draw of its own where they're the property's draws, in the property's
    /// span: the laws draw them and nothing else.
    fn draw(&self, source: &mut Source) -> (T, T, T) {
        let draws = source.parts_are_draws();
        let from_a = source.mark();
        let a = source.draw_part(draws, 0, &self.0);
        let of_a = Drawn {
            choices: source.drawn_since(from_a),
            hints: Vec::new(),
        };
        let (b, of_b) = self.next(source, (draws, 1), of_a);
        let (c, _) = self.next(source, (draws, 2), of_b);
        (a, b, c)
    }

    fn several(&self) -> bool {
        true
    }

    fn draws(&self) -> usize {
        NAMES.len()
    }

    /// `a`, `b` and `c`, as a failure names them.
    fn labels(&self) -> Vec<Option<String>> {
        NAMES.iter().map(|name| Some((*name).to_string())).collect()
    }
}

impl<D> Triples<D> {
    /// The value at `place`, drawn one of three ways from `before`, the value before it: after a
    /// set flag, again, the same choices and hints; after a clear one and a set one, near it; else
    /// on its own. With what it was drawn from, for the value after it.
    fn next<T>(
        &self,
        source: &mut Source,
        (draws, place): (bool, usize),
        before: Drawn,
    ) -> (T, Drawn)
    where
        D: Domain<T>,
    {
        if source.flag(AGAIN) {
            return self.replayed(before.choices, before.hints);
        }
        if source.flag(NEAR) {
            return self.near(source, before);
        }
        let own = source.mark();
        let value = source.draw_part(draws, place, &self.0);
        let drawn = Drawn {
            choices: source.drawn_since(own),
            hints: Vec::new(),
        };
        (value, drawn)
    }

    /// A value near `before`, by a hint: where its bit 61 is clear, `before` again with the hint
    /// after its own, where a leaf takes it; else, or where none does, `before`'s choices with one
    /// moved, its hints kept.
    fn near<T>(&self, source: &mut Source, before: Drawn) -> (T, Drawn)
    where
        D: Domain<T>,
    {
        let hint = source.even(HINTS);
        if hint >> NUDGE & 1 == 0 {
            let hints = [before.hints.as_slice(), &[hint]].concat();
            let mut near = Source::replaying(&before.choices, hints.clone());
            let value = self.0.draw(&mut near);
            if near.took_every_hint() {
                let drawn = Drawn {
                    choices: before.choices,
                    hints,
                };
                return (value, drawn);
            }
        }
        let moved = moved(source, before.choices);
        self.replayed(moved, before.hints)
    }

    /// The value `choices` draw, each leaf with a neighbour taking the next of `hints`, and what
    /// it was drawn from: hints a value before took, which its leaves take again.
    fn replayed<T>(&self, choices: Vec<Choice>, hints: Vec<u64>) -> (T, Drawn)
    where
        D: Domain<T>,
    {
        let value = self.0.draw(&mut Source::replaying(&choices, hints.clone()));
        (value, Drawn { choices, hints })
    }
}

/// `choices` with one of them, picked at random, moved up or down by a power of two no wider than
/// its bound, held within its bound and 0: the choice's place, the way, and the power, each a
/// choice of `source`'s. None are drawn where there are no choices to move.
fn moved(source: &mut Source, mut choices: Vec<Choice>) -> Vec<Choice> {
    if let Some(last) = choices.len().checked_sub(1) {
        let at = source.even(last as u64) as usize;
        let up = source.flag(0.5);
        let Choice { value, bound } = choices[at];
        let width = (63 - i64::from(bound.leading_zeros())).clamp(0, i64::from(WIDEST));
        let step = 1_u64 << source.even(width as u64);
        let value = if up {
            value.saturating_add(step).min(bound)
        } else {
            value.saturating_sub(step)
        };
        choices[at] = Choice { value, bound };
    }
    choices
}

/// Each value written by the domain's own writing: `(a, b, c)`, shown one draw after another.
impl<T, D: Writes<T>> Writes<(T, T, T)> for Triples<D> {
    fn shown(&self, (a, b, c): &(T, T, T)) -> Form {
        Form::call(
            "(",
            vec![self.0.shown(a), self.0.shown(b), self.0.shown(c)],
            ")",
        )
    }

    fn source(&self, (a, b, c): &(T, T, T)) -> Option<Form> {
        let parts = vec![self.0.source(a)?, self.0.source(b)?, self.0.source(c)?];
        Some(Form::call("(", parts, ")"))
    }

    fn unnamed(&self, (a, b, c): &(T, T, T), shapes: &mut Vec<String>) {
        for value in [a, b, c] {
            self.0.unnamed(value, shapes);
        }
    }

    fn each_shown(&self, (a, b, c): &(T, T, T)) -> Vec<Form> {
        vec![self.0.shown(a), self.0.shown(b), self.0.shown(c)]
    }
}

#[cfg(test)]
mod tests;
