//! `order_laws` and `equality_laws`: properties whose check is a comparison's laws, or equality's
//! and hashing's (decisions 150 and 151). Each try draws three values, `a`, `b` and `c`, and the
//! laws turn on equal values, which two independent draws seldom are: so `b` is drawn again from
//! `a`'s own choices one try in 4, and `c` from `b`'s.

use std::cell::RefCell;
use std::cmp::Ordering;
use std::fmt::Debug;
use std::hash::{DefaultHasher, Hash, Hasher};

use crate::form::Form;
use crate::property::{Property, for_all};
use crate::settings::Settings;
use crate::{Domain, IntoDomain, Source, Writes};

/// How often a value is drawn again from the choices of the one before it.
const AGAIN: f64 = 1.0 / 4.0;

/// The names of the three draws, as a failure shows them.
const NAMES: [&str; 3] = ["a", "b", "c"];

/// A comparison's laws as a property: `order_laws(versions(), Version::cmp).check()`, for any
/// `Fn(&T, &T) -> Ordering`, `Ord::cmp` for a type's own order. Each try draws `a`, `b` and `c`
/// from `domain`, `b` again from `a`'s choices one try in 4 and `c` from `b`'s, so equal values are
/// common, and checks the laws, each named in a failure's message:
///
/// - `reflexive`: comparing a value with itself gives `Equal`;
/// - `antisymmetric`: comparing two values either way gives opposite orders, or `Equal` both ways;
/// - `transitive`: `a` before `b` and `b` before `c` puts `a` before `c`, and `a` level with `b`
///   puts them the same way from `c`.
///
/// Since Rust 1.81, `sort` and `sort_by` may panic on an order that breaks them. A fourth,
/// `consistent with equals`, comparing gives `Equal` exactly when `==` says equal, only warns, on
/// stderr, naming the pair, and the run passes: an order may tell apart less than `==`, but a
/// `BTreeSet` ordered so keeps only one of two values `==` tells apart.
///
/// ```
/// use std::cmp::Ordering;
///
/// use proptastic::{doubles, order_laws};
///
/// // `total_cmp` orders NaN and -0.0 as `partial_cmp` can't.
/// order_laws(doubles::<f64>(), |x: &f64, y: &f64| x.total_cmp(y))
///     .id("total_cmp_is_a_total_order")
///     .check();
/// ```
///
/// The awkward values come from the domain's own edges: NaN and -0.0 from `doubles()`, `1.0` and
/// `1.00` from `decimals()`. It's a property as `for_all` starts one, so `.tries`, `.seed`, `.id`,
/// `.example((a, b, c))` and the rest work on it; a failure shrinks the three values together.
#[track_caller]
pub fn order_laws<T, I, F>(domain: I, compare: F) -> Laws<T, I::Domain, Order<F>>
where
    T: Debug + PartialEq,
    I: IntoDomain<T>,
    F: Fn(&T, &T) -> Ordering,
{
    Laws::new(domain, Order(compare))
}

/// Equality's and hashing's laws as a property: `equality_laws(any::<Order>()).check()`, for a
/// type that's `Eq`, `Hash` and `Debug`. Each try draws `a`, `b` and `c` as
/// [`order_laws`] does, so equal values that are separate values are common, and checks the laws,
/// each named in a failure's message:
///
/// - `reflexive`: a value equals itself;
/// - `symmetric`: `a == b` exactly when `b == a`;
/// - `transitive`: `a == b` and `b == c` make `a == c`;
/// - `hash`: equal values hash the same, each written to a fresh `DefaultHasher::new()`, whose keys
///   are fixed, so a `HashMap` finds a key again and a `HashSet` holds no two equal values.
///
/// ```
/// use proptastic::{equality_laws, strings};
///
/// equality_laws(strings()).id("strings_hash_as_they_equal").check();
/// ```
///
/// A value drawn again from the same choices that isn't equal to the first breaks no law.
#[track_caller]
pub fn equality_laws<T, I>(domain: I) -> Laws<T, I::Domain, Equality>
where
    T: Debug + Eq + Hash,
    I: IntoDomain<T>,
{
    Laws::new(domain, Equality)
}

/// A property whose check is a set of laws: made by [`order_laws`] and [`equality_laws`]. Nothing
/// runs until `.check()`.
#[must_use = "laws are checked only when you call .check()"]
pub struct Laws<T, D, L> {
    property: Property<(T, T, T), Triples<D>>,
    laws: L,
}

/// What a set of laws checks of three values.
#[doc(hidden)]
pub trait Lawful<T> {
    /// The law `a`, `b` and `c` break, and how, if any.
    fn broken(&self, a: &T, b: &T, c: &T) -> Option<String>;

    /// What to warn of, once a run, where the values break a law that only warns.
    fn warned(&self, a: &T, b: &T, c: &T) -> Option<String> {
        let _ = (a, b, c);
        None
    }
}

impl<T, D: Domain<T>, L: Lawful<T>> Laws<T, D, L> {
    #[track_caller]
    fn new<I: IntoDomain<T, Domain = D>>(domain: I, laws: L) -> Self {
        Self {
            property: for_all(Triples(domain.into_domain())),
            laws,
        }
    }

    /// Pins three values, `.example((a, b, c))`, run before the random tries, as `for_all`'s
    /// `.example(…)` runs one.
    pub fn example(self, values: (T, T, T)) -> Self
    where
        T: Debug,
    {
        Self {
            property: self.property.example(values),
            ..self
        }
    }

    /// Says where the example before it came from, `.via("issue 123")`.
    #[track_caller]
    pub fn via(self, text: impl Into<String>) -> Self {
        Self {
            property: self.property.via(text),
            ..self
        }
    }

    /// How many random tries to make: 100 unless said, and `PROPTASTIC_TRIES` wins over it.
    pub fn tries(self, tries: u32) -> Self {
        Self {
            property: self.property.tries(tries),
            ..self
        }
    }

    /// The seed the random tries are drawn from, `.seed(0x5eed)`.
    pub fn seed(self, seed: u64) -> Self {
        Self {
            property: self.property.seed(seed),
            ..self
        }
    }

    /// The property's own name, `.id("versions_are_ordered")`, where no test's name can be seen.
    #[track_caller]
    pub fn id(self, id: &str) -> Self {
        Self {
            property: self.property.id(id),
            ..self
        }
    }

    /// Says a health check is fine for this property, and why.
    #[track_caller]
    pub fn allow(self, check: &str, reason: impl Into<String>) -> Self {
        Self {
            property: self.property.allow(check, reason),
            ..self
        }
    }

    /// Checks the laws now: the examples, then the random tries, each three values drawn. A broken
    /// law fails the property, naming the law; a law that only warns is said once, on stderr.
    #[track_caller]
    pub fn check(self)
    where
        T: Debug,
        D: Writes<T>,
    {
        let settings = Settings::from_env().map_err(|refused| self.property.reseeded(refused));
        let (ended, warning) = self.run(settings);
        if let Some(warning) = warning {
            eprintln!("{warning}");
        }
        if let Err(failure) = ended {
            panic!("{failure}");
        }
    }

    /// The laws run under `settings`: what they failed with, if they did, and the first warning a
    /// law that only warns gave, if any.
    pub(crate) fn run(
        self,
        settings: Result<Settings, String>,
    ) -> (Result<(), String>, Option<String>)
    where
        T: Debug,
        D: Writes<T>,
    {
        let Self { mut property, laws } = self;
        let warning = RefCell::new(None);
        let ended = property.run_written(settings, |(a, b, c): (T, T, T)| {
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

/// A comparison's laws: made by [`order_laws`].
#[doc(hidden)]
pub struct Order<F>(F);

impl<T: Debug + PartialEq, F: Fn(&T, &T) -> Ordering> Lawful<T> for Order<F> {
    fn broken(&self, a: &T, b: &T, c: &T) -> Option<String> {
        let values = [a, b, c];
        reflexive(&self.0, values)
            .or_else(|| antisymmetric(&self.0, values))
            .or_else(|| transitive(&self.0, values))
    }

    /// The first pair the comparison calls `Equal` that `==` tells apart, or the reverse.
    fn warned(&self, a: &T, b: &T, c: &T) -> Option<String> {
        let values = [a, b, c];
        pairs().find_map(|(x, y)| {
            let level = (self.0)(values[x], values[y]) == Ordering::Equal;
            let equal = values[x] == values[y];
            (level != equal).then(|| {
                let (first, second) = (values[x], values[y]);
                let says = inconsistency(level);
                format!(
                    "! consistent with equals: comparing {first:?} with {second:?} {says}, so a \
                     BTreeSet or BTreeMap ordered so keeps only one of them"
                )
            })
        })
    }
}

/// How a comparison and `==` disagree, where the comparison says `level` or not.
fn inconsistency(level: bool) -> &'static str {
    if level {
        "compares them as Equal, but == tells them apart"
    } else {
        "tells them apart, but == says they're equal"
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
            format!("reflexive: comparing {name} with itself gave {order:?}, not Equal")
        })
    })
}

/// `antisymmetric`: two values compared either way give opposite orders.
fn antisymmetric<T>(compare: impl Fn(&T, &T) -> Ordering, values: [&T; 3]) -> Option<String> {
    pairs().find_map(|(x, y)| {
        let there = compare(values[x], values[y]);
        let back = compare(values[y], values[x]);
        (there != back.reverse()).then(|| {
            let (first, second) = (NAMES[x], NAMES[y]);
            format!(
                "antisymmetric: comparing {first} with {second} gave {there:?}, but {second} with \
                 {first} gave {back:?}"
            )
        })
    })
}

/// `transitive`: `a` before `b` before `c` puts `a` before `c`, either way round, and `a` level
/// with `b` puts them the same way from `c`.
fn transitive<T>(compare: impl Fn(&T, &T) -> Ordering, [a, b, c]: [&T; 3]) -> Option<String> {
    let (ab, bc, ac) = (compare(a, b), compare(b, c), compare(a, c));
    if ab == bc && ab != Ordering::Equal && ac != ab {
        let way = if ab == Ordering::Less {
            "before"
        } else {
            "after"
        };
        return Some(format!(
            "transitive: a is {way} b and b {way} c, but comparing a with c gave {ac:?}"
        ));
    }
    let (from_a, from_b) = (compare(a, c), compare(b, c));
    (ab == Ordering::Equal && from_a != from_b).then(|| {
        format!(
            "transitive: a is level with b, but comparing a with c gave {from_a:?} and b with c \
             gave {from_b:?}"
        )
    })
}

/// Equality's and hashing's laws: made by [`equality_laws`].
#[doc(hidden)]
pub struct Equality;

impl<T: Debug + Eq + Hash> Lawful<T> for Equality {
    fn broken(&self, a: &T, b: &T, c: &T) -> Option<String> {
        let values = [a, b, c];
        #[expect(
            clippy::eq_op,
            reason = "reflexive: a value compared with itself is the law"
        )]
        let unequal_to_itself = (0..3).find(|&at| values[at] != values[at]);
        if let Some(at) = unequal_to_itself {
            return Some(format!("reflexive: {} doesn't equal itself", NAMES[at]));
        }
        let lopsided =
            pairs().find(|&(x, y)| equals(values[x], values[y]) != equals(values[y], values[x]));
        if let Some((x, y)) = lopsided {
            let (first, second) = (NAMES[x], NAMES[y]);
            let says = if values[x] == values[y] {
                "equals"
            } else {
                "doesn't equal"
            };
            let back = if values[y] == values[x] {
                "does"
            } else {
                "doesn't"
            };
            return Some(format!(
                "symmetric: {first} {says} {second}, but {second} {back} equal {first}"
            ));
        }
        if a == b && b == c && a != c {
            return Some(
                "transitive: a equals b and b equals c, but a doesn't equal c".to_string(),
            );
        }
        pairs().find_map(|(x, y)| {
            let (there, back) = (hashed(values[x]), hashed(values[y]));
            (values[x] == values[y] && there != back).then(|| {
                let (first, second) = (NAMES[x], NAMES[y]);
                format!(
                    "hash: {first} equals {second}, but {first} hashes to {there:#x} and \
                     {second} to {back:#x}"
                )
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

/// Three values from one domain, each but the first drawn again from the choices of the one
/// before it one try in 4: a flag after each, and a set flag takes no choices of the value's own.
#[doc(hidden)]
pub struct Triples<D>(D);

impl<T, D: Domain<T>> Domain<(T, T, T)> for Triples<D> {
    /// The three, each a draw of its own where they're the property's draws, in the property's
    /// span: `Laws` draws them and nothing else.
    fn draw(&self, source: &mut Source) -> (T, T, T) {
        let draws = source.parts_are_draws();
        let from_a = source.mark();
        let a = source.draw_part(draws, 0, &self.0);
        let (b, from_b) = self.next(source, (draws, 1), from_a);
        let (c, _) = self.next(source, (draws, 2), from_b);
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
    /// The value at `place`: drawn again from the choices from `from` on, those of the value before
    /// it, after a set flag; else from this domain, after a flag of 0. With where its own choices
    /// start, for the value after it: `from` when it took none.
    fn next<T>(&self, source: &mut Source, (draws, place): (bool, usize), from: usize) -> (T, usize)
    where
        D: Domain<T>,
    {
        let mut again = source.again(from);
        if source.flag(AGAIN) {
            return (self.0.draw(&mut again), from);
        }
        let own = source.mark();
        (source.draw_part(draws, place, &self.0), own)
    }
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
