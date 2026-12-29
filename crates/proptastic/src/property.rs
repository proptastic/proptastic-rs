//! The chain: `for_all(domain)`, then `.example`, `.examples`, `.via`, `.tries`, `.seed`, `.id`,
//! `.allow` and `.exhaustively` in any order, and `.check`, which runs the property there and then
//! ([`crate::run`]): its examples first, then its saved counterexample and corpus, then its random
//! tries, each drawn from a stream keyed on the run's seed and the test's name, or every value.

use std::collections::hash_map::RandomState;
use std::fmt::Debug;
use std::future::poll_fn;
use std::hash::{BuildHasher, Hasher};
use std::ops::{Deref, DerefMut};
use std::panic::Location;
use std::rc::Rc;

use crate::attempt::CheckResult;
use crate::binary::{Seen, binary_id};
use crate::checker::{Asynchronous, Checker, Synchronous, now};
use crate::following::Floor;
use crate::identity::{Identity, checked_id, tested};
use crate::laws::Triples;
use crate::report::{ByValue, How, Shows, Through};
use crate::rerun;
use crate::run::{Example, Run, Seeding};
use crate::search::armed::Armed;
use crate::settings::{Refused, Settings, TRIES_BY_DEFAULT};
use crate::source_form::whole;
use crate::{Domain, IntoDomain, SourceForm};

mod follows;
mod stateful;
mod threaded;
mod written;

/// Starts a property over a domain, a range, or a tuple of them for several draws at once:
/// `for_all((names, ages))` hands its check `(name, age)`. Nothing runs until `.check(…)`.
///
/// It keeps where it was called, the property's `at` in the files proptastic writes.
///
/// # Examples
///
/// ```
/// use proptastic::{for_all, integers, lists};
///
/// for_all(lists(integers::<i32>()))
///     .id("sorting_keeps_the_length")
///     .check(|list| {
///         let mut sorted = list.clone();
///         sorted.sort();
///         assert_eq!(sorted.len(), list.len());
///     });
/// ```
///
/// ```
/// use proptastic::{for_all, integers};
///
/// // Two draws, a domain and a range, handed to the check as a tuple.
/// for_all((integers::<u16>(), 1..=6_u16))
///     .id("a_remainder_is_less_than_its_divisor")
///     .check(|(n, divisor)| assert!(n % divisor < divisor));
/// ```
#[track_caller]
pub fn for_all<T, I: IntoDomain<T>>(domain: I) -> Property<T, I::Domain> {
    Property(Chain {
        domain: domain.into_domain(),
        examples: Vec::new(),
        abc_examples: Vec::new(),
        abc_last: false,
        tries: None,
        seed: None,
        id: None,
        allowed: Vec::new(),
        exhaustively: false,
        limit: None,
        stateful: false,
        threaded: false,
        unreachable: Vec::new(),
        names: Vec::new(),
        at: Location::caller(),
    })
}

/// A property, made by [`for_all`]: nothing runs until `.check(…)`.
#[must_use = "a property runs only when you call .check(…)"]
pub struct Property<T, D>(Chain<T, D>);

/// What a [`Property`] is made of, which it reaches by `Deref`: so method lookup finds the
/// property's own `.check(…)`, for values that are [`SourceForm`]s, before this one's, for values
/// only their domain writes (decision 127), as Rust has no overloads and two `check`s can't share a
/// type that both apply to.
#[doc(hidden)]
pub struct Chain<T, D> {
    domain: D,
    examples: Vec<Example<T>>,
    /// The three-value examples, `.example_abc(a, b, c)`, which only the laws take (decision
    /// 172).
    abc_examples: Vec<Example<(T, T, T)>>,
    /// Whether the last example pinned is one of three values, which `.via(…)` names.
    abc_last: bool,
    /// The tries its `.tries(…)` said, if it did: else 100, or a stateful test's default.
    tries: Option<u32>,
    seed: Option<u64>,
    id: Option<String>,
    allowed: Vec<(&'static str, String)>,
    exhaustively: bool,
    /// The most runs `.in_every_state(…)` may take to visit them, if `.limit(…)` said.
    limit: Option<u32>,
    /// Whether it's a stateful test's, `for_all(steps)`.
    stateful: bool,
    /// Whether its steps run on threads, `.threads(n)`.
    threaded: bool,
    /// The outcomes of the model it follows that `.unreachable` says its draws can't reach, and
    /// why.
    unreachable: Vec<(String, String)>,
    /// The draws' names `#[proptastic::property]` read from the check's closure, one for each
    /// part of its pattern; none without the attribute.
    names: Vec<Option<&'static str>>,
    at: &'static Location<'static>,
}

impl<T, D> Deref for Property<T, D> {
    type Target = Chain<T, D>;

    fn deref(&self) -> &Chain<T, D> {
        &self.0
    }
}

impl<T, D> DerefMut for Property<T, D> {
    fn deref_mut(&mut self) -> &mut Chain<T, D> {
        &mut self.0
    }
}

// A value a property's check takes is `Debug`; a stateful test's run of steps isn't, so
// `for_all(steps)` has its own `.example([…])` and `.check()` ([`stateful`]), which take `&mut self`:
// method lookup tries these by value first, so where a domain's type isn't known yet, as for a bare
// range, `for_all(1..=6)`, these are the only ones it finds.
impl<T: Debug, D: Domain<T>> Property<T, D> {
    /// Pins an input, run before the random tries: examples run in order, don't count toward the
    /// tries, and are never shrunk. Several draws pin a tuple, `.example((0, 1))`.
    ///
    /// # Examples
    ///
    /// ```
    /// use proptastic::{for_all, integers};
    ///
    /// for_all((integers::<i32>(), integers::<i32>()))
    ///     .id("adding_in_either_order_agrees")
    ///     .example((i32::MAX, 1))
    ///     .check(|(a, b)| assert_eq!(a.wrapping_add(b), b.wrapping_add(a)));
    /// ```
    pub fn example(mut self, value: T) -> Self {
        self.examples.push(Example { value, via: None });
        self.abc_last = false;
        self
    }

    /// Pins each of `values`, as `.example(…)` pins one.
    ///
    /// # Examples
    ///
    /// ```
    /// use proptastic::{for_all, integers};
    ///
    /// for_all(integers::<i64>())
    ///     .id("negating_twice_gives_the_number_back")
    ///     .examples([0, -1, i64::MIN])
    ///     .check(|n| assert_eq!(n.wrapping_neg().wrapping_neg(), n));
    /// ```
    pub fn examples(mut self, values: impl IntoIterator<Item = T>) -> Self {
        let pinned = values.into_iter().map(|value| Example { value, via: None });
        self.examples.extend(pinned);
        self.abc_last = false;
        self
    }

    /// Pins three values, `a`, `b` and `c`, for [`check_eq`](Self::check_eq),
    /// [`check_ord`](Self::check_ord) and [`check_ord_by`](Self::check_ord_by), run before the
    /// random tries: a `.check(…)` refuses it, as it draws one value.
    pub fn example_abc(mut self, a: T, b: T, c: T) -> Self {
        let value = (a, b, c);
        self.abc_examples.push(Example { value, via: None });
        self.abc_last = true;
        self
    }
}

// A property over `SourceForm` values writes them by their type, as it always has; one over
// values only their domain can write has its own `.check(…)` ([`written`]), which takes `&mut
// self`, so that lookup finds this one first wherever it applies.
impl<T: SourceForm, D: Domain<T>> Property<T, D> {
    /// Runs the property now: the examples, then the random tries, each handing `check` a value
    /// drawn from the domain. A try fails when `check` panics, as an assertion does, or returns an
    /// `Err`; then the property panics with the assertion's message, a blank line, and the line
    /// that says which property failed, after how many tries and from which seed, with the input
    /// under it and the line that pins it, `.example(…)` ([`SourceForm`], or the domain's
    /// [`Writes`](crate::Writes)).
    ///
    /// # Panics
    ///
    /// When a try fails, with the report above, and when a setting in the environment can't be
    /// read, naming it.
    ///
    /// # Examples
    ///
    /// ```
    /// use proptastic::{for_all, strings};
    ///
    /// for_all(strings())
    ///     .id("a_string_comes_back_from_its_bytes")
    ///     .check(|text| assert_eq!(String::from_utf8(text.clone().into_bytes()).unwrap(), text));
    /// ```
    ///
    /// ```
    /// use proptastic::{for_all, integers};
    ///
    /// // A try fails on an `Err` as on a panic.
    /// for_all(integers::<u32>())
    ///     .id("a_number_reads_back_from_its_text")
    ///     .check(|n| -> Result<(), std::num::ParseIntError> {
    ///         assert_eq!(n.to_string().parse::<u32>()?, n);
    ///         Ok(())
    ///     });
    /// ```
    #[track_caller]
    pub fn check<R: CheckResult>(self, check: impl FnMut(T) -> R) {
        self.one_value(".check(…)");
        let settings = Settings::from_env().map_err(|refused| self.reseeded(refused));
        if let Err(failure) = self.run(settings, check) {
            panic!("{failure}");
        }
    }

    /// Runs the property as [`check`](Self::check) does, but with a check that waits: `async |x|
    /// …`, which may `.await` and borrow what it captures across its `.await`s. It returns a future
    /// for the test's runtime to await, which panics with the same report when the property fails.
    ///
    /// # Examples
    ///
    /// ```
    /// use proptastic::{for_all, lists};
    ///
    /// async fn total(values: &[u32]) -> u32 {
    ///     values.iter().sum()
    /// }
    ///
    /// # let runtime = tokio::runtime::Builder::new_current_thread().build().unwrap();
    /// # runtime.block_on(async {
    /// // In a `#[tokio::test] async fn`; a doctest has no test's name, so it names itself.
    /// for_all(lists(0..=99_u32))
    ///     .id("a_total_holds_each_value")
    ///     .check_async(async |values| {
    ///         let total = total(&values).await;
    ///         assert!(values.iter().all(|value| *value <= total));
    ///     })
    ///     .await;
    /// # });
    /// ```
    ///
    /// proptastic depends on no runtime: whichever awaits the future polls each try's, so the
    /// check's timers, IO and tasks are its own. A try still waiting after 10 seconds is stuck: it's
    /// dropped, stopping it at its `.await`, and fails saying so. The test is known where this is
    /// called, so a property built inside a task on another thread needs its `.id(…)`.
    ///
    /// An async check given to `.check(…)` doesn't compile, its error noting `.check_async`: the
    /// future it returns is no `CheckResult`.
    ///
    /// ```compile_fail,E0277
    /// # use proptastic::for_all;
    /// for_all(0..=9_u8).id("digits").check(async |digit| assert!(digit < 10));
    /// ```
    ///
    /// Nor does a closure that returns a future, which `.check_async` takes too:
    ///
    /// ```compile_fail,E0277
    /// # use proptastic::for_all;
    /// for_all(0..=9_u8).id("digits").check(|digit| async move { assert!(digit < 10) });
    /// ```
    #[track_caller]
    pub fn check_async<R: CheckResult>(
        self,
        check: impl AsyncFnMut(T) -> R,
    ) -> impl Future<Output = ()> {
        self.one_value(".check_async(…)");
        let settings = Settings::from_env().map_err(|refused| self.reseeded(refused));
        let mut chain = self.0;
        let begun = chain.begun(settings);
        let check = Asynchronous::new(check);
        async move { checked(chain.running::<ByValue>(begun, Armed::taken, check, None)).await }
    }
}

impl<T, D> Property<T, D> {
    /// The draws named as `#[proptastic::property]` read them from the check's closure, one for
    /// each part of its pattern, none where a part isn't a name: what the attribute puts before
    /// `.check(…)`. A `.named(…)` label wins over each.
    #[doc(hidden)]
    pub fn draw_names(mut self, names: &[Option<&'static str>]) -> Self {
        self.names = names.to_vec();
        self
    }
}

/// What `#[proptastic::property]` calls before a `.check(…)` whose receiver isn't a [`Property`]:
/// nothing, so a test's other `.check(…)` calls compile as they did. A property's own
/// `draw_names`, an inherent method, is found first.
#[doc(hidden)]
pub trait DrawNames: Sized {
    /// This, unchanged.
    #[doc(hidden)]
    fn draw_names(self, names: &[Option<&'static str>]) -> Self {
        let _ = names;
        self
    }
}

impl<X> DrawNames for X {}

impl<T, D: Domain<T>> Property<T, D> {
    /// Says where the example before it came from, `.via("issue 123")`: shown if it fails.
    ///
    /// # Panics
    ///
    /// When no `.example(…)` comes before it.
    ///
    /// # Examples
    ///
    /// ```
    /// use proptastic::{for_all, strings};
    ///
    /// for_all(strings())
    ///     .id("upper_case_keeps_every_character")
    ///     .example("straße".to_string())
    ///     .via("issue 123")
    ///     .check(|text| assert!(text.to_uppercase().chars().count() >= text.chars().count()));
    /// ```
    #[track_caller]
    pub fn via(mut self, text: impl Into<String>) -> Self {
        let last = if self.abc_last {
            self.abc_examples.last_mut().map(|last| &mut last.via)
        } else {
            self.examples.last_mut().map(|last| &mut last.via)
        };
        match last {
            Some(via) => *via = Some(text.into()),
            None => panic!(
                "proptastic: .via(…) says where an example came from: put it after .example(…)"
            ),
        }
        self
    }

    /// How many random tries to make after the examples, and `PROPTASTIC_TRIES` wins over it.
    /// Unless said, 100; a stateful test, 500 for each step it can take, and at least 1,000, as a
    /// bug needs its steps in an order; steps on threads or tasks, 100.
    ///
    /// # Examples
    ///
    /// ```
    /// use proptastic::{for_all, integers};
    ///
    /// for_all(integers::<u64>())
    ///     .id("a_number_reads_back_from_its_decimal_text")
    ///     .tries(1_000)
    ///     .check(|n| assert_eq!(n.to_string().parse::<u64>().unwrap(), n));
    /// ```
    pub fn tries(mut self, tries: u32) -> Self {
        self.tries = Some(tries);
        self
    }

    /// The seed the random tries are drawn from, `.seed(0x5eed)`: it wins over `PROPTASTIC_SEED`.
    ///
    /// # Examples
    ///
    /// ```
    /// use proptastic::{booleans, for_all, lists};
    ///
    /// for_all(lists(booleans()))
    ///     .id("reversing_twice_gives_the_list_back")
    ///     .seed(0x5eed)
    ///     .check(|flags| {
    ///         let mut twice = flags.clone();
    ///         twice.reverse();
    ///         twice.reverse();
    ///         assert_eq!(twice, flags);
    ///     });
    /// ```
    pub fn seed(mut self, seed: u64) -> Self {
        self.seed = Some(seed);
        self
    }

    /// Runs every value the domain draws, once each, in place of random tries, so a pass has
    /// checked them all: `for_all((sides(), booleans())).exhaustively()`. The values come simplest
    /// first, after any corpus entries, and the seed draws nothing. Draws with more than 100,000
    /// values, such as a list or an unbounded number, are refused.
    ///
    /// # Examples
    ///
    /// ```
    /// use proptastic::{booleans, for_all};
    ///
    /// // Six sides, either way up: twelve tries, and a pass has checked them all.
    /// for_all((1..=6_u8, booleans()))
    ///     .id("a_die_shows_a_side_either_way_up")
    ///     .exhaustively()
    ///     .check(|(side, upside_down)| {
    ///         let shown = if upside_down { 7 - side } else { side };
    ///         assert!((1..=6).contains(&shown));
    ///     });
    /// ```
    pub fn exhaustively(mut self) -> Self {
        self.exhaustively = true;
        self
    }

    /// The property's own name, `.id("total_never_negative")`: letters, digits, `.`, `_` and `-`.
    /// A property needs one where no test's name can be seen, in a doctest, a `harness = false`
    /// test or a thread the test started; there its stream and files are keyed on it.
    ///
    /// # Panics
    ///
    /// When `id` is empty or holds a character other than letters, digits, `.`, `_` and `-`.
    ///
    /// # Examples
    ///
    /// ```
    /// use proptastic::{for_all, integers};
    ///
    /// // A doctest runs on a thread named `main`, so its property says its name.
    /// for_all(integers::<u8>())
    ///     .id("a_byte_fits_in_two")
    ///     .check(|byte| assert!(u16::from(byte) <= 0xff));
    /// ```
    #[track_caller]
    pub fn id(mut self, id: &str) -> Self {
        if let Err(refused) = checked_id(id) {
            panic!("{refused}");
        }
        self.id = Some(id.to_string());
        self
    }

    /// Says a health check is fine for this property, and why: `.allow("filter", "most strings
    /// aren't dates")`. The check isn't made. The checks are `filter`, more than 3 in 4 of the
    /// first random tries discarded or of the values filters drew rejected; `large`, more than 1 in
    /// 4 draws taking over 10,000 choices; and `slow`, drawing them taking over a second, which
    /// only warns.
    ///
    /// # Panics
    ///
    /// When `check` isn't `filter`, `large` or `slow`.
    ///
    /// # Examples
    ///
    /// ```
    /// use proptastic::{Domain, for_all, integers};
    ///
    /// let sevens = integers::<u32>().filter(|n| n % 7 == 0);
    /// for_all(sevens)
    ///     .id("a_multiple_of_seven_leaves_no_remainder")
    ///     .allow("filter", "one number in seven is a multiple of seven")
    ///     .check(|n| assert_eq!(n % 7, 0));
    /// ```
    #[track_caller]
    pub fn allow(mut self, check: &str, reason: impl Into<String>) -> Self {
        match crate::health::named(check) {
            Ok(check) => self.allowed.push((check, reason.into())),
            Err(refused) => panic!("{refused}"),
        }
        self
    }

    /// The property run under `settings`: what it failed with, if it did. As Java runs one: stale
    /// corpus entries re-keyed, the examples, the counterexample the last run saved, the manifest's
    /// line, mutastic's record on a mutant's run, then the corpus entries and the random tries.
    pub(crate) fn run<R: CheckResult>(
        self,
        settings: Result<Settings, String>,
        check: impl FnMut(T) -> R,
    ) -> Result<(), String>
    where
        T: Shows,
    {
        self.ran(settings, check).map(|_| ())
    }

    /// The property run under `settings`, as [`Property::run`] runs it: what it failed with, or,
    /// on a pass, how many random tries passed, which say how sure it is. When `fuzz` armed a
    /// search for it in this process, it searches in place of its random tries.
    pub(crate) fn ran<R: CheckResult>(
        self,
        settings: Result<Settings, String>,
        check: impl FnMut(T) -> R,
    ) -> Result<u32, String>
    where
        T: Shows,
    {
        self.ran_armed(settings, Armed::taken, check)
    }

    /// The property run under `settings`, searching where `armed` says a search is armed for it.
    pub(crate) fn ran_armed<R: CheckResult>(
        self,
        settings: Result<Settings, String>,
        armed: fn(&Settings, &Identity) -> Option<Armed>,
        check: impl FnMut(T) -> R,
    ) -> Result<u32, String>
    where
        T: Shows,
    {
        self.ran_with(settings, armed, check, None)
    }

    /// The property run as [`Property::ran_armed`] runs it, following the model `following`, if
    /// any, whose floor is checked after the tries ([`crate::following`]).
    pub(crate) fn ran_with<R: CheckResult>(
        mut self,
        settings: Result<Settings, String>,
        armed: fn(&Settings, &Identity) -> Option<Armed>,
        check: impl FnMut(T) -> R,
        following: Option<Rc<dyn Floor>>,
    ) -> Result<u32, String>
    where
        T: Shows,
    {
        self.ran_through::<ByValue, R>(settings, armed, check, following)
    }
}

impl<T, D> Chain<T, D> {
    /// Refuses, before any try, a three-value example, which `called`, a check of one value,
    /// doesn't take (decision 172).
    #[track_caller]
    pub(crate) fn one_value(&self, called: &str) {
        if !self.abc_examples.is_empty() {
            panic!(
                "an example of three values, .example_abc(a, b, c), is for check_eq(), check_ord() \
                 and check_ord_by(…): {called} draws one, pinned as .example(a)"
            );
        }
    }
}

impl<T, D> Property<T, D> {
    /// The chain's settings over three draws from its domain, `a`, `b` and `c`, with its
    /// three-value examples, for the laws; refused, before any try, where it has examples of one
    /// value, `called` drawing three (decision 172).
    #[track_caller]
    pub(crate) fn three(self, called: &str) -> Property<(T, T, T), Triples<D>> {
        let Self(chain) = self;
        if !chain.examples.is_empty() {
            panic!("{called} draws three values, a, b and c: pin them as .example_abc(a, b, c)");
        }
        Property(Chain {
            domain: Triples(chain.domain),
            examples: chain.abc_examples,
            abc_examples: Vec::new(),
            abc_last: false,
            tries: chain.tries,
            seed: chain.seed,
            id: chain.id,
            allowed: chain.allowed,
            exhaustively: chain.exhaustively,
            limit: chain.limit,
            stateful: chain.stateful,
            threaded: chain.threaded,
            unreachable: chain.unreachable,
            names: Vec::new(),
            at: chain.at,
        })
    }
}

impl<T, D: Domain<T>> Chain<T, D> {
    /// The property run as [`Property::ran_with`] runs it, a failure showing its input as `H`
    /// says: by the value's own [`Shows`], or as the domain writes it. It takes the examples, so
    /// it runs once.
    pub(crate) fn ran_through<H: How<T, D>, R: CheckResult>(
        &mut self,
        settings: Result<Settings, String>,
        armed: fn(&Settings, &Identity) -> Option<Armed>,
        check: impl FnMut(T) -> R,
        following: Option<Rc<dyn Floor>>,
    ) -> Result<u32, String> {
        let begun = self.begun(settings);
        now(self.running::<H>(begun, armed, Synchronous(check), following))
    }

    /// The run under `settings`, once it knows who it is: read where the property is called, on
    /// the test's thread, never inside its future, which may be polled on another (decision 139).
    pub(crate) fn begun(&self, settings: Result<Settings, String>) -> Begun {
        self.begun_built(cfg!(panic = "abort"), settings)
    }

    /// The run begun, as [`Chain::begun`] begins it, in a test built to abort on a panic when
    /// `abort`, which refuses it.
    fn begun_built(&self, abort: bool, settings: Result<Settings, String>) -> Begun {
        unwinds(abort)?;
        let settings = settings?;
        let run = self.started(&settings)?;
        Ok((settings, run))
    }

    /// The property's run, as [`Chain::ran_through`] makes it, over `check`, as a future: ready
    /// at its first poll when the check never waits.
    pub(crate) async fn running<H: How<T, D>>(
        &mut self,
        begun: Begun,
        armed: fn(&Settings, &Identity) -> Option<Armed>,
        mut check: impl Checker<T>,
        following: Option<Rc<dyn Floor>>,
    ) -> Result<u32, String> {
        let (settings, run) = begun?;
        let run = run.following(following);
        let armed = armed(&settings, &run.identity).and_then(Armed::ready);
        let domain = Through::<D, H>::new(&self.domain);
        run.rekey(&domain);
        let examples = std::mem::take(&mut self.examples);
        // The examples and the saved counterexample can't run again once the tries are judged, so
        // what the run follows judges them as they run (decision 110).
        run.judging(true);
        let before = match run.examples(examples, &domain, &mut check).await {
            // Once its examples pass, as one that fails on an example isn't recorded, but
            // before its saved counterexample, so one failing again still says this run's
            // tries and seed (decision 29).
            Ok(()) => {
                run.manifest();
                run.saved(&domain, &mut check).await
            }
            failed => failed,
        };
        run.judging(false);
        if let Err(failed) = before {
            if let Some(armed) = &armed {
                armed.failed_before(&run.identity.name, &failed);
            }
            return Err(failed);
        }
        let entries = run.files.entries();
        run.matrix(&domain, &entries, &mut check).await;
        match armed {
            Some(armed) => run.search(&armed, &domain, &entries, &mut check).await,
            None => run.tries(&domain, &entries, &mut check).await,
        }
    }

    /// The run of this property under `settings`, once it knows who it is.
    fn started(&self, settings: &Settings) -> Result<Run, String> {
        whole::names_numbers(settings.names_numbers);
        let seen = Seen::here();
        let identity = self.identity(&seen)?;
        // A seed the chain fixes wins over the rerun line's, so there's none.
        let rerun = match self.seed {
            Some(_) => None,
            None => rerun::command(
                &identity,
                settings.commands.as_deref(),
                seen.nextest.is_some(),
            ),
        };
        Ok(Run::new(
            identity,
            Seeding::of(self.seed, settings.seed),
            settings.tries(self.tries.unwrap_or(TRIES_BY_DEFAULT)),
            settings,
            shape::<D>(),
        )
        .allowing(self.allowed.clone())
        .exhaustively(self.exhaustively)
        .stateful(self.stateful)
        .threaded(self.threaded)
        .rerunning(rerun)
        .named(self.named_draws())
        .read_each(self.reads_each()))
    }

    /// Whether the attribute read a part of the check's parameters for each draw: then a draw
    /// with no name is one whose part is `_` or isn't a name (decision 190).
    fn reads_each(&self) -> bool {
        self.names.len() == self.domain.draws()
    }

    /// Each draw's name: its `.named(…)` label, else the name the attribute read for it, else
    /// none (decision 141). The attribute's names count only when there's one for each draw, as
    /// a closure taking a tuple of draws whole names none of them.
    fn named_draws(&self) -> Vec<Option<String>> {
        let labels = self.domain.labels();
        let draws = self.domain.draws();
        let read = |place: usize| {
            let names = &self.names;
            (names.len() == draws).then(|| names[place].map(String::from))?
        };
        (0..draws)
            .map(|place| {
                let label = labels.get(place).cloned().flatten();
                label.or_else(|| read(place))
            })
            .collect()
    }
}

/// A run begun: its settings, and the run, which knows who it is; or why it can't run.
pub(crate) type Begun = Result<(Settings, Run), String>;

/// `run`, a property's, panicking with its failure once it's awaited, as `.check` panics. On the
/// heap, and not an `async fn`, which would hold `run` twice, its argument and the future it awaits:
/// a debug build polls a future on the stack, and a run's is the largest there is.
fn checked(run: impl Future<Output = Result<u32, String>>) -> impl Future<Output = ()> {
    let mut run = Box::pin(run);
    poll_fn(move |cx| {
        run.as_mut().poll(cx).map(|ran| {
            if let Err(failure) = ran {
                panic!("{failure}");
            }
        })
    })
}

impl<T, D> Chain<T, D> {
    /// Which test the property runs in, as this thread and `seen` show it.
    fn identity(&self, seen: &Seen) -> Result<Identity, String> {
        let thread = std::thread::current();
        let binary = binary_id(seen, self.at.file());
        Identity::of(
            tested(thread.name()),
            self.id.as_deref(),
            binary.as_deref(),
            self.at,
        )
    }

    /// What `refused` says, a bad seed's suggesting the property's rerun line where its test's
    /// command is known (decision 63).
    pub(crate) fn reseeded(&self, refused: Refused) -> String {
        let seen = Seen::here();
        let identity = self.identity(&seen).ok();
        let nextest = seen.nextest.is_some();
        refused.said(&|commands| rerun::command(identity.as_ref()?, commands, nextest))
    }
}

/// The domains' shape, which the manifest's `domains` says and whose fingerprint marks corpus
/// entries stale: the domain's type, so changing a property's domains changes it.
// A domain will say its own shape, `integers(0..=9)`, once each can describe itself: its type
// names the domains and their element types, not yet their bounds.
fn shape<D>() -> String {
    unwritten(std::any::type_name::<D>())
}

/// `name` with each `WrittenAs<D, F>` in it read as its `D`: saying how to write a domain's values
/// changes neither what it draws nor its shape, so no corpus entry goes stale (decision 95).
fn unwritten(name: &str) -> String {
    const WRITTEN: &str = "WrittenAs<";
    let mut name = name.to_string();
    while let Some(at) = name.find(WRITTEN) {
        let open = at + WRITTEN.len();
        let Some((first, close)) = first_argument(&name[open..]) else {
            break;
        };
        let path = name[..at]
            .rfind(|c: char| !(c.is_alphanumeric() || c == '_' || c == ':'))
            .map_or(0, |before| before + 1);
        name = format!(
            "{}{}{}",
            &name[..path],
            &name[open..open + first],
            &name[open + close..]
        );
    }
    name
}

/// In `arguments`, a type's generic arguments after its `<`: where the first ends, and where the
/// `>` that closes them ends; none when nothing closes them.
fn first_argument(arguments: &str) -> Option<(usize, usize)> {
    let mut depth = 0_usize;
    let mut first = None;
    let mut previous = ' ';
    for (at, c) in arguments.char_indices() {
        match c {
            '<' | '(' | '[' => depth += 1,
            // a function pointer's arrow, `fn(u8) -> u8`
            '>' if previous == '-' => {}
            '>' if depth == 0 => return Some((first.unwrap_or(at), at + 1)),
            '>' | ')' | ']' => depth = depth.saturating_sub(1),
            ',' if depth == 0 && first.is_none() => first = Some(at),
            _ => {}
        }
        previous = c;
    }
    None
}

/// A property needs its tries' panics caught, which `panic = "abort"` can't do.
fn unwinds(abort: bool) -> Result<(), String> {
    if abort {
        return Err(
            "proptastic: this test is built with panic = \"abort\", so a failing try \
                    would end the process before proptastic could shrink or report it. Build \
                    tests to unwind: remove panic = \"abort\" from [profile.test] and \
                    [profile.dev] in Cargo.toml"
                .to_string(),
        );
    }
    Ok(())
}

/// A seed for a run that wasn't given one: a new one each run.
pub(crate) fn fresh_seed() -> u64 {
    RandomState::new().build_hasher().finish()
}

#[cfg(test)]
mod tests;
