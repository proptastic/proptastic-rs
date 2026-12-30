//! How a property runs, read from the environment as each property starts: every `PROPTASTIC_*`
//! variable the contract's `settings` lists, the only way to set one in Rust (the `settings`
//! binding, E1). A blank one counts as not set, and one that isn't what its setting takes stops
//! the property with what it is and what it takes.
//!
//! Every setting is read and checked here, so a mistyped one is said at once; the run's core acts
//! on the seed, the tries, the profile's tries and shrinking, and the slices that write files,
//! colour or explain hold the rest until they act on them. Whether the output is coloured is
//! settled here too ([`crate::colour`]), as it depends on the environment and the terminal.

use std::io::IsTerminal;
use std::path::PathBuf;

use proptastic_files::token::Token;

use crate::rerun::Shaping;
use crate::search::armed::Arming;
use std::time::Duration;

/// Tries a property makes unless its `.tries(…)` or `PROPTASTIC_TRIES` says.
pub(crate) const TRIES_BY_DEFAULT: u32 = 100;

/// A stateful property's tries for each step it can take, unless its `.tries(…)` or
/// `PROPTASTIC_TRIES` says (decision 185): a bug needs its steps in an order, and the tries that
/// takes grow with the steps there are to pick from.
pub(crate) const TRIES_FOR_EACH_STEP: u32 = 500;

/// The fewest tries a stateful property makes unless it says: steps of an enum are one step.
pub(crate) const STATEFUL_TRIES_AT_LEAST: u32 = 1_000;

/// The tries a stateful property with `steps` steps to pick from makes unless it says: 500 for
/// each, and at least 1,000 (decision 185).
pub(crate) fn stateful_tries(steps: usize) -> u32 {
    let steps = u32::try_from(steps).unwrap_or(u32::MAX);
    STATEFUL_TRIES_AT_LEAST.max(TRIES_FOR_EACH_STEP.saturating_mul(steps))
}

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
    /// The one input to run, in place of every other, when `PROPTASTIC_REPLAY` is a replay token.
    pub token: Option<Token>,
    pub dir: Option<PathBuf>,
    /// The corpus's directory; none when it's `off`.
    pub corpus: Option<PathBuf>,
    pub corpus_record: bool,
    pub corpus_rekey: bool,
    pub fuzz_keep: u32,
    pub models: PathBuf,
    pub tlc: Option<PathBuf>,
    /// Whether a property whose Lean model can't start is skipped rather than failed:
    /// `PROPTASTIC_MODEL_UNAVAILABLE_SKIP`, on unless `CI` is set (decision 179).
    pub model_unavailable_skip: bool,
    pub statistics: bool,
    /// Whether every failure on an input prints its replay token: `PROPTASTIC_TOKENS`.
    pub tokens: bool,
    /// The most chance `require` may be wrong about a label: `PROPTASTIC_CERTAINTY`.
    pub certainty: f64,
    /// Whether a `require` share still unsure at the cap fails the property:
    /// `PROPTASTIC_INCOMPLETE=fail`.
    pub incomplete_fails: bool,
    /// Whether a whole number at its type's bound or near a power of two is written by name or in
    /// hex, rather than in decimal as any other: `PROPTASTIC_NUMBERS` (decision 206).
    pub names_numbers: bool,
    pub color: Color,
    /// Whether what proptastic prints is painted, as `color` and the place say.
    pub colours: bool,
    pub explain: bool,
    pub agent: bool,
    pub commands: Option<String>,
    pub events: bool,
    pub log: Option<PathBuf>,
    pub mutant: Option<String>,
    pub corpus_matrix: Option<PathBuf>,
    /// The settings that shaped the run, which its rerun line keeps (decision 142).
    pub shaping: Shaping,
    /// How wide a failure's lines may be before its facts stack: `COLUMNS`, else 100.
    pub width: usize,
    /// The search `fuzz` armed in this process, if it armed one (R15): not a setting, so read
    /// apart from them, by [`Arming::read`].
    pub fuzz: Option<Arming>,
}

impl Settings {
    /// The settings in this process's environment, its stdout a terminal or not.
    pub(crate) fn from_env() -> Result<Self, Refused> {
        let lookup =
            |name: &str| std::env::var_os(name).map(|value| value.to_string_lossy().into());
        let settings = Self::checked(&lookup, std::io::stdout().is_terminal())?;
        let fuzz = Arming::read(&lookup)?;
        Ok(Self {
            // A search is what `fuzz` asked this process for, whatever its environment holds.
            token: settings.token.filter(|_| fuzz.is_none()),
            fuzz,
            ..settings
        })
    }

    /// The settings `lookup` gives, a variable's name to its value, with no terminal; a bad seed's
    /// error suggests the seed's variable alone.
    #[cfg(test)]
    pub(crate) fn read(lookup: &dyn Fn(&str) -> Option<String>) -> Result<Self, String> {
        Self::checked(lookup, false).map_err(|refused| refused.said(&|_| None))
    }

    /// The settings `lookup` gives, `terminal` saying whether the test's stdout is a terminal.
    pub(crate) fn checked(
        lookup: &dyn Fn(&str) -> Option<String>,
        terminal: bool,
    ) -> Result<Self, Refused> {
        let said = Said(lookup);
        let profile = said.profile()?;
        let color = said.color()?;
        let reading = said.on("PROPTASTIC_AGENT") || said.text("PROPTASTIC_MUTANT").is_some();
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
            token: said.token()?,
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
            model_unavailable_skip: said.model_unavailable_skip()?,
            statistics: said.on("PROPTASTIC_STATISTICS"),
            tokens: said.on("PROPTASTIC_TOKENS"),
            certainty: said.certainty()?,
            incomplete_fails: said
                .one_of(
                    "PROPTASTIC_INCOMPLETE",
                    &[("report", false), ("fail", true)],
                    INCOMPLETE,
                )?
                .unwrap_or(false),
            names_numbers: said.names_numbers()?,
            color,
            colours: crate::colour::on(color, lookup, reading, terminal),
            explain: said.on("PROPTASTIC_EXPLAIN"),
            agent: said.on("PROPTASTIC_AGENT"),
            commands: said.text("PROPTASTIC_COMMANDS"),
            events: said.unless_false("PROPTASTIC_EVENTS"),
            log: said.path("PROPTASTIC_LOG"),
            mutant: said.text("PROPTASTIC_MUTANT"),
            corpus_matrix: said.path("PROPTASTIC_CORPUS_MATRIX"),
            shaping: Shaping::read(lookup),
            width: crate::report::width(lookup("COLUMNS").as_deref()),
            fuzz: None,
        })
    }

    /// The tries a property whose chain says `chain` makes: `PROPTASTIC_TRIES` over the profile's,
    /// which are the chain's, or ten times the chain's for `nightly`.
    pub(crate) fn tries(&self, chain: u32) -> u32 {
        self.tries.unwrap_or(match self.profile {
            Profile::Local | Profile::Pr => chain,
            Profile::Nightly => chain.saturating_mul(NIGHTLY_FACTOR),
        })
    }
}

const REDRAWS: &str = "how many times each value is drawn afresh, or 0 for none";
const FUZZ_KEEP: &str = "the most inputs a search keeps for a property, or 0 for none";
const INCOMPLETE: &str = "what a property does with a share require can't tell";
const NUMBERS: &str =
    "how a failure writes a whole number at its type's bound or near a power of two";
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

    /// The replay token `PROPTASTIC_REPLAY` is, if it means to be one; refused when it isn't whole,
    /// as a token cut short would be another input's (decision 226).
    fn token(&self) -> Result<Option<Token>, String> {
        let said = self.text("PROPTASTIC_REPLAY");
        let Some(said) = said.filter(|said| Token::looks_like(said)) else {
            return Ok(None);
        };
        Token::parse(&said).map(Some).ok_or_else(|| {
            format!(
                "proptastic: PROPTASTIC_REPLAY is {said}, which isn't a whole replay token: copy \
                 all of it from the failure's replay line, pt1_ and what follows"
            )
        })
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

    /// `on` or `off`; unless said, on, but off where `CI` is set, so a pipeline can't pass with a
    /// model unchecked (decision 179).
    fn model_unavailable_skip(&self) -> Result<bool, String> {
        let words = [("on", true), ("off", false)];
        let said = self.one_of(
            "PROPTASTIC_MODEL_UNAVAILABLE_SKIP",
            &words,
            "whether a property whose Lean model can't start is skipped rather than failed",
        )?;
        Ok(said.unwrap_or_else(|| self.text("CI").is_none()))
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

    fn names_numbers(&self) -> Result<bool, String> {
        let words = [("named", true), ("decimal", false)];
        let named = self.one_of("PROPTASTIC_NUMBERS", &words, NUMBERS)?;
        Ok(named.unwrap_or(true))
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
                duration(value.trim()).ok_or_else(|| {
                    let takes = "a duration: 500ms, 2s, 1m, 1h or PT2S";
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

    /// The seed, or, when it isn't one, what was said and the commands its error suggests a line
    /// in.
    fn seed(&self) -> Result<Option<u64>, Refused> {
        let refused = |value: &str| Refused::Seed {
            said: value.to_string(),
            commands: self.text("PROPTASTIC_COMMANDS"),
            shaping: Shaping::read(self.0),
        };
        self.text("PROPTASTIC_SEED")
            .map(|value| parse_seed(&value).ok_or_else(|| refused(&value)))
            .transpose()
    }
}

/// Why the settings were refused: a setting that isn't what it takes; or a seed that isn't one,
/// what was said and `PROPTASTIC_COMMANDS`, so its error can suggest the property's rerun line
/// (decision 63) once the property is known.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Refused {
    Said(String),
    Seed {
        said: String,
        commands: Option<String>,
        shaping: Shaping,
    },
}

impl From<String> for Refused {
    fn from(said: String) -> Self {
        Self::Said(said)
    }
}

impl Refused {
    /// What the error says, a bad seed's suggesting the line `command` gives for its
    /// `PROPTASTIC_COMMANDS`, the property's command without its seed, or the seed's variable
    /// alone where there's none.
    pub(crate) fn said(self, command: &dyn Fn(Option<&str>) -> Option<String>) -> String {
        match self {
            Self::Said(said) => said,
            Self::Seed {
                said,
                commands,
                shaping,
            } => bad_seed(&said, command(commands.as_deref()).as_deref(), &shaping),
        }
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

/// `500ms`, `2s`, `1m` or `1h`, or ISO-8601's `PT2S`, as Java takes a budget.
fn duration(value: &str) -> Option<Duration> {
    proptastic_files::duration::read(value)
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

/// What a bad seed's error says: what was given, why it isn't a seed, and the line to use, the
/// `command` that reruns the property with the seed when there is one; for a bare number, its hex
/// form too, in case it was meant as decimal.
fn bad_seed(said: &str, command: Option<&str>, shaping: &Shaping) -> String {
    let hex = (1..=16).contains(&said.len()) && said.bytes().all(|b| b.is_ascii_hexdigit());
    let fix = if hex {
        format!("0x{}", said.to_ascii_lowercase())
    } else {
        "0x5eed".to_string()
    };
    let line = command.map_or_else(
        || format!("PROPTASTIC_SEED={fix}"),
        |command| crate::rerun::line(command, &fix, shaping),
    );
    let mut out = format!(
        "proptastic: PROPTASTIC_SEED is {said}, which isn't a seed. Seeds are 0x and hex digits, \
         as failures print them.\n  {line}"
    );
    let decimal = said.len() <= 19 && said.bytes().all(|b| b.is_ascii_digit());
    if let Some(number) = decimal.then(|| said.parse::<u64>().ok()).flatten() {
        out.push_str(&format!("\n  (or {number:#x}, if {said} was decimal)"));
    }
    out
}

#[cfg(test)]
mod tests;
