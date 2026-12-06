//! How a property runs, read from the environment as each property starts: every `PROPTASTIC_*`
//! variable the contract's `settings` lists, the only way to set one in Rust (the `settings`
//! binding, E1). A blank one counts as not set, and one that isn't what its setting takes stops
//! the property with what it is and what it takes.
//!
//! Every setting is read and checked here, so a mistyped one is said at once; the run's core acts
//! on the seed, the tries, the profile's tries and shrinking, and the slices that write files,
//! colour or explain hold the rest until they act on them.

use std::path::PathBuf;
use std::time::Duration;

/// Tries a property makes unless its `.tries(…)` or `PROPTASTIC_TRIES` says.
pub(crate) const TRIES_BY_DEFAULT: u32 = 100;

/// Random tries in the `pr` profile, unless `PROPTASTIC_TRIES` says.
const PR_TRIES: u32 = 10;

/// How many times a property's tries the `nightly` profile makes.
const NIGHTLY_FACTOR: u32 = 10;

/// How many times each value of a shrunk counterexample is drawn afresh, unless said.
const REDRAWS_BY_DEFAULT: u32 = 20;

/// The most inputs a coverage-guided search keeps for a property, unless said.
const FUZZ_KEEP_BY_DEFAULT: u32 = 1_000;

/// How often `require` may call a share wrongly, about each label in a run, unless said: one in a
/// billion, as Haskell's QuickCheck gives its coverage check (decision 107).
pub(crate) const CERTAINTY_BY_DEFAULT: f64 = 1e-9;

/// The loosest certainty `PROPTASTIC_CERTAINTY` takes.
const CERTAINTY_AT_MOST: f64 = 0.05;

/// How much a run spends, `PROPTASTIC_PROFILE`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Profile {
    /// Each property's own tries.
    Local,
    /// A few random tries, whatever the property says, after every corpus entry.
    Pr,
    /// Ten times each property's tries, each counterexample added to the corpus.
    Nightly,
}

/// Whether what proptastic prints is in colour, `PROPTASTIC_COLOR` (decision 22).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Color {
    Auto,
    Always,
    Never,
}

/// Every setting, as the environment gave it when the property started. The run's core acts on
/// the seed, the tries and the profile; the rest wait for the slices that act on them: shrinking
/// (RL5), redraws (RL11), colour and commands (RL8), the files, corpus and mutant's run (RL9),
/// statistics and `require` (RL10) and explain (RL12).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Settings {
    pub seed: Option<u64>,
    pub tries: Option<u32>,
    pub shrink: bool,
    pub redraws: u32,
    pub profile: Profile,
    pub budget: Option<Duration>,
    pub replay: bool,
    pub dir: Option<PathBuf>,
    /// The corpus's directory; none when it's `off`.
    pub corpus: Option<PathBuf>,
    pub corpus_record: bool,
    pub corpus_rekey: bool,
    pub fuzz_keep: u32,
    pub models: PathBuf,
    pub tlc: Option<PathBuf>,
    pub statistics: bool,
    /// The most chance `require` may be wrong about a label: `PROPTASTIC_CERTAINTY`.
    pub certainty: f64,
    /// Whether a `require` share still unsure at the cap fails the property:
    /// `PROPTASTIC_INCOMPLETE=fail`.
    pub incomplete_fails: bool,
    pub color: Color,
    pub explain: bool,
    pub agent: bool,
    pub commands: Option<String>,
    pub events: bool,
    pub log: Option<PathBuf>,
    pub mutant: Option<String>,
    pub corpus_matrix: Option<PathBuf>,
    /// How wide a failure's lines may be before its facts stack: `COLUMNS`, else 100.
    pub width: usize,
    /// The search `fuzz` armed in this process, if it armed one (R15).
    pub fuzz: Option<Arming>,
}

/// How `fuzz` arms one property in a test binary for a coverage-guided search (decision 69, R15):
/// through the environment of the process it starts, as there's no worker in it to call. Not a
/// setting a person sets: `fuzz` sets these on the one process it runs a property's test in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Arming {
    /// `PROPTASTIC_FUZZ`: the property's id, as the manifest has it; only its check searches.
    pub property: String,
    /// `PROPTASTIC_FUZZ_SEED`: the seed of the search's changes, a fresh one unless said.
    pub seed: Option<u64>,
}

impl Settings {
    /// The settings in this process's environment.
    pub(crate) fn from_env() -> Result<Self, String> {
        Self::read(&|name| std::env::var_os(name).map(|value| value.to_string_lossy().into()))
    }

    /// The settings `lookup` gives, a variable's name to its value.
    pub(crate) fn read(lookup: &dyn Fn(&str) -> Option<String>) -> Result<Self, String> {
        let said = Said(lookup);
        let profile = said.profile()?;
        Ok(Self {
            seed: said.seed()?,
            tries: said.whole("PROPTASTIC_TRIES", "how many tries each property makes")?,
            shrink: said.unless_false("PROPTASTIC_SHRINK"),
            redraws: said
                .whole("PROPTASTIC_REDRAWS", REDRAWS)?
                .unwrap_or(REDRAWS_BY_DEFAULT),
            profile,
            budget: said.budget()?,
            replay: said.unless_false("PROPTASTIC_REPLAY"),
            dir: said.path("PROPTASTIC_DIR"),
            corpus: said.corpus(),
            corpus_record: said
                .boolean(
                    "PROPTASTIC_CORPUS_RECORD",
                    "whether each failing input is added to the corpus",
                )?
                .unwrap_or(profile == Profile::Nightly),
            corpus_rekey: said
                .boolean("PROPTASTIC_CORPUS_REKEY", REKEY)?
                .unwrap_or(false),
            fuzz_keep: said
                .whole("PROPTASTIC_FUZZ_KEEP", FUZZ_KEEP)?
                .unwrap_or(FUZZ_KEEP_BY_DEFAULT),
            models: said
                .path("PROPTASTIC_MODELS")
                .unwrap_or_else(|| "models".into()),
            tlc: said.path("PROPTASTIC_TLC"),
            statistics: said.on("PROPTASTIC_STATISTICS"),
            certainty: said.certainty()?,
            incomplete_fails: said
                .one_of(
                    "PROPTASTIC_INCOMPLETE",
                    &[("report", false), ("fail", true)],
                    INCOMPLETE,
                )?
                .unwrap_or(false),
            color: said.color()?,
            explain: said.on("PROPTASTIC_EXPLAIN"),
            agent: said.on("PROPTASTIC_AGENT"),
            commands: said.text("PROPTASTIC_COMMANDS"),
            events: said.unless_false("PROPTASTIC_EVENTS"),
            log: said.path("PROPTASTIC_LOG"),
            mutant: said.text("PROPTASTIC_MUTANT"),
            corpus_matrix: said.path("PROPTASTIC_CORPUS_MATRIX"),
            width: crate::report::width(lookup("COLUMNS").as_deref()),
            fuzz: said.arming()?,
        })
    }

    /// The tries a property whose chain says `chain` makes: `PROPTASTIC_TRIES` over the profile's,
    /// which are the chain's, ten for `pr`, or ten times the chain's for `nightly`.
    pub(crate) fn tries(&self, chain: u32) -> u32 {
        self.tries.unwrap_or(match self.profile {
            Profile::Local => chain,
            Profile::Pr => PR_TRIES,
            Profile::Nightly => chain.saturating_mul(NIGHTLY_FACTOR),
        })
    }
}

const REDRAWS: &str = "how many times each value is drawn afresh, or 0 for none";
const FUZZ_KEEP: &str = "the most inputs a search keeps for a property, or 0 for none";
const INCOMPLETE: &str = "what a property does with a share require can't tell";
const REKEY: &str = "whether stale corpus entries that still decode are written again";

/// The environment as a lookup, read as the settings take their values.
struct Said<'a>(&'a dyn Fn(&str) -> Option<String>);

impl Said<'_> {
    /// The variable's value, unless it's unset or blank.
    fn text(&self, name: &str) -> Option<String> {
        (self.0)(name).filter(|value| !value.trim().is_empty())
    }

    fn path(&self, name: &str) -> Option<PathBuf> {
        self.text(name).map(PathBuf::from)
    }

    /// On unless it says `false`.
    fn unless_false(&self, name: &str) -> bool {
        self.text(name).is_none_or(|value| value != "false")
    }

    /// On when it says `1`, `true` or `on`; off otherwise.
    fn on(&self, name: &str) -> bool {
        self.text(name)
            .is_some_and(|value| matches!(value.as_str(), "1" | "true" | "on"))
    }

    fn whole(&self, name: &str, concept: &str) -> Result<Option<u32>, String> {
        self.text(name)
            .map(|value| {
                plain_number(&value).ok_or_else(|| refused(name, &value, "a whole number", concept))
            })
            .transpose()
    }

    fn boolean(&self, name: &str, concept: &str) -> Result<Option<bool>, String> {
        self.one_of(name, &[("true", true), ("false", false)], concept)
    }

    /// One of `words`, each a value and what it means.
    fn one_of<T: Copy>(
        &self,
        name: &str,
        words: &[(&str, T)],
        concept: &str,
    ) -> Result<Option<T>, String> {
        let Some(value) = self.text(name) else {
            return Ok(None);
        };
        let meant = words.iter().find(|(word, _)| *word == value);
        meant.map(|(_, meaning)| Some(*meaning)).ok_or_else(|| {
            let names: Vec<&str> = words.iter().map(|(word, _)| *word).collect();
            refused(name, &value, &listed(&names), concept)
        })
    }

    fn profile(&self) -> Result<Profile, String> {
        let words = [
            ("local", Profile::Local),
            ("pr", Profile::Pr),
            ("nightly", Profile::Nightly),
        ];
        let profile = self.one_of("PROPTASTIC_PROFILE", &words, "how much a run spends")?;
        Ok(profile.unwrap_or(Profile::Local))
    }

    fn color(&self) -> Result<Color, String> {
        let words = [
            ("auto", Color::Auto),
            ("always", Color::Always),
            ("never", Color::Never),
        ];
        let concept = "whether what proptastic prints is in colour";
        Ok(self
            .one_of("PROPTASTIC_COLOR", &words, concept)?
            .unwrap_or(Color::Auto))
    }

    /// A directory, or none for `off`; `.proptastic/corpus` unless said.
    fn corpus(&self) -> Option<PathBuf> {
        match self.text("PROPTASTIC_CORPUS") {
            Some(value) if value == "off" => None,
            Some(value) => Some(value.into()),
            None => Some(PathBuf::from(".proptastic").join("corpus")),
        }
    }

    fn budget(&self) -> Result<Option<Duration>, String> {
        self.text("PROPTASTIC_BUDGET")
            .map(|value| {
                duration(&value).ok_or_else(|| {
                    let takes = "a duration: 500ms, 2s, 1m or 1h";
                    refused(
                        "PROPTASTIC_BUDGET",
                        &value,
                        takes,
                        "the most time a property may spend trying",
                    )
                })
            })
            .transpose()
    }

    /// A chance above 0 and at most 0.05, `1e-9` unless said.
    fn certainty(&self) -> Result<f64, String> {
        let Some(value) = self.text("PROPTASTIC_CERTAINTY") else {
            return Ok(CERTAINTY_BY_DEFAULT);
        };
        value
            .parse::<f64>()
            .ok()
            .filter(|chance| *chance > 0.0 && *chance <= CERTAINTY_AT_MOST)
            .ok_or_else(|| {
                refused(
                    "PROPTASTIC_CERTAINTY",
                    &value,
                    "a chance above 0 and at most 0.05",
                    "how often a require call may be wrong, such as 1e-9",
                )
            })
    }

    fn seed(&self) -> Result<Option<u64>, String> {
        self.seed_of("PROPTASTIC_SEED")
    }

    fn seed_of(&self, name: &str) -> Result<Option<u64>, String> {
        self.text(name)
            .map(|value| parse_seed(&value).ok_or_else(|| bad_seed(name, &value)))
            .transpose()
    }

    /// The search `PROPTASTIC_FUZZ` arms, with its seed.
    fn arming(&self) -> Result<Option<Arming>, String> {
        let seed = self.seed_of("PROPTASTIC_FUZZ_SEED")?;
        Ok(self.text("PROPTASTIC_FUZZ").map(|property| Arming {
            property: property.trim().to_string(),
            seed,
        }))
    }
}

/// What a setting's error says: what it is, what it takes, and what it's for.
fn refused(name: &str, value: &str, takes: &str, concept: &str) -> String {
    format!("proptastic: {name} is {value}, and takes {takes}: {concept}")
}

/// `a`, `a or b`, `a, b or c`.
fn listed(words: &[&str]) -> String {
    match words {
        [] => String::new(),
        [only] => (*only).to_string(),
        [rest @ .., last] => format!("{} or {last}", rest.join(", ")),
    }
}

/// ASCII digits, no sign, that fit in 32 bits.
fn plain_number(value: &str) -> Option<u32> {
    digits(value).and_then(|number| u32::try_from(number).ok())
}

/// `500ms`, `2s`, `1m` or `1h`.
fn duration(value: &str) -> Option<Duration> {
    let (amount, seconds_each) = if let Some(amount) = value.strip_suffix("ms") {
        return digits(amount).map(Duration::from_millis);
    } else if let Some(amount) = value.strip_suffix('s') {
        (amount, 1)
    } else if let Some(amount) = value.strip_suffix('m') {
        (amount, 60)
    } else {
        (value.strip_suffix('h')?, 3_600)
    };
    digits(amount)?
        .checked_mul(seconds_each)
        .map(Duration::from_secs)
}

/// ASCII digits, no sign, that fit in 64 bits.
fn digits(value: &str) -> Option<u64> {
    let plain = !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit());
    plain.then(|| value.parse().ok()).flatten()
}

/// A seed as a failure prints it, `0x5eed`: `0x` and 1 to 16 hex digits (decision 11).
pub(crate) fn parse_seed(said: &str) -> Option<u64> {
    let text = said.trim();
    let hex = text
        .strip_prefix("0x")
        .or_else(|| text.strip_prefix("0X"))?;
    let plain = (1..=16).contains(&hex.len()) && hex.bytes().all(|b| b.is_ascii_hexdigit());
    plain.then(|| u64::from_str_radix(hex, 16).ok()).flatten()
}

/// What a bad seed's error says: what was given, why it isn't a seed, and the line to use; for a
/// bare number, its hex form too, in case it was meant as decimal.
fn bad_seed(name: &str, said: &str) -> String {
    let hex = (1..=16).contains(&said.len()) && said.bytes().all(|b| b.is_ascii_hexdigit());
    let fix = if hex {
        format!("0x{}", said.to_ascii_lowercase())
    } else {
        "0x5eed".to_string()
    };
    let mut out = format!(
        "proptastic: {name} is {said}, which isn't a seed. Seeds are 0x and hex digits, as \
         failures print them.\n  {name}={fix}"
    );
    let decimal = said.len() <= 19 && said.bytes().all(|b| b.is_ascii_digit());
    if let Some(number) = decimal.then(|| said.parse::<u64>().ok()).flatten() {
        out.push_str(&format!("\n  (or {number:#x}, if {said} was decimal)"));
    }
    out
}

#[cfg(test)]
mod tests;
