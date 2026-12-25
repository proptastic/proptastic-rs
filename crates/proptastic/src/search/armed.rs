//! A search `fuzz` armed in this process (R15): the environment names the property and the seed,
//! and the process speaks protocol 1's answers to a search (decision 70) on its stdout, one line
//! each, its fields separated by tabs: `STARTED`, or `NOT-READY` when it can't search; `PROGRESS`
//! about each second; then `FOUND`, `SEARCHED` or `ERROR`. A `STOP` line on its stdin ends the
//! search early, as its time running out would. Written straight to the process's stdout, these
//! lines are never captured with a test's own output.

use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use proptastic_files::fuzz;

use super::Progress;
use super::hang::{self, LIMIT, Watched};
use super::probes::{Probes, Sancov};
use crate::identity::Identity;
use crate::place::proptastic_dir;
use crate::property::fresh_seed;
use crate::settings::{Settings, parse_seed};
use crate::source_line;

/// Why a binary with no counters can't search, as `NOT-READY` says it.
pub(crate) const NO_COUNTERS: &str = "the test binary has no coverage counters: it was built \
                                      without proptastic's coverage wrapper";

/// How `fuzz` arms one property in a test binary for a coverage-guided search (decision 69, R15):
/// through the environment of the process it starts, as there's no worker in it to call. Not a
/// setting a person sets: `fuzz` sets these on the one process it runs a property's test in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Arming {
    /// `PROPTASTIC_FUZZ`: the property's id, as the manifest has it; only its check searches.
    pub property: String,
    /// `PROPTASTIC_FUZZ_SEED`: the seed of the search's changes, a fresh one unless said.
    pub seed: Option<u64>,
    /// `PROPTASTIC_FUZZ_INPUT_LIMIT`, milliseconds: how long one input may run before it hangs.
    pub limit: Duration,
}

impl Arming {
    /// The search `lookup`'s `PROPTASTIC_FUZZ` arms, with its seed; a blank one counts as not set,
    /// and a seed that isn't one is refused, as `PROPTASTIC_SEED`'s is.
    pub(crate) fn read(lookup: &dyn Fn(&str) -> Option<String>) -> Result<Option<Self>, String> {
        let said = |name: &str| lookup(name).filter(|value| !value.trim().is_empty());
        let seed = said(SEED)
            .map(|value| {
                parse_seed(&value).ok_or_else(|| {
                    format!(
                        "proptastic: {SEED} is {value}, which isn't a seed. Seeds are 0x and hex \
                         digits, as failures print them.\n  {SEED}=0x5eed"
                    )
                })
            })
            .transpose()?;
        let limit = said("PROPTASTIC_FUZZ_INPUT_LIMIT")
            .and_then(|millis| millis.trim().parse().ok())
            .map_or(LIMIT, Duration::from_millis);
        Ok(said("PROPTASTIC_FUZZ").map(|property| Self {
            property: property.trim().to_string(),
            seed,
            limit,
        }))
    }
}

/// The variable that seeds an armed search.
const SEED: &str = "PROPTASTIC_FUZZ_SEED";

/// Where a search's answers go, and whether it's been told to stop.
pub(crate) trait Answers {
    /// One answer: its fields, a tab between each.
    fn say(&self, fields: &[&str]);
    /// Whether the search has been told to stop.
    fn stopping(&self) -> bool;
}

/// The process's stdout, and a `STOP` on its stdin.
pub(crate) struct Stdio {
    stop: Arc<AtomicBool>,
    /// Whether an answer has been said: the first starts on a line of its own, as libtest may
    /// have left `test … ` on the line before the test runs.
    said: AtomicBool,
}

impl Stdio {
    /// Answers on stdout, with a thread that reads stdin for `STOP`.
    pub(crate) fn listening() -> Self {
        Self::listening_to(std::io::BufReader::new(std::io::stdin()))
    }

    /// Answers on stdout, with a thread that reads `input` for `STOP`.
    pub(crate) fn listening_to(input: impl BufRead + Send + 'static) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let told = Arc::clone(&stop);
        let _ = std::thread::Builder::new()
            .name("proptastic-fuzz-stop".into())
            .spawn(move || stopped(input, &told));
        Self {
            stop,
            said: AtomicBool::new(false),
        }
    }
}

/// Reads `lines` until a `STOP`, which sets `stop`.
pub(crate) fn stopped(lines: impl BufRead, stop: &AtomicBool) {
    for line in lines.lines().map_while(Result::ok) {
        if line.trim() == "STOP" {
            stop.store(true, Ordering::Relaxed);
            return;
        }
    }
}

/// An answer's line: its fields, a tab between each, on a line of its own when it's the `first`.
pub(crate) fn answer(first: bool, fields: &[&str]) -> String {
    let start = if first { "\n" } else { "" };
    format!("{start}{}\n", fields.join("\t"))
}

impl Answers for Stdio {
    fn say(&self, fields: &[&str]) {
        let first = !self.said.swap(true, Ordering::Relaxed);
        let mut out = std::io::stdout().lock();
        let line = answer(first, fields);
        let _ = out.write_all(line.as_bytes()).and_then(|()| out.flush());
    }

    fn stopping(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }
}

/// A search armed for one property: its seed, how long and how many tries it may take, where it
/// keeps what it kept and how many, and where it reads coverage and answers.
pub(crate) struct Armed {
    pub property: String,
    pub seed: u64,
    /// `PROPTASTIC_BUDGET`; none searches until it's stopped.
    pub budget: Option<Duration>,
    /// `PROPTASTIC_TRIES`, when said: the search stops after this many.
    pub most: Option<u64>,
    /// `PROPTASTIC_FUZZ_KEEP`.
    pub keep: usize,
    /// The fuzz-only area's root, `.proptastic/fuzz`.
    pub root: PathBuf,
    pub probes: Box<dyn Probes>,
    pub answers: Box<dyn Answers>,
    /// What it runs, timed, so an input that hangs is named; none in a test's search.
    pub watched: Option<Arc<Watched>>,
}

impl Armed {
    /// The search `fuzz` armed in this process, for the property `identity` names, the first time
    /// its check runs; none for any other property, or a second check of it.
    pub(crate) fn taken(settings: &Settings, identity: &Identity) -> Option<Self> {
        static TAKEN: AtomicBool = AtomicBool::new(false);
        let arming = settings.fuzz.as_ref()?;
        if arming.property != identity.id || TAKEN.swap(true, Ordering::Relaxed) {
            return None;
        }
        let answers = Box::new(Stdio::listening());
        let dir = proptastic_dir(settings.dir.as_deref());
        Some(Self {
            watched: Some(hang::watching(dir, arming.limit)),
            ..Self::of(arming, settings, Box::new(Sancov), answers)
        })
    }

    /// The search `arming` arms under `settings`, reading `probes` and answering to `answers`.
    pub(crate) fn of(
        arming: &Arming,
        settings: &Settings,
        probes: Box<dyn Probes>,
        answers: Box<dyn Answers>,
    ) -> Self {
        Self {
            property: arming.property.clone(),
            seed: arming.seed.unwrap_or_else(fresh_seed),
            budget: settings.budget,
            most: settings.tries.map(u64::from),
            keep: usize::try_from(settings.fuzz_keep).unwrap_or(usize::MAX),
            root: PathBuf::from(fuzz::DIR),
            probes,
            answers,
            watched: None,
        }
    }

    /// Says whether it can search: `STARTED` and the edges loaded; else `NOT-READY` and why, and
    /// none, so the property runs its tries as a round.
    pub(crate) fn ready(self) -> Option<Self> {
        if self.probes.counters() == 0 {
            self.answers.say(&["NOT-READY", NO_COUNTERS]);
            return None;
        }
        let loaded = self.probes.loaded().to_string();
        self.answers.say(&["STARTED", &self.property, &loaded]);
        Some(self)
    }

    /// `ERROR`: the property `name` failed before its search, on a pinned example or its saved
    /// counterexample, with the first line of what it said, after the line of the test it failed
    /// on (decision 191), which a reader of the log has no use for alone.
    pub(crate) fn failed_before(&self, name: &str, failure: &str) {
        let first = failure
            .lines()
            .find(|line| !line.starts_with(source_line::MARK))
            .unwrap_or_default();
        let said = format!("{name} failed before its search: {first}");
        self.answers.say(&["ERROR", &said]);
    }

    /// `PROGRESS` and how the search is going.
    pub(crate) fn progress(&self, progress: &Progress) {
        self.say_counts("PROGRESS", &progress.counts());
    }

    /// `SEARCHED`: the search ran to its end and found nothing.
    pub(crate) fn searched(&self, progress: &Progress) {
        let [tries, valid, kept, _, edges, loaded] = progress.counts();
        self.say_counts("SEARCHED", &[tries, valid, kept, edges, loaded]);
    }

    /// `FOUND`, the counterexample's id, and the tries it took.
    pub(crate) fn found(&self, id: &str, tries: u64) {
        self.answers.say(&["FOUND", id, &tries.to_string()]);
    }

    fn say_counts(&self, word: &str, counts: &[u64]) {
        let counts: Vec<String> = counts.iter().map(u64::to_string).collect();
        let mut fields = vec![word];
        fields.extend(counts.iter().map(String::as_str));
        self.answers.say(&fields);
    }
}
