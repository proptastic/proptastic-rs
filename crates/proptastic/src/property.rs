//! The chain: `for_all(domain)`, then `.example`, `.examples`, `.via`, `.tries`, `.seed` and `.id`
//! in any order, and `.check`, which runs the property there and then: its examples first, then
//! its random tries, each drawn from a stream keyed on the run's seed and the test's name.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::panic::Location;

use crate::attempt::{CheckResult, Outcome, attempt};
use crate::identity::{Identity, checked_id};
use crate::settings::{Settings, TRIES_BY_DEFAULT};
use crate::source::{SplitMix64, mixed};
use crate::{Domain, IntoDomain, Source};

/// At most this many discarded tries per try asked for before the property gives up.
const DISCARDS_PER_TRY: u32 = 10;

/// Mixed into the run's seed for its random stream.
const STREAM: u64 = 0x012E_7177;

/// Starts a property over a domain, a range, or a tuple of them for several draws at once:
/// `for_all((names, ages))` hands its check `(name, age)`. Nothing runs until `.check(…)`.
///
/// It keeps where it was called, the property's `at` in the files proptastic writes.
#[track_caller]
pub fn for_all<T, I: IntoDomain<T>>(domain: I) -> Property<T, I::Domain> {
    Property {
        domain: domain.into_domain(),
        examples: Vec::new(),
        tries: TRIES_BY_DEFAULT,
        seed: None,
        id: None,
        at: Location::caller(),
    }
}

/// A property, made by [`for_all`]: nothing runs until `.check(…)`.
#[must_use = "a property runs only when you call .check(…)"]
pub struct Property<T, D> {
    domain: D,
    examples: Vec<Example<T>>,
    tries: u32,
    seed: Option<u64>,
    id: Option<String>,
    at: &'static Location<'static>,
}

/// An input pinned with `.example(…)`, and where it came from if `.via(…)` said.
struct Example<T> {
    value: T,
    via: Option<String>,
}

impl<T, D: Domain<T>> Property<T, D> {
    /// Pins an input, run before the random tries: examples run in order, don't count toward the
    /// tries, and are never shrunk (decision 5). Several draws pin a tuple, `.example((0, 1))`.
    pub fn example(mut self, value: T) -> Self {
        self.examples.push(Example { value, via: None });
        self
    }

    /// Pins each of `values`, as `.example(…)` pins one.
    pub fn examples(mut self, values: impl IntoIterator<Item = T>) -> Self {
        let pinned = values.into_iter().map(|value| Example { value, via: None });
        self.examples.extend(pinned);
        self
    }

    /// Says where the example before it came from, `.via("issue 123")`: shown if it fails.
    #[track_caller]
    pub fn via(mut self, text: impl Into<String>) -> Self {
        match self.examples.last_mut() {
            Some(last) => last.via = Some(text.into()),
            None => panic!(
                "proptastic: .via(…) says where an example came from: put it after .example(…)"
            ),
        }
        self
    }

    /// How many random tries to make after the examples: 100 unless said, and
    /// `PROPTASTIC_TRIES` wins over it.
    pub fn tries(mut self, tries: u32) -> Self {
        self.tries = tries;
        self
    }

    /// The seed the random tries are drawn from, `.seed(0x5eed)`: it wins over `PROPTASTIC_SEED`
    /// (decision 11).
    pub fn seed(mut self, seed: u64) -> Self {
        self.seed = Some(seed);
        self
    }

    /// The property's own name, `.id("total_never_negative")`: letters, digits, `.`, `_` and `-`.
    /// A property needs one where no test's name can be seen, in a doctest, a `harness = false`
    /// test or a thread the test started; there its stream and files are keyed on it.
    #[track_caller]
    pub fn id(mut self, id: &str) -> Self {
        if let Err(refused) = checked_id(id) {
            panic!("{refused}");
        }
        self.id = Some(id.to_string());
        self
    }

    /// Runs the property now: the examples, then the random tries, each handing `check` a value
    /// drawn from the domain. A try fails when `check` panics, as an assertion does, or returns an
    /// `Err`; then the property panics with the assertion's message, a blank line, and the line
    /// that says which property failed, after how many tries and from which seed.
    #[track_caller]
    pub fn check<R: CheckResult>(self, check: impl FnMut(T) -> R) {
        if let Err(failure) = self.run(Settings::from_env(), check) {
            panic!("{failure}");
        }
    }

    /// The property run under `settings`: what it failed with, if it did.
    fn run<R: CheckResult>(
        self,
        settings: Result<Settings, String>,
        mut check: impl FnMut(T) -> R,
    ) -> Result<(), String> {
        unwinds(cfg!(panic = "abort"))?;
        let settings = settings?;
        let thread = std::thread::current();
        let identity = Identity::of(thread.name(), self.id.as_deref(), self.at)?;
        let run = Run {
            seed: self.seed.or(settings.seed).unwrap_or_else(fresh_seed),
            tries: settings.tries(self.tries),
            identity,
        };
        run.examples(self.examples, &mut check)?;
        run.tries(&self.domain, &mut check)
    }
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
fn fresh_seed() -> u64 {
    RandomState::new().build_hasher().finish()
}

/// The random tries so far: those that passed, and those an assumption discarded.
#[derive(Default)]
struct Count {
    tried: u32,
    discarded: u32,
}

/// One run of a property: who it is, its seed and how many tries it makes.
struct Run {
    identity: Identity,
    seed: u64,
    tries: u32,
}

impl Run {
    fn examples<T, R: CheckResult>(
        &self,
        examples: Vec<Example<T>>,
        check: &mut impl FnMut(T) -> R,
    ) -> Result<(), String> {
        let count = examples.len();
        for (index, Example { value, via }) in examples.into_iter().enumerate() {
            if let Outcome::Failed(message) = attempt(|| check(value)) {
                let via = via.map_or_else(String::new, |via| format!(" (via {via:?})"));
                let header = format!(
                    "{} failed on example {} of {}{via}",
                    self.identity.name,
                    grouped(index as u64 + 1),
                    grouped(count as u64),
                );
                return Err(failure(&message, &header));
            }
        }
        Ok(())
    }

    fn tries<T, R: CheckResult>(
        &self,
        domain: &impl Domain<T>,
        check: &mut impl FnMut(T) -> R,
    ) -> Result<(), String> {
        let mut stream = SplitMix64(stream_seed(self.seed, &self.identity.name));
        let mut count = Count::default();
        while count.tried < self.tries {
            let mut source = Source::random(stream.next());
            let outcome = attempt(|| check(source.draw(domain)));
            self.count(outcome, &mut count)?;
        }
        Ok(())
    }

    /// Counts a random try: passed, discarded, or failed, which ends the run with its failure, as
    /// too many discarded tries end it with giving up.
    fn count(&self, outcome: Outcome, count: &mut Count) -> Result<(), String> {
        match outcome {
            Outcome::Passed => count.tried += 1,
            Outcome::Discarded => {
                count.discarded += 1;
                if count.discarded > self.tries.saturating_mul(DISCARDS_PER_TRY) {
                    return Err(self.gave_up(count.discarded, count.tried));
                }
            }
            Outcome::Failed(message) => {
                let header = format!(
                    "{} failed after {} (seed {:#x})",
                    self.identity.name,
                    counted(u64::from(count.tried) + 1, "try", "tries"),
                    self.seed
                );
                return Err(failure(&message, &header));
            }
        }
        Ok(())
    }

    /// The error for a property whose assumptions discarded nearly every try.
    fn gave_up(&self, discarded: u32, checked: u32) -> String {
        let total = u64::from(discarded) + u64::from(checked);
        let percent = (100 * u64::from(discarded) + total / 2) / total;
        let were = if checked == 1 { "was" } else { "were" };
        format!(
            "proptastic: {} gave up after {}: assume rejected {percent}% of them ({}), so only {} \
             {were} checked.\nBuild values that meet it, in place of discarding the rest: combine \
             domains so every value qualifies, as in\n  for_all(domain_of((integers(), \
             integers()), |(a, b)| (a.min(b), a.max(b))))",
            self.identity.name,
            counted(total, "try", "tries"),
            grouped(u64::from(discarded)),
            grouped(u64::from(checked)),
        )
    }
}

/// The random stream for `seed`, keyed on the test's name: the two mixed, so seeds a few apart
/// draw unrelated streams, and two tests of one name draw the same (decision 12).
fn stream_seed(seed: u64, name: &str) -> u64 {
    mixed(mixed(seed ^ STREAM).wrapping_add(fnv1a(name)))
}

/// FNV-1a, 64 bits: a name's hash that's the same on every platform and toolchain.
fn fnv1a(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// The panic's text: the assertion's message, untouched but for the blank lines at its ends, a
/// blank line, then the header (decision 13).
fn failure(message: &str, header: &str) -> String {
    let lines: Vec<&str> = message.lines().collect();
    let first = lines.iter().position(|line| !line.trim().is_empty());
    let last = lines.iter().rposition(|line| !line.trim().is_empty());
    match first.zip(last) {
        Some((first, last)) => format!("{}\n\n{header}", lines[first..=last].join("\n")),
        None => header.to_string(),
    }
}

/// `1 try`, `12 tries`, `1,000 tries` (decision 21).
fn counted(count: u64, one: &str, many: &str) -> String {
    let word = if count == 1 { one } else { many };
    format!("{} {word}", grouped(count))
}

/// A count with its thousands grouped: `1,234,567`.
fn grouped(count: u64) -> String {
    let digits = count.to_string();
    let mut out = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index) % 3 == 0 {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

#[cfg(test)]
mod tests;
