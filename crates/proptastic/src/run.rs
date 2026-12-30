//! One run of a property, in Java's order: stale corpus entries re-keyed, the pinned examples, the
//! counterexample the last run saved, the property's line in the manifest, mutastic's record on a
//! mutant's run, then the corpus entries and the random tries, each random try drawn from a stream
//! keyed on the run's seed and the test's name. A failure is replayed once and shrunk
//! ([`crate::shrinking`]), then saves the shrunk input, adds it to the corpus when that's asked, and
//! writes its event; a pass writes its own ([`crate::files`]). With no tries asked for, as a replay
//! asks (decision 53), no random try is drawn. With `.exhaustively()`, every value runs in place of
//! the random tries ([`crate::exhaustive`]); with `target`, the tries from a quarter of the way in
//! climb from the best-scoring one ([`crate::targeting`]); and a shrunk failure names the draws
//! that fail whatever their value ([`crate::explain`]).

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, SystemTime};

use proptastic_files::choices::Choices;
use proptastic_files::corpus::{Against, Entry};
use proptastic_files::events::{self, Event, Failed, HowSure, Incomplete, Passed, Stamp};
use proptastic_files::manifest::{self, At, Edition, Seeded};
use proptastic_files::token::Token;

use crate::agent;
use crate::attempt::{Failure, Outcome, caught};
use crate::bug::Bug;
use crate::checker::Checker;
use crate::colour;
use crate::exhaustive::{self, MOST};
use crate::explain::{self, Checked};
use crate::files::{Files, run_stamp, written};
use crate::following::{Floor, Followed, Unmet};
use crate::form::Form;
use crate::found::Found;
use crate::health::{self, Health};
use crate::how_sure::{self, Unit};
use crate::identity::Identity;
use crate::log;
use crate::property::fresh_seed;
use crate::report::{self, Fact, Report, Said, Showing, Shown};
use crate::rerun;
use crate::settings::{Profile, Settings};
use crate::shrinking::shrunk;
use crate::source::{SplitMix64, mixed};
use crate::source_form::written::writing;
use crate::source_line;
use crate::spans::Label;
use crate::statistics::Labels;
use crate::statistics::sizes::Sizes;
use crate::steps::Played;
use crate::targeting::Targeting;
use crate::visiting::{Places, Search};
use crate::{Domain, Source};

mod counted;
pub(crate) mod replayed;
mod searched;

/// At most this many discarded tries per try asked for before the property gives up.
const DISCARDS_PER_TRY: u32 = 10;

/// Mixed into the run's seed for its random stream.
const STREAM: u64 = 0x012E_7177;

/// An input pinned with `.example(…)`, and where it came from if `.via(…)` said.
pub(crate) struct Example<T> {
    pub value: T,
    pub via: Option<String>,
}

/// The run's seed, and where it came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Seeding {
    pub seed: u64,
    pub seeded: Seeded,
}

impl Seeding {
    /// The chain's `.seed(…)`, else `PROPTASTIC_SEED`'s, else a fresh one (decision 11).
    pub(crate) fn of(chain: Option<u64>, setting: Option<u64>) -> Self {
        match (chain, setting) {
            (Some(seed), _) => Self {
                seed,
                seeded: Seeded::Chain,
            },
            (None, Some(seed)) => Self {
                seed,
                seeded: Seeded::Setting,
            },
            (None, None) => Self {
                seed: fresh_seed(),
                seeded: Seeded::Random,
            },
        }
    }
}

/// The tries so far: those that passed, corpus entries among them; the corpus entries run; those
/// an assumption or a domain discarded, and how many each discarded; the random draws a corpus
/// entry had already run; and how many entries the corpus had, and how many of them were stale.
#[derive(Default)]
struct Count {
    limit: u32,
    tried: u32,
    from_corpus: u32,
    discarded: u32,
    discards: BTreeMap<&'static str, u32>,
    duplicates: u32,
    entries: usize,
    stale: usize,
}

/// The tries as they go: the random stream, the counts, the next corpus entry, the health checks
/// over the random draws, every value of a small domain and the next to run, the climb toward
/// higher scores with the tries it made, and whether the budget ran out before the tries did.
struct Tries {
    stream: SplitMix64,
    count: Count,
    next: usize,
    health: Health,
    every: Option<Vec<Choices>>,
    of_every: usize,
    /// The search over every state, for `.in_every_state(…)`.
    visiting: Option<Search>,
    targeting: Targeting,
    targeted: u32,
    ran_out: bool,
    /// Each random try that passed, by its count, and its choices, for `nondeterministic` to run
    /// again (decision 160).
    passed: health::Passed<Choices>,
    /// The choices of each try that ran, in order, where what it follows judges the runs once
    /// they all ran, so they can run again judged (decision 110).
    ran: Vec<Choices>,
}

/// Where a try's input came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum By {
    Corpus,
    /// One of every value a small domain draws, or a run to one of every state.
    Every,
    /// A change of the best-scoring try so far.
    Targeted,
    Random,
}

/// One run of a property: who it is, its seed and how many tries it makes, where its files go, and
/// when it started.
pub(crate) struct Run {
    pub identity: Identity,
    pub seeding: Seeding,
    pub tries: u32,
    pub files: Files,
    pub shape: String,
    pub profile: Profile,
    pub budget: Option<Duration>,
    /// Whether a failure is shrunk: `PROPTASTIC_SHRINK`.
    pub shrink: bool,
    /// How wide a failure's lines may be.
    pub width: usize,
    /// What the counted tries marked with `classify` and `require`, and the shares asked.
    labels: RefCell<Labels>,
    /// How big the sized values the counted tries drew came out (decision 100).
    sizes: RefCell<Sizes>,
    /// The health checks `.allow(…)` says are fine, each with why.
    allowed: Vec<(&'static str, String)>,
    /// Whether a pass prints what `classify` counted: `PROPTASTIC_STATISTICS`.
    statistics: bool,
    /// How sure a `require` call must be: `PROPTASTIC_CERTAINTY`.
    certainty: f64,
    /// Whether a `require` share still unsure at the cap fails the property.
    incomplete_fails: bool,
    /// Whether every value runs in place of random tries: `.exhaustively()`.
    exhaustively: bool,
    /// Where its steps' runs end, when every state is visited in place of random tries:
    /// `.in_every_state(…)`; and the most runs that takes, `.limit(…)`.
    visiting: Option<(Rc<dyn Places>, u32)>,
    /// How many times each draw of a shrunk failure is drawn afresh: `PROPTASTIC_REDRAWS`.
    redraws: u32,
    /// Whether the property is a stateful test's, whose tries are runs of steps.
    stateful: bool,
    /// Whether its steps run on threads, whose runs a pass counts as runs on threads.
    threaded: bool,
    /// Each draw's name, none where it has none: its `.named(…)` label or the attribute's.
    names: Vec<Option<String>>,
    /// Whether `#[proptastic::property]` read a part of the check's parameters for each draw, so
    /// a draw it named none of is one whose part isn't a name (decision 190).
    read_each: bool,
    /// The model it follows, whose floor is checked after the tries ([`crate::following`]).
    pub(crate) following: Option<std::rc::Rc<dyn Floor>>,
    /// The command that runs its test alone, without the seed, for the rerun and replay lines; none
    /// where it can't be told ([`crate::rerun`]).
    command: Option<String>,
    /// Whether every failure on an input prints its replay token: `PROPTASTIC_TOKENS`.
    tokens: bool,
    /// The settings that shaped the run, which the rerun line keeps (decision 142).
    shaping: rerun::Shaping,
    /// Whether what it prints is painted ([`crate::colour`]).
    colours: bool,
    /// Whether a failure is for an agent to read: `PROPTASTIC_AGENT` ([`crate::agent`]).
    agent: bool,
    /// The file each run appends a line to: `PROPTASTIC_LOG` ([`crate::log`]).
    log: Option<PathBuf>,
    /// Whether failing inputs are added to the corpus, as the log line says.
    recording: bool,
    pub started: SystemTime,
    pub clock: std::time::Instant,
}

impl Run {
    /// The run of the property `identity` names, whose domains are of `shape`, under `settings`.
    pub(crate) fn new(
        identity: Identity,
        seeding: Seeding,
        tries: u32,
        settings: &Settings,
        shape: String,
    ) -> Self {
        Self {
            files: Files::of(settings, &identity, &shape),
            identity,
            seeding,
            tries,
            shape,
            profile: settings.profile,
            budget: settings.budget,
            shrink: settings.shrink,
            width: settings.width,
            labels: RefCell::default(),
            sizes: RefCell::default(),
            allowed: Vec::new(),
            statistics: settings.statistics,
            certainty: settings.certainty,
            incomplete_fails: settings.incomplete_fails,
            exhaustively: false,
            visiting: None,
            redraws: settings.redraws,
            stateful: false,
            threaded: false,
            names: Vec::new(),
            read_each: false,
            following: None,
            command: None,
            tokens: settings.tokens,
            shaping: settings.shaping.clone(),
            colours: settings.colours,
            agent: settings.agent,
            log: settings.log.clone(),
            recording: settings.corpus_record,
            started: SystemTime::now(),
            clock: std::time::Instant::now(),
        }
    }

    /// With `PROPTASTIC_CORPUS_REKEY` on, each stale corpus entry whose choices still decode under
    /// the domains as they are now is written again under them: first, so a property that fails on
    /// an example or a saved counterexample is re-keyed too.
    pub(crate) fn rekey<T>(&self, domain: &impl Domain<T>) {
        for entry in self.files.stale() {
            if decodes(domain, &entry.choices) {
                self.files.rekey(&entry);
            }
        }
    }

    /// The pinned examples, in order, each shown before it runs, since the check takes it.
    pub(crate) async fn examples<T>(
        &self,
        examples: Vec<Example<T>>,
        domain: &impl Showing<T>,
        check: &mut impl Checker<T>,
    ) -> Result<(), String> {
        let count = examples.len() as u64;
        for (index, Example { value, via }) in examples.into_iter().enumerate() {
            let shown = domain.showing(&value).named(&self.names);
            if let Outcome::Failed(failed) = check.attempt(value).await {
                let shown = failed.steps.as_deref().map_or(shown, Played::shown);
                let number = index as u64 + 1;
                let header = format!(
                    "{} failed on example {} of {}{}",
                    self.identity.name,
                    grouped(number),
                    grouped(count),
                    from(via),
                );
                return Err(self.example_failed(number, header, &failed, &shown));
            }
        }
        Ok(())
    }

    /// A pinned example's failure: its event, and its message, with no pin line (decision 19).
    fn example_failed(
        &self,
        number: u64,
        header: String,
        failed: &Failure,
        shown: &Shown,
    ) -> String {
        let lead = self.lead(failed);
        let report = Report {
            header,
            said: Said {
                shown,
                shrunk: false,
                seed: None,
                replayed: false,
                at: failed.at.as_ref(),
                rerun: None,
                replay: None,
                tzdb: None,
            },
            warnings: Vec::new(),
            message: &lead,
            statistics: String::new(),
        };
        let event = |rendered: &str| {
            Event::Failed(Box::new(Failed {
                example: Some(u32::try_from(number).unwrap_or(u32::MAX)),
                ..self.failing(failed, shown, rendered)
            }))
        };
        self.reported(&report, "a pinned example failed", event)
    }

    /// The failure's report and event: written with the `saved` fact, which is taken out again
    /// when the event couldn't be written; then the panic's text, for an agent under `verdict`.
    fn reported(
        &self,
        report: &Report<'_>,
        verdict: &str,
        event: impl Fn(&str) -> Event,
    ) -> String {
        let saved = self.files.event_file();
        let mut rendered = report.block(saved.as_deref(), self.width);
        if !self.files.event(&event(&rendered)) {
            rendered = report.block(None, self.width);
        }
        let failure = failure(report.message, &rendered);
        if self.agent {
            agent::wrapped(verdict, &failure)
        } else {
            self.painted(failure)
        }
    }

    /// What leads the failure's panic: the line of the test the check panicked on, where its source
    /// can be read (decision 191), then the failure's own lead. A stateful test's run names its
    /// own failure, so has none.
    fn lead(&self, failed: &Failure) -> String {
        let lead = failed.lead();
        let line = failed
            .at
            .as_ref()
            .filter(|_| failed.steps.is_none())
            .and_then(|at| source_line::of(at, self.width));
        match line {
            Some(line) => format!("{line}\n{lead}"),
            None => lead,
        }
    }

    /// `text` painted when what the run prints is.
    pub(crate) fn painted(&self, text: String) -> String {
        colour::painted_if(self.colours, text)
    }

    /// The rerun line for `seed`, where the test's command is known, and the chain doesn't fix the
    /// seed, which would win over the line's.
    pub(crate) fn rerun_line(&self, seed: u64) -> Option<String> {
        if self.seeding.seeded == Seeded::Chain {
            return None;
        }
        let command = self.command.as_deref()?;
        Some(rerun::line(command, &hex(seed), &self.shaping))
    }

    /// The `rerun` fact for `seed`, where the test's command is known.
    pub(crate) fn rerun_fact(&self, seed: u64) -> Option<Fact> {
        let line = self.rerun_line(seed)?;
        Some(crate::coverage::fact("rerun", line))
    }

    /// Appends the run's line to `PROPTASTIC_LOG`'s file, if it names one: how it ended, after
    /// `tries`, the failing one `by` where it came from.
    fn log(&self, outcome: &str, tries: u64, by: &str, count: &Count) {
        let Some(file) = &self.log else {
            return;
        };
        let key = self.identity.key();
        let line = log::Line {
            class: &self.identity.class,
            signature: &self.identity.name,
            recording: self.recording,
            outcome,
            tries,
            from_corpus: count.from_corpus,
            by,
            micros: u64::try_from(self.clock.elapsed().as_micros()).unwrap_or(u64::MAX),
            key: &key,
            entries: count.entries,
            stale: count.stale,
        };
        let _ = log::append(file, &line);
    }

    /// The counterexample the last run saved, first: it fails the property again, or it goes.
    pub(crate) async fn saved<T>(
        &self,
        domain: &impl Showing<T>,
        check: &mut impl Checker<T>,
    ) -> Result<(), String> {
        let Some(saved) = self.files.saved() else {
            return Ok(());
        };
        let mut source = Source::replay(&saved.choices);
        if let Outcome::Failed(failure) = tried(&mut source, domain, check).await {
            let found = Found {
                choices: source.choices(),
                seed: saved.seed,
                tries: 0,
                discarded: 0,
                from_corpus: false,
                corpus: false,
                saved: true,
                failure,
                shrink_steps: 0,
                shrunk: false,
                flaky: false,
                searched: false,
                replayed: false,
                saved_under: saved.tzdb,
            };
            return Err(self.found(domain, check, found).await);
        }
        self.files.passed_saved();
        Ok(())
    }

    /// Records the property's line in the manifest (decision 29).
    pub(crate) fn manifest(&self) {
        self.files.manifest(&manifest::Property {
            id: self.identity.id.clone(),
            class: self.identity.class.clone(),
            method: self.identity.name.clone(),
            signature: self.identity.name.clone(),
            key: self.identity.key(),
            domains: self.shape.clone(),
            seed: hex(self.seeding.seed),
            seeded: self.seeding.seeded,
            tries: u64::from(self.tries),
            budget: self.budget.map(said),
            profile: profile(self.profile),
            at: Some(self.identity.at.clone()),
            task: None,
        });
    }

    /// On a mutant's run that asks for it, every corpus entry is tried against the mutant, not only
    /// up to the first that fails, and how it fared appended to mutastic's record, which `corpus
    /// --prune` keeps a minimal cover from. The run then goes on as usual.
    pub(crate) async fn matrix<T>(
        &self,
        domain: &impl Domain<T>,
        entries: &[Entry],
        check: &mut impl Checker<T>,
    ) {
        if !self.files.measures() || entries.is_empty() {
            return;
        }
        let mut outcomes: Vec<(&Entry, Against)> = Vec::new();
        for entry in entries {
            let against = match tried(&mut Source::replay(&entry.choices), domain, check).await {
                Outcome::Failed(_) => Against::Caught,
                Outcome::Discarded(_) => Against::Discarded,
                Outcome::Passed => Against::Passed,
            };
            outcomes.push((entry, against));
        }
        self.files.measured(&outcomes);
    }

    /// The corpus entries, then every value or the random tries, until one fails or the tries are
    /// made; then the health checks, if the tries were too few to fill their window, and the shares
    /// `require` asked for, which may draw more tries; then what the pass says: how many random
    /// tries passed.
    pub(crate) async fn tries<T>(
        &self,
        domain: &impl Showing<T>,
        entries: &[Entry],
        check: &mut impl Checker<T>,
    ) -> Result<u32, String> {
        let every = self.every(domain)?;
        let visiting = self.visiting.clone();
        let visiting = visiting.map(|(places, most)| Search::of_at_most(places, most as usize));
        let mut tries = Tries {
            stream: SplitMix64(stream_seed(self.seeding.seed, &self.identity.name)),
            count: Count {
                limit: self.limit(entries.len(), every.as_deref()),
                entries: entries.len(),
                stale: self.files.stale_among(entries),
                ..Count::default()
            },
            next: 0,
            health: Health::new(self.allowed.clone()),
            every,
            of_every: 0,
            visiting,
            targeting: Targeting::new(self.seeding.seed),
            targeted: 0,
            ran_out: false,
            passed: health::Passed::default(),
            ran: Vec::new(),
        };
        self.more(&mut tries, domain, entries, check).await?;
        if tries.health.waiting() {
            let ended = Ended::of(&tries.count);
            self.healthy(&mut tries.health, ended)?;
        }
        let incomplete = self.covered(&mut tries, domain, entries, check).await?;
        if self.failed_later()? {
            return Err(self.judged_again(&tries, domain, check).await);
        }
        let followed = self
            .followed()
            .map_err(|unmet| self.unmet(unmet, Ended::of(&tries.count)))?;
        let outcome = if tries.ran_out { "budget" } else { "passed" };
        self.log(outcome, u64::from(tries.count.tried), "-", &tries.count);
        self.print_passed(&tries, domain);
        self.print_statistics(&tries.count);
        let _ = self.files.event(&self.passed(&tries, incomplete, followed));
        // After the pass is counted, said and written, so the runs again change none of it.
        self.again(&tries, domain, check).await;
        Ok(random(&tries))
    }

    /// `nondeterministic`: up to 10 of the random tries that passed, spread evenly over them, run
    /// again from their own choices; the first that fails then is warned of, on stderr, and the run
    /// passes as it did. None once the budget has run out, or where it's allowed (decision 160).
    async fn again<T>(&self, tries: &Tries, domain: &impl Domain<T>, check: &mut impl Checker<T>) {
        if self.allows("nondeterministic") || tries.ran_out {
            return;
        }
        for (number, choices) in tries.passed.chosen() {
            let mut source = Source::replay(choices);
            let outcome = health::again(tried(&mut source, domain, check)).await;
            if matches!(outcome, Outcome::Failed(_)) {
                let what = format!(
                    "try {} passed, then failed when run again from the same choices",
                    grouped(u64::from(*number))
                );
                self.ran_differently(&what);
                return;
            }
        }
    }

    /// Warns that the property ran differently from the same choices, `what` saying how.
    fn ran_differently(&self, what: &str) {
        let seed = self.seeding.seed;
        let rerun = self.rerun_fact(seed);
        let property = (self.identity.name.as_str(), seed);
        health::warn(&health::nondeterministic(property, what, rerun, self.width));
    }

    /// Whether `.allow` said the health check `check` is fine for this property.
    fn allows(&self, check: &str) -> bool {
        self.allowed.iter().any(|(allowed, _)| *allowed == check)
    }

    /// With `.exhaustively()`, every value the domain draws, refused when there are too many.
    fn every<T>(&self, domain: &impl Domain<T>) -> Result<Option<Vec<Choices>>, String> {
        if !self.exhaustively || self.visiting.is_some() {
            return Ok(None);
        }
        let every = exhaustive::every(domain, MOST).ok_or_else(|| {
            format!(
                "proptastic: {}: .exhaustively() runs every value, but its draws have more than \
                 {}: bound them, or draw them at random",
                self.identity.name,
                grouped(MOST as u64)
            )
        })?;
        Ok(Some(every))
    }

    /// The tries up to the limit, until one fails or the budget runs out: the corpus entries left,
    /// then every value, or targeted and random ones. A draw a corpus entry already ran isn't run
    /// again or counted.
    async fn more<T>(
        &self,
        tries: &mut Tries,
        domain: &impl Showing<T>,
        entries: &[Entry],
        check: &mut impl Checker<T>,
    ) -> Result<(), String> {
        // A search over every state keeps to its own limit, but for the runs that show why it stops.
        while (tries.visiting.is_some() || tries.count.tried < tries.count.limit)
            && !self.out_of_time(tries, entries)
        {
            let Some((mut source, by)) = self.next(tries, entries) else {
                break;
            };
            // A search over every state needs each run it asked for, whatever ran before.
            let ran = |source: &Source| {
                by != By::Corpus && tries.visiting.is_none() && already_ran(entries, source)
            };
            let one = self.one(&mut source, ran, domain, check).await;
            if one.outcome.is_none() && tries.count.duplicate() {
                break;
            }
            let Some(outcome) = one.outcome else {
                continue;
            };
            if self.judges_later() && !matches!(outcome, Outcome::Discarded(_)) {
                tries.ran.push(source.choices());
            }
            if by == By::Random {
                let ended = Ended::of(&tries.count);
                self.drew(&mut tries.health, &source, (&outcome, one.drawing), ended)?;
            }
            let Some(outcome) = self.went(tries, (&source, by), outcome)? else {
                continue;
            };
            if by == By::Random && outcome == Outcome::Passed {
                tries.passed.add(tries.count.tried + 1, source.choices());
            }
            tries.count.from_corpus += u32::from(by == By::Corpus);
            tries.targeted += u32::from(by == By::Targeted && outcome == Outcome::Passed);
            tries.targeting.scored(one.scores, || source.choices());
            let tried = Tried {
                source: &source,
                from_corpus: by == By::Corpus,
            };
            let Some(found) = self.count(outcome, &mut tries.count, tried)? else {
                continue;
            };
            // A step the spec doesn't allow is still the failure where it came first.
            if self.failed_later()? {
                return Err(self.judged_again(tries, domain, check).await);
            }
            let by = said_by(by, entries, tries.next);
            self.log("failed", found.tries, &by, &tries.count);
            return Err(self.found(domain, check, found).await);
        }
        Ok(())
    }

    /// Tells a search over every state, if there is one, how the run it asked for went: its
    /// `outcome`, but none where the run failed past what it was asked for, which the search leaves
    /// for a shorter run. A run that walked on counts as one for each way it took.
    fn went(
        &self,
        tries: &mut Tries,
        (source, by): (&Source, By),
        outcome: Outcome,
    ) -> Result<Option<Outcome>, String> {
        let Some(search) = tries.visiting.as_mut().filter(|_| by == By::Every) else {
            return Ok(Some(outcome));
        };
        let outcome = search.broken(outcome);
        let (went, left) = if let Outcome::Failed(failure) = &outcome {
            let Some(ways) = search.failed(&source.choices(), failure) else {
                return Ok(Some(outcome));
            };
            (search.left().map(|()| ways), true)
        } else {
            (search.went(&source.choices()), false)
        };
        let ways = went.map_err(|stopped| {
            let message = stopped.message(&self.identity.name, self.width);
            let ended = Ended::of(&tries.count);
            self.inconclusive("states", Vec::new(), ended, &message);
            self.painted(message)
        })?;
        tries.count.tried += ways;
        Ok((!left).then_some(outcome))
    }

    /// Whether the budget ran out before the next try, as the pass then says; never before a try has
    /// run, as a pass must have checked something (decision 213), nor once nothing is left to try:
    /// every value ran, or, with no tries asked for, every entry did.
    fn out_of_time(&self, tries: &mut Tries, entries: &[Entry]) -> bool {
        // Every value runs after the entries, so once every value ran, so did they.
        let nothing_left = match (&tries.every, &tries.visiting) {
            (_, Some(search)) => search.done(),
            (Some(every), None) => tries.of_every >= every.len(),
            (None, None) => self.tries == 0 && tries.next >= entries.len(),
        };
        tries.ran_out =
            tries.count.tried > 0 && !nothing_left && spent(self.budget, self.clock.elapsed());
        // A walk that failed is still how it ends.
        let breaks = tries.ran_out && tries.visiting.as_mut().is_some_and(Search::breaks);
        tries.ran_out &= !breaks;
        tries.ran_out
    }

    /// Where the next try comes from: a corpus entry while there are any, then each value of a
    /// small domain; or, from a quarter of the way in once a try has scored, a change of the best
    /// one; else a random draw. None once every value ran, or, with no tries asked for, once the
    /// entries ran.
    fn next(&self, tries: &mut Tries, entries: &[Entry]) -> Option<(Source, By)> {
        if let Some(entry) = entries.get(tries.next) {
            tries.next += 1;
            return Some((Source::replay(&entry.choices), By::Corpus));
        }
        if let Some(search) = &mut tries.visiting {
            let source = Source::replay(&search.next()?);
            // A spec it follows, and a label it marks, need each run to be one.
            let may = self.following.is_none() && self.labels.borrow().is_empty();
            let source = if search.follows(may) {
                source.following()
            } else {
                source
            };
            return Some((source, By::Every));
        }
        if let Some(every) = &tries.every {
            let source = Source::replay(every.get(tries.of_every)?);
            tries.of_every += 1;
            return Some((source, By::Every));
        }
        if self.tries == 0 {
            return None;
        }
        if tries.targeting.started() && tries.count.tried >= tries.count.limit / 4 {
            return Some((Source::replay(&tries.targeting.next()), By::Targeted));
        }
        Some((Source::random(tries.stream.next()), By::Random))
    }

    /// How many tries the run makes: its tries, corpus entries among them; but in the `pr` profile,
    /// or with no tries asked for, as a replay asks (decision 53), every entry, then its tries; and
    /// with every value of a small domain, every entry, then every value.
    fn limit(&self, entries: usize, every: Option<&[Choices]>) -> u32 {
        let entries = u32::try_from(entries).unwrap_or(u32::MAX);
        if let Some((_, most)) = &self.visiting {
            // Those that visit the states, then those that compare.
            entries.saturating_add(most.saturating_mul(2))
        } else if let Some(every) = every {
            entries.saturating_add(u32::try_from(every.len()).unwrap_or(u32::MAX))
        } else if self.profile != Profile::Pr && self.tries > 0 {
            self.tries
        } else {
            entries.saturating_add(self.tries)
        }
    }

    /// Counts a try: passed, discarded, or failed, which gives the failing input, as too many
    /// discarded tries end the run with giving up.
    fn count(
        &self,
        outcome: Outcome,
        count: &mut Count,
        tried: Tried<'_>,
    ) -> Result<Option<Found>, String> {
        match outcome {
            Outcome::Passed => count.tried += 1,
            Outcome::Discarded(by) => {
                count.discarded += 1;
                *count.discards.entry(by).or_default() += 1;
                if count.discarded > count.limit.saturating_mul(DISCARDS_PER_TRY) {
                    let message = self.gave_up(&count.discards, count.tried);
                    let names = vec![most(&count.discards).0.to_string()];
                    self.inconclusive("gaveUp", names, Ended::of(count), &message);
                    return Err(message);
                }
            }
            Outcome::Failed(failure) => {
                return Ok(Some(Found {
                    choices: tried.source.choices(),
                    seed: self.seeding.seed,
                    tries: u64::from(count.tried) + 1,
                    discarded: count.discarded,
                    from_corpus: tried.from_corpus,
                    corpus: true,
                    saved: false,
                    failure,
                    shrink_steps: 0,
                    shrunk: false,
                    flaky: false,
                    searched: false,
                    replayed: false,
                    saved_under: None,
                }));
            }
        }
        Ok(None)
    }

    /// A failure, replayed and shrunk, and its files: the shrunk input saved to replay first next
    /// time, added to the corpus as it's shown when failing inputs are recorded, and the event;
    /// then the failure's message.
    async fn found<T>(
        &self,
        domain: &impl Showing<T>,
        check: &mut impl Checker<T>,
        found: Found,
    ) -> String {
        self.saved_found(domain, check, found).await.1
    }

    /// The tries that ran, run again in order now what the run follows judges each as it runs:
    /// the first to fail fails the property, shrunk and saved as any failure is. One that fails
    /// nothing now, though one failed what was judged, is flaky.
    async fn judged_again<T>(
        &self,
        tries: &Tries,
        domain: &impl Showing<T>,
        check: &mut impl Checker<T>,
    ) -> String {
        for (index, choices) in tries.ran.iter().enumerate() {
            let mut source = Source::replay(choices);
            if let Outcome::Failed(failure) = tried(&mut source, domain, check).await {
                let found = Found {
                    choices: source.choices(),
                    seed: self.seeding.seed,
                    tries: index as u64 + 1,
                    discarded: 0,
                    from_corpus: false,
                    corpus: true,
                    saved: false,
                    failure,
                    shrink_steps: 0,
                    shrunk: false,
                    flaky: false,
                    searched: false,
                    replayed: false,
                    saved_under: None,
                };
                self.log("failed", found.tries, "-", &tries.count);
                return self.found(domain, check, found).await;
            }
        }
        let message = format!(
            "{}: a step its runs took failed once they all ran, but no run fails when run again: \
             {}",
            self.identity.name,
            report::FLAKY
        );
        self.inconclusive("flaky", Vec::new(), Ended::of(&tries.count), &message);
        self.painted(message)
    }

    /// Writes the event of a property that failed though no input broke its check, so it has no
    /// counterexample (decision 218): `why`, the `names` it's about, how far its tries got when it
    /// `ended`, and its `message`, unpainted.
    pub(crate) fn inconclusive(&self, why: &str, names: Vec<String>, ended: Ended, message: &str) {
        self.files.inconclusive(&events::Inconclusive {
            stamp: self.stamp(),
            why: why.to_string(),
            names,
            tries: ended.tries,
            discarded: ended.discarded,
            seed: hex(self.seeding.seed),
            rerun: self.rerun_line(self.seeding.seed),
            duration_ms: self.milliseconds(),
            rendered: message.to_string(),
        });
    }

    /// What the run fails with where what it followed was `unmet`, its event written.
    fn unmet(&self, unmet: Unmet, ended: Ended) -> String {
        self.inconclusive("outcomes", vec![unmet.name], ended, &unmet.message);
        self.painted(unmet.message)
    }

    /// A failure, replayed, shrunk and saved as [`found`](Self::found) does it: the id it was
    /// saved under, and the failure's message.
    async fn saved_found<T>(
        &self,
        domain: &impl Showing<T>,
        check: &mut impl Checker<T>,
        found: Found,
    ) -> (String, String) {
        let warn = |what: &str| self.ran_differently(what);
        let again = (!self.allows("nondeterministic")).then_some(&warn as &dyn Fn(&str));
        // A replay token's input is the one to see, as it is.
        let found = if found.replayed {
            found
        } else {
            shrunk(found, (self.shrink, again), domain, check).await
        };
        let tzdb = drew_region_zones(domain, &found.choices)
            .then(report::tzdb)
            .flatten();
        let id = self.files.save(found.seed, &found.choices, tzdb);
        // A stateful test's steps as the failing run took them, which name their own failure.
        let (shown, unnamed) = match found.failure.steps.as_deref() {
            Some(steps) => (steps.shown(), None),
            None => {
                let (free, unnamed) = self.free(domain, check, &found).await;
                let shown = redrawn(domain, &found).named(&self.names);
                let general = self.general(domain, check, &found, (&shown, &free)).await;
                let fails_for_any = explain::named(&free, &self.names, domain.draws());
                (shown.generalised(general).explained(fails_for_any), unnamed)
            }
        };
        if found.corpus {
            self.files.add(&found.choices, &shown.text(usize::MAX));
        }
        let token = Token::of(&self.identity.id, &found.choices, tzdb).map(|one| one.to_string());
        let lead = self.lead(&found.failure);
        let report = Report {
            header: report::header(&self.identity.name, &found),
            said: Said {
                shown: &shown,
                shrunk: found.shrunk,
                seed: (!found.replayed).then_some(found.seed),
                replayed: found.replayed,
                at: found.failure.at.as_ref(),
                rerun: self.rerun_of(&found),
                replay: self.replay_line(&found, &shown, token.as_deref()),
                tzdb,
            },
            warnings: report::warnings(&found, unnamed),
            message: &lead,
            statistics: self.failure_statistics(found.tries),
        };
        let event = |rendered: &str| {
            Event::Failed(Box::new(Failed {
                token: token.clone(),
                ..self.failed(&found, id.clone(), &shown, rendered)
            }))
        };
        let message = self.reported(&report, &verdict(&found), event);
        (id, message)
    }

    /// The draws of a shrunk failure that fail whatever their value, as the failure names them,
    /// none when shrinking didn't run or found nothing (decision 60); and the `!` line saying how
    /// to name a draw with no name, if one has none (decision 187).
    async fn free<T>(
        &self,
        domain: &impl Domain<T>,
        check: &mut impl Checker<T>,
        found: &Found,
    ) -> (Vec<usize>, Option<String>) {
        let free = if found.shrunk {
            let property = Checked {
                domain,
                check,
                bug: Bug::of(&found.failure),
            };
            explain::free(property, &found.choices, found.seed, self.redraws).await
        } else {
            Vec::new()
        };
        let (_, unnamed) = explain::said(&free, &self.names, domain.draws(), self.read_each);
        (free, unnamed)
    }

    /// Each draw of a shrunk failure as the explain phase says it, where that isn't its value:
    /// its parts that didn't matter left out, or by an earlier draw it follows (decisions 192
    /// and 193); none when shrinking didn't run or found nothing.
    async fn general<T>(
        &self,
        domain: &impl Showing<T>,
        check: &mut impl Checker<T>,
        found: &Found,
        (shown, free): (&Shown, &[usize]),
    ) -> Vec<Option<Form>> {
        if !found.shrunk {
            return Vec::new();
        }
        let property = Checked {
            domain,
            check,
            bug: Bug::of(&found.failure),
        };
        let names = if self.names.len() == shown.forms().len() {
            self.names.as_slice()
        } else {
            &[]
        };
        let redrawing = (found.seed, self.redraws);
        explain::general(property, &found.choices, redrawing, (shown, names), free).await
    }

    /// The error for a property whose assumptions or domains discarded nearly every try, naming
    /// what discarded the most of them: `assume`, `a filter`.
    pub(crate) fn gave_up(&self, discards: &BTreeMap<&'static str, u32>, checked: u32) -> String {
        let (by, most) = most(discards);
        let discarded: u32 = discards.values().sum();
        let total = u64::from(discarded) + u64::from(checked);
        let percent = (100 * u64::from(most) + total / 2) / total;
        let were = if checked == 1 { "was" } else { "were" };
        format!(
            "proptastic: {} gave up after {}: {by} rejected {percent}% of them ({}), so only {} \
             {were} checked.\nBuild values that meet it, in place of discarding the rest: combine \
             domains so every value qualifies, as in\n  for_all(domain_of((integers(), \
             integers()), |(a, b)| (a.min(b), a.max(b))))",
            self.identity.name,
            counted(total, "try", "tries"),
            grouped(u64::from(most)),
            grouped(u64::from(checked)),
        )
    }

    /// What every event carries: the property, the run, and when the property started.
    fn stamp(&self) -> Stamp {
        Stamp {
            edition: Edition::Rust,
            property: self.identity.shown(),
            run: run_stamp().to_string(),
            started: written(self.started),
        }
    }

    /// What a pass counts: tries, a stateful test's runs, or runs on threads.
    fn unit(&self) -> Unit {
        match (self.stateful, self.threaded) {
            (_, true) => Unit::ThreadedRuns,
            (true, false) => Unit::Runs,
            (false, false) => Unit::Tries,
        }
    }

    fn milliseconds(&self) -> u64 {
        u64::try_from(self.clock.elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    /// The pass's event: the tries, corpus entries among them, each label's best score, and how
    /// sure it is, from the tries drawn at random, none when every value ran (decision 61); and
    /// the model it followed, if any, with how often each of its outcomes came up.
    fn passed(
        &self,
        tries: &Tries,
        incomplete: Option<Vec<Incomplete>>,
        followed: Option<Followed>,
    ) -> Event {
        let (model, outcomes) = followed
            .map(|followed| (followed.model, followed.outcomes))
            .unzip();
        let count = &tries.count;
        let random = random(tries);
        Event::Passed(Box::new(Passed {
            token: None,
            stamp: self.stamp(),
            tries: u64::from(count.tried),
            discarded: u64::from(count.discarded),
            seed: hex(self.seeding.seed),
            corpus: u64::from(count.from_corpus),
            profile: profile(self.profile),
            budget: self.budget.filter(|_| tries.ran_out).map(said),
            statistics: self.labels.borrow().recorded(),
            sizes: self.sizes.borrow().recorded(),
            targets: tries.targeting.scores(),
            duration_ms: self.milliseconds(),
            how_sure: (random > 0).then(|| how_sure(random, self.unit())),
            model,
            outcomes,
            incomplete,
        }))
    }

    /// A failure's event with what every failure says: the input as it's shown, the check's
    /// message and where it failed, and the report.
    fn failing(&self, failed: &Failure, shown: &Shown, rendered: &str) -> Failed {
        Failed {
            stamp: self.stamp(),
            id: None,
            example: None,
            tries: None,
            discarded: None,
            shrink_steps: None,
            from_corpus: None,
            seed: None,
            shrunk: false,
            flaky: false,
            counterexample: events::Counterexample {
                text: shown.text(usize::MAX),
                values: shown.values(),
            },
            pin: None,
            fails_for_any: None,
            rerun: None,
            token: None,
            assertion: Some(failed.assertion()),
            location: failed.at.as_ref().map(|at| At {
                path: at.file.clone(),
                line: at.line,
            }),
            statistics: None,
            sizes: None,
            duration_ms: None,
            rendered: rendered.to_string(),
        }
    }

    /// The event of an input the run found failing, with its counterexample's id and its pin line.
    fn failed(&self, found: &Found, id: String, shown: &Shown, rendered: &str) -> Failed {
        Failed {
            id: Some(id),
            tries: Some(found.tries),
            discarded: Some(u64::from(found.discarded)),
            shrink_steps: Some(found.shrink_steps),
            from_corpus: Some(found.from_corpus),
            seed: Some(hex(found.seed)),
            shrunk: found.shrunk,
            flaky: found.flaky,
            pin: shown.pin(usize::MAX),
            fails_for_any: Some(shown.fails_for_any().to_vec()),
            rerun: self.rerun_of(found),
            statistics: Some(self.labels.borrow().recorded()),
            sizes: self.sizes.borrow().recorded(),
            duration_ms: Some(self.milliseconds()),
            ..self.failing(&found.failure, shown, rendered)
        }
    }
}

impl Count {
    /// Counts a random draw a corpus entry already ran, and whether there have been so many that
    /// the draws can't find anything new.
    fn duplicate(&mut self) -> bool {
        self.duplicates += 1;
        self.duplicates > self.limit.saturating_mul(DISCARDS_PER_TRY)
    }
}

/// How far a run's tries had got when it ended with no counterexample: those that passed, and
/// those discarded.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Ended {
    tries: u64,
    discarded: u64,
}

impl Ended {
    fn of(count: &Count) -> Self {
        Self {
            tries: u64::from(count.tried),
            discarded: u64::from(count.discarded),
        }
    }
}

/// What discarded the most tries, and how many; of two that discarded as many, the first in the
/// map's order.
fn most(discards: &BTreeMap<&'static str, u32>) -> (&'static str, u32) {
    discards.iter().fold(("assume", 0), |best, (&by, &count)| {
        if count > best.1 { (by, count) } else { best }
    })
}

/// Where a pinned example came from, as its header says it: ` (via "issue 12")`, or nothing.
fn from(via: Option<String>) -> String {
    via.map_or_else(String::new, |via| {
        format!(" (via {})", crate::source_form::quoted(&via))
    })
}

/// What heads a found failure for an agent: how many tries found it, or that it was the saved
/// counterexample, and the seed.
fn verdict(found: &Found) -> String {
    if found.replayed {
        return "a property failed on the replayed input".to_string();
    }
    let how = if found.saved {
        "on its saved counterexample".to_string()
    } else {
        format!("after {}", counted(found.tries, "try", "tries"))
    };
    format!("a property failed {how} · seed {}", hex(found.seed))
}

/// Where a failing try came from, as the log says it: `corpus:` and the hash of the entry before
/// the `next`, `every`, `targeted` or `random`.
fn said_by(by: By, entries: &[Entry], next: usize) -> String {
    match by {
        By::Corpus => format!("corpus:{}", entries[next - 1].hash),
        By::Every => "every".to_string(),
        By::Targeted => "targeted".to_string(),
        By::Random => "random".to_string(),
    }
}

/// A try that failed: what it drew, and whether it was a corpus entry.
struct Tried<'a> {
    source: &'a Source,
    from_corpus: bool,
}

/// The input `found` names, drawn again from its choices to show it, as the check took the value
/// it was handed, writing it for the pin line; shown as its choices if the domain won't draw it
/// again.
fn redrawn<T>(domain: &impl Showing<T>, found: &Found) -> Shown {
    writing(
        || match caught(|| Source::replay(&found.choices).draw(domain)) {
            Ok(value) => domain.showing(&value),
            Err(_) => Shown::undrawn(found.choices.text()),
        },
    )
}

/// Whether the input `choices` draw from `domain` has a value in a region zone (decision 91).
fn drew_region_zones<T>(domain: &impl Domain<T>, choices: &Choices) -> bool {
    let mut source = Source::replay(choices);
    caught(|| source.draw(domain)).is_ok() && source.drew_region_zones()
}

/// One try of `check` on what `source` draws from `domain`, its draw in the property's span.
pub(crate) async fn tried<T>(
    source: &mut Source,
    domain: &impl Domain<T>,
    check: &mut impl Checker<T>,
) -> Outcome {
    match caught(|| source.draw_for_check_in(Label::Draw, domain)) {
        Ok(value) => {
            let lent = source.lent();
            let outcome = check.attempt(value).await;
            source.returned(lent);
            outcome
        }
        Err(outcome) => outcome,
    }
}

/// One try, as [`tried`] makes it, `watch` told when the check itself starts and returns, as
/// [`Checker::watched`] tells it.
pub(crate) async fn checked<T>(
    source: &mut Source,
    domain: &impl Domain<T>,
    check: &mut impl Checker<T>,
    watch: &dyn Fn(bool),
) -> Outcome {
    match caught(|| source.draw_for_check_in(Label::Draw, domain)) {
        Ok(value) => {
            let lent = source.lent();
            let outcome = check.watched(value, watch).await;
            source.returned(lent);
            outcome
        }
        Err(outcome) => outcome,
    }
}

/// Whether `source` drew the choices of one of the corpus's `entries`, which ran already.
fn already_ran(entries: &[Entry], source: &Source) -> bool {
    !entries.is_empty() && {
        let drawn = source.choices();
        entries
            .iter()
            .any(|entry| entry.choices.choices() == drawn.choices())
    }
}

/// Whether `choices` draw from `domain` as they were found: each choice in order under the bound
/// it was found with, none left over, and nothing discarding them. Then they're the same input.
fn decodes<T>(domain: &impl Domain<T>, choices: &Choices) -> bool {
    let mut source = Source::replay(choices);
    caught(|| source.draw(domain)).is_ok() && source.choices().choices() == choices.choices()
}

/// How many of the tries that passed were drawn at random: not every value, a corpus entry or a
/// change of the best-scoring try.
fn random(tries: &Tries) -> u32 {
    match (&tries.every, &tries.visiting) {
        (Some(_), _) | (_, Some(_)) => 0,
        (None, None) => tries
            .count
            .tried
            .saturating_sub(tries.count.from_corpus)
            .saturating_sub(tries.targeted),
    }
}

/// The numbers the `how sure:` line is worked from, for `passed` random tries none failed, counted
/// in `unit`: the share of tries drawn this way that may fail, at 95% confidence (decision 41).
fn how_sure(passed: u32, unit: Unit) -> HowSure {
    HowSure {
        passed: u64::from(passed),
        unit: unit.json().to_string(),
        bound: how_sure::bound(passed),
    }
}

/// A seed as a failure prints it, `0x5eed`.
fn hex(seed: u64) -> String {
    format!("{seed:#x}")
}

/// Whether `elapsed` is past `budget`, as Java's deadline is: not at it; never without one.
fn spent(budget: Option<Duration>, elapsed: Duration) -> bool {
    budget.is_some_and(|budget| elapsed > budget)
}

/// A budget as said: whole seconds, `2s`, else milliseconds, `500ms`, as Java says it.
fn said(budget: Duration) -> String {
    let millis = budget.as_millis();
    if millis % 1_000 == 0 {
        format!("{}s", millis / 1_000)
    } else {
        format!("{millis}ms")
    }
}

/// The profile as the files write it.
fn profile(profile: Profile) -> manifest::Profile {
    match profile {
        Profile::Local => manifest::Profile::Local,
        Profile::Pr => manifest::Profile::Pr,
        Profile::Nightly => manifest::Profile::Nightly,
    }
}

/// The random stream for `seed`, keyed on the test's name: the two mixed, so seeds a few apart
/// draw unrelated streams, and two tests of one name draw the same (decision 12).
pub(crate) fn stream_seed(seed: u64, name: &str) -> u64 {
    mixed(mixed(seed ^ STREAM).wrapping_add(fnv1a(name)))
}

/// FNV-1a, 64 bits: a name's hash that's the same on every platform and toolchain.
pub(crate) fn fnv1a(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// The panic's text: the assertion's message, untouched but for the blank lines at its ends, a
/// blank line, then the header (decision 13).
pub(crate) fn failure(message: &str, header: &str) -> String {
    let lines: Vec<&str> = message.lines().collect();
    let first = lines.iter().position(|line| !line.trim().is_empty());
    let last = lines.iter().rposition(|line| !line.trim().is_empty());
    match first.zip(last) {
        Some((first, last)) => format!("{}\n\n{header}", lines[first..=last].join("\n")),
        None => header.to_string(),
    }
}

/// `1 try`, `12 tries`, `1,000 tries` (decision 21).
pub(crate) fn counted(count: u64, one: &str, many: &str) -> String {
    let word = if count == 1 { one } else { many };
    format!("{} {word}", grouped(count))
}

/// A count with its thousands grouped: `1,234,567`.
pub(crate) fn grouped(count: u64) -> String {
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
