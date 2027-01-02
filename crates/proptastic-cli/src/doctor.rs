//! `doctor`: what's wrong with how a project uses proptastic, and what its last run says of its
//! properties, each with what fixes it (decision 228). It reads files: it builds nothing, runs no
//! test and writes nothing. Where no run is on record, the checks that need one wait, and say so.
//!
//! The Java edition's build plugins answer `doctor` too, in the same words: `doctor/tests.rs` here
//! and its `DoctorTest` hold the two to each other.

mod calls;
mod causes;
mod settings;
mod text;

use std::cmp::Reverse;
use std::path::{Path, PathBuf};

use proptastic_files::events::{self, Event};
use proptastic_files::manifest::Seeded;
use proptastic_files::proposals;
use proptastic_files::time::Instant;
use proptastic_hosts::Host;
use proptastic_hosts::maven::Maven;

use crate::corpus::{self, dir_word, shown_path};
use crate::failure::{Code, Failure};
use crate::project::{self, Project, Words};
use crate::select::Known;
use crate::summary::{count, thousands};
use crate::{Answer, Environment, names, run};
use calls::{Calls, Language};
use causes::Cause;
use text::{Clock, Text, duration};

/// The docs' page on a build that ran no properties.
const NO_PROPERTIES_RAN: &str = "help/troubleshooting/#the-build-ran-no-properties";

/// What doctor looks for, in the order it's said. A check's name is in scripts and the docs, so it
/// never changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Check {
    /// A `PROPTASTIC_` setting whose value no property can read.
    SettingsUnreadable,
    /// Proposed examples that don't read.
    ProposalsUnreadable,
    /// No test makes a property.
    NoProperties,
    /// Properties in the code, and no run of them on record.
    NoRun,
    /// Test files with properties that no run on record had.
    NotRun,
    /// A seed in the code or the settings, so every run tries the same inputs.
    FixedSeed,
    /// Tries set from outside to fewer than a property makes by default.
    FewTries,
    /// Properties that throw away half or more of what they draw.
    ManyDiscards,
    /// A few properties that take most of the time.
    SlowProperties,
    /// Saved inputs no property uses.
    CorpusUnused,
    /// Proposed examples, which wait for a person.
    ProposalsWaiting,
}

impl Check {
    /// Every check, in order.
    pub const ALL: [Check; 11] = [
        Check::SettingsUnreadable,
        Check::ProposalsUnreadable,
        Check::NoProperties,
        Check::NoRun,
        Check::NotRun,
        Check::FixedSeed,
        Check::FewTries,
        Check::ManyDiscards,
        Check::SlowProperties,
        Check::CorpusUnused,
        Check::ProposalsWaiting,
    ];

    /// As it's named: `many-discards`.
    pub fn id(self) -> &'static str {
        match self {
            Check::SettingsUnreadable => "settings-unreadable",
            Check::ProposalsUnreadable => "proposals-unreadable",
            Check::NoProperties => "no-properties",
            Check::NoRun => "no-run",
            Check::NotRun => "not-run",
            Check::FixedSeed => "fixed-seed",
            Check::FewTries => "few-tries",
            Check::ManyDiscards => "many-discards",
            Check::SlowProperties => "slow-properties",
            Check::CorpusUnused => "corpus-unused",
            Check::ProposalsWaiting => "proposals-waiting",
        }
    }

    /// Whether it finds what stops proptastic doing what the project asks: that alone fails the
    /// command.
    pub fn broken(self) -> bool {
        matches!(self, Check::SettingsUnreadable | Check::ProposalsUnreadable)
    }
}

/// What fixes a finding.
#[derive(Debug)]
struct Fix {
    /// A command to run, whole; empty for an edit, which `why` says.
    command: String,
    /// What it does, or the edit to make.
    why: String,
    /// Whether it's a person's to decide, not an agent's.
    person: bool,
}

impl Fix {
    fn run(command: impl Into<String>, why: impl Into<String>) -> Self {
        Self {
            command: command.into(),
            why: why.into(),
            person: false,
        }
    }

    fn edit(why: impl Into<String>) -> Self {
        Self::run("", why)
    }
}

/// What the last run measured of a property.
#[derive(Debug, Clone, Default)]
struct Measured {
    property: String,
    tries: u64,
    discarded: u64,
    duration_ms: u64,
}

/// The percent of what it drew that it threw away, to the nearest.
fn thrown_away(measured: &Measured) -> u64 {
    let all = measured.tries + measured.discarded;
    (measured.discarded * 100 + all / 2) / all.max(1)
}

/// One finding, put together by the check that made it.
#[derive(Debug)]
struct Found {
    check: Check,
    says: String,
    /// Where it is, as typed from here, and its line where one is known.
    file: Option<String>,
    line: Option<u64>,
    /// More, a line each.
    detail: Vec<String>,
    /// The test files it's about.
    files: Vec<String>,
    /// The properties it's about, the worst first.
    properties: Vec<Measured>,
    /// What every property took between them, in milliseconds, when it's about their times.
    took: u64,
    fix: Option<Fix>,
    /// A page of the docs about it.
    open: Option<&'static str>,
}

impl Found {
    fn new(check: Check, says: impl Into<String>, fix: Option<Fix>) -> Self {
        Self {
            check,
            says: says.into(),
            file: None,
            line: None,
            detail: Vec::new(),
            files: Vec::new(),
            properties: Vec::new(),
            took: 0,
            fix,
            open: None,
        }
    }

    fn reading(mut self, page: &'static str) -> Self {
        self.open = Some(page);
        self
    }
}

/// What doctor found: each finding, what's broken first, the checks with nothing to go by yet, and
/// the run the rest went by.
#[derive(Debug)]
struct Checkup {
    found: Vec<Found>,
    /// The checks that need a run there's no record of.
    waiting: Vec<Check>,
    /// When that run's last property started, in milliseconds; none with no run.
    ran_at: Option<i64>,
}

impl Checkup {
    fn broken(&self) -> usize {
        self.found.iter().filter(|each| each.check.broken()).count()
    }

    fn to_improve(&self) -> usize {
        self.found.len() - self.broken()
    }

    /// How many checks found nothing.
    fn fine(&self) -> usize {
        Check::ALL.len() - self.found.len() - self.waiting.len()
    }

    fn passes(&self) -> bool {
        self.broken() == 0
    }
}

/// The fewest tries a property makes unless it or a setting says.
const TRIES_BY_DEFAULT: u64 = 100;

/// The least a slow property takes, in milliseconds.
const SLOW_PROPERTY: u64 = 1_000;

/// The least every property takes for the slow ones to matter, in milliseconds.
const SLOW_RUN: u64 = 10_000;

/// What `doctor` is asked, and where.
pub struct Asked<'a> {
    pub words: &'a Words,
    pub project: &'a Project,
    pub environment: &'a Environment,
    /// How the answer is written.
    pub format: &'a str,
    pub color: bool,
}

/// What's found in the project, and 1 when something is broken.
pub fn doctor(asked: &Asked<'_>) -> Result<Answer, Failure> {
    let host = run::host(asked.project, asked.environment, false)?;
    answered(asked, host.as_ref(), Clock::of_system())
}

/// The answer on `host`, as it's said at the time `clock` has.
fn answered(asked: &Asked<'_>, host: &dyn Host, clock: Clock) -> Result<Answer, Failure> {
    let checkup = Read::of(asked, host)?.checkup()?;
    let text = Text {
        checkup: &checkup,
        edition: asked.project.edition(),
        clock,
        color: asked.color,
        again: format!("proptastic doctor{}", dir_word(asked.words)),
    };
    Ok(Answer {
        stdout: text.rendered(asked.format),
        stderr: String::new(),
        exit: u8::from(!checkup.passes()),
    })
}

/// What the last run of a property left.
struct Ran<'a> {
    known: &'a Known,
    /// When it started, in milliseconds.
    started: Option<i64>,
    /// What it drew, unless a counterexample ended it: its tries, then those thrown away.
    drawn: Option<(u64, u64)>,
    took: Option<u64>,
}

impl<'a> Ran<'a> {
    /// The event of `known`, when its last run left one this proptastic knows.
    fn of(known: &'a Known) -> Result<Option<Self>, Failure> {
        let (module, property) = known;
        let unread = |error| Code::Disk.with(format!("couldn't read an event: {error}"));
        let ended = events::read_inconclusive(&module.files, &property.id).map_err(unread)?;
        if let Some(event) = ended {
            return Ok(Some(Self {
                known,
                started: event.stamp.started().map(Instant::millis),
                drawn: Some((event.tries, event.discarded)),
                took: Some(event.duration_ms),
            }));
        }
        let event = events::read(&module.files, &property.id).map_err(unread)?;
        let (drawn, took) = match &event {
            Some(Event::Passed(passed)) => (
                Some((passed.tries, passed.discarded)),
                Some(passed.duration_ms),
            ),
            Some(Event::Failed(failed)) => (None, failed.duration_ms),
            _ => return Ok(None),
        };
        let stamp = event.as_ref().and_then(Event::stamp);
        let started = stamp.and_then(events::Stamp::started);
        Ok(Some(Self {
            known,
            started: started.map(Instant::millis),
            drawn,
            took,
        }))
    }

    fn name(&self) -> String {
        names::header(&self.known.1)
    }
}

/// What's read of the project, for the checks to go by.
struct Read<'a> {
    asked: &'a Asked<'a>,
    host: &'a dyn Host,
    known: Vec<Known>,
    calls: Vec<Calls>,
}

impl<'a> Read<'a> {
    fn of(asked: &'a Asked<'a>, host: &'a dyn Host) -> Result<Self, Failure> {
        let dir = &asked.project.dir;
        let calls = match &asked.project.host {
            project::Host::Gradle | project::Host::Maven => calls::under(dir, &[Language::Jvm]),
            project::Host::Cargo(workspace) => calls::in_crates(workspace, dir),
            project::Host::SwiftPM | project::Host::Xcode => calls::under(dir, &[Language::Swift]),
            project::Host::Dotnet => calls::under(dir, &[Language::Csharp, Language::Fsharp]),
        };
        Ok(Self {
            asked,
            host,
            known: run::owned(host, run::known(&host.ran())?),
            calls,
        })
    }

    /// Every check, each once.
    fn checkup(&self) -> Result<Checkup, Failure> {
        let mut ran = Vec::new();
        for known in &self.known {
            ran.extend(Ran::of(known)?);
        }
        let unrun = self.unrun();
        let orphans = self.orphans()?;
        // a folder may be a property's that hasn't run, so a prune could lose its inputs
        let unsure = !orphans.is_empty() && !unrun.is_empty();
        let corpus = if unsure { None } else { self.corpus(&orphans) };
        let mut found: Vec<Found> = [
            self.settings(),
            self.proposals(),
            self.code(&unrun),
            self.seeds(),
            self.tries(),
            self.discards(&ran),
            self.slow(&ran),
            corpus,
        ]
        .into_iter()
        .flatten()
        .collect();
        found.sort_by_key(|each| each.check);
        let mut waiting = self.waiting(&ran, unsure);
        waiting.retain(|check| !found.iter().any(|each| each.check == *check));
        Ok(Checkup {
            found,
            waiting,
            ran_at: ran.iter().filter_map(|each| each.started).max(),
        })
    }

    /// The checks that go by a run, when none is on record; and the corpus's while some properties
    /// haven't run.
    fn waiting(&self, ran: &[Ran<'_>], unsure: bool) -> Vec<Check> {
        let unknown = self.known.is_empty();
        [
            (Check::NotRun, unknown),
            (Check::FixedSeed, unknown),
            (Check::ManyDiscards, ran.is_empty()),
            (Check::SlowProperties, ran.is_empty()),
            (Check::CorpusUnused, unknown || unsure),
        ]
        .into_iter()
        .filter_map(|(check, waits)| waits.then_some(check))
        .collect()
    }

    /// The test files with properties that no run on record had.
    fn unrun(&self) -> Vec<&Calls> {
        let had = |file: &Calls| self.known.iter().any(|(_, property)| file.has(property));
        self.calls.iter().filter(|file| !had(file)).collect()
    }

    /// A command of proptastic's, on the directory it was asked about: `proptastic corpus shop`.
    fn command(&self, name: &str) -> String {
        format!("proptastic {name}{}", dir_word(self.asked.words))
    }

    /// The setting `variable`, as the environment has it; none when it's blank.
    fn setting(&self, variable: &str) -> Option<&str> {
        let value = self.asked.environment.get(variable)?.trim();
        (!value.is_empty()).then_some(value)
    }

    /// The language `known` is written in, by its file, else the edition's.
    fn language(&self, known: Option<&Known>) -> Language {
        let at = known.and_then(|(_, property)| property.at.as_ref());
        at.and_then(|at| Language::of(&at.path))
            .or_else(|| self.calls.first().map(|file| file.language))
            .unwrap_or(match self.asked.project.edition() {
                "rust" => Language::Rust,
                "swift" => Language::Swift,
                "csharp" => Language::Csharp,
                _ => Language::Jvm,
            })
    }

    /// The settings no property can read: one finding, the first its headline.
    fn settings(&self) -> Option<Found> {
        let wrong = settings::wrong(self.asked.environment);
        let (first, rest) = wrong.split_first()?;
        let says = format!("{}, so {}", first.said(), first.so());
        let mut found = Found::new(
            Check::SettingsUnreadable,
            says,
            Some(Fix::run(first.fix(), "")),
        );
        found.detail = rest.iter().map(settings::Wrong::said).collect();
        Some(found)
    }

    /// The proposed examples: that they don't read, or that they wait for a person, who accepts
    /// or removes them.
    fn proposals(&self) -> Option<Found> {
        let dir = &self.asked.project.dir;
        let mut found = match proposals::read(dir) {
            Ok(proposals) if proposals.is_empty() => return None,
            Ok(proposals) => self.proposed(proposals.len()),
            Err(error) => {
                let file = proposals::FILE;
                let says = format!("{file} doesn't read, so no proposed example can be accepted");
                let mut found = Found::new(Check::ProposalsUnreadable, says, None);
                let (line, problem) = placed(&error.problem);
                found.line = line;
                found.detail.push(problem.to_string());
                found
            }
        };
        let file = dir.join(proposals::FILE);
        found.file = Some(shown_path(&file, &self.asked.environment.cwd));
        Some(found)
    }

    fn proposed(&self, proposals: usize) -> Found {
        let (waits, these) = if proposals == 1 {
            ("waits", "it")
        } else {
            ("wait", "them")
        };
        let counted = count(proposals as u64, "proposed example", "proposed examples");
        let fix = Fix {
            command: self.command("example"),
            why: format!("to read {these}, then accept or remove"),
            person: true,
        };
        let says = format!("{counted} {waits} for a person");
        Found::new(Check::ProposalsWaiting, says, Some(fix))
    }

    /// Whether the tests have properties, and a run has had them.
    fn code(&self, unrun: &[&Calls]) -> Option<Found> {
        if !self.known.is_empty() {
            return (!unrun.is_empty()).then(|| self.not_run(unrun));
        }
        if self.calls.is_empty() {
            let fix = Fix::edit(
                "start with a round trip or a comparison with simpler code: both suit most \
                 projects",
            );
            let says = "No test here has a property yet";
            return Some(Found::new(Check::NoProperties, says, Some(fix)).reading("patterns/"));
        }
        let files = count(self.calls.len() as u64, "test file", "test files");
        let says = format!("There are properties in {files}, and no run of them on record here");
        let mut found = Found::new(Check::NoRun, says, None);
        // A run that had none leaves no record, so where something keeps every file out, another
        // would say no more.
        found.open = Some(NO_PROPERTIES_RAN);
        let every = unrun.iter().all(|file| self.keeps_out(file, unrun));
        let kept = if every { self.kept_out(unrun) } else { None };
        found.fix = Some(match kept {
            Some((detail, fix)) => {
                if unrun.len() > 1 {
                    found.files = unrun.iter().map(|file| file.name().to_string()).collect();
                }
                found.detail.push(detail);
                fix
            }
            None => Fix::run(
                self.command("run"),
                "if one has passed already, the page has the likely causes",
            ),
        });
        Some(found)
    }

    /// Whether something is known to keep `file`, one of `unrun`, out of a run.
    fn keeps_out(&self, file: &Calls, unrun: &[&Calls]) -> bool {
        file.kept_out.is_some()
            || !file.ends
            || self
                .misnamed(unrun)
                .iter()
                .any(|misnamed| std::ptr::eq(*misnamed, file))
    }

    /// What keeps some of `unrun` out of a run, the likeliest first, and what lets them in.
    fn kept_out(&self, unrun: &[&Calls]) -> Option<(String, Fix)> {
        let misnamed = self.misnamed(unrun);
        if !misnamed.is_empty() {
            let named = "Maven runs only classes named Test…, …Test, …Tests or …TestCase.";
            return Some((named.to_string(), renamed(&misnamed, unrun.len())));
        }
        // Gradle has run some, so it finds the rest's tests too
        let ran = !self.known.is_empty();
        let caused = unrun.iter().find_map(|file| match file.kept_out.as_ref()? {
            Cause::NoPlatform(_) if ran => None,
            cause => Some(self.caused(file, cause)),
        });
        caused.or_else(|| {
            let file = unrun.first()?;
            if unrun.iter().any(|file| file.ends) {
                return None;
            }
            let (makes, check) = (file.language.makes(), file.language.chained("check"));
            Some((
                format!("{makes} tries nothing until {check} ends its chain."),
                Fix::edit(format!("end each {makes} with {check}")),
            ))
        })
    }

    /// What `cause` says of `file`, and what undoes it.
    fn caused(&self, file: &Calls, cause: &Cause) -> (String, Fix) {
        let name = file.name();
        let with = |arguments: &str| {
            let run = self.command("run");
            Fix::run(format!("{run} -- {arguments}"), "to run them too")
        };
        match cause {
            Cause::Unreached { line, into } => (
                format!("No mod names {name}, so cargo never compiles it."),
                Fix::edit(match into {
                    Some(into) => format!("add #[cfg(test)] {line} to {into}"),
                    None => format!("add {line} to the test that's to have it"),
                }),
            ),
            Cause::Feature(feature) => (
                format!("{name} is compiled only with the feature {feature}, which is off."),
                with(&format!("--features={feature}")),
            ),
            Cause::Ignored(mark) => (
                format!("Every property in {name} is in a test marked {mark}."),
                if file.language == Language::Rust {
                    with(if self.asked.project.nextest {
                        "--run-ignored=all"
                    } else {
                        "-- --include-ignored"
                    })
                } else {
                    Fix::edit(format!("take {mark} off those that should run"))
                },
            ),
            Cause::Tagged(tag) => (
                format!("{name} has the tag {tag}, which the build leaves out."),
                Fix::edit(format!(
                    "take {tag} out of {}, or run it in a {} of its own",
                    if self.asked.project.host == project::Host::Maven {
                        "excludedGroups"
                    } else {
                        "excludeTags"
                    },
                    if self.asked.project.host == project::Host::Maven {
                        "profile"
                    } else {
                        "test task"
                    },
                )),
            ),
            Cause::Unmarked { function, fix } => (
                format!("{function} in {name} makes a property, and isn't marked as a test."),
                Fix::edit(fix.clone()),
            ),
            Cause::NoPlatform(build) => (
                "Gradle looks for JUnit 4's tests, and these are JUnit 5's.".to_string(),
                Fix::edit(format!(
                    "add useJUnitPlatform() to the test task in {build}"
                )),
            ),
        }
    }

    /// The test files no run had, and the likely cause: their names, their chains, or no full run.
    fn not_run(&self, unrun: &[&Calls]) -> Found {
        let files = count(unrun.len() as u64, "test file has", "test files have");
        let says = format!("{files} properties that no run on record had");
        let mut found = Found::new(Check::NotRun, says, None).reading(NO_PROPERTIES_RAN);
        found.files = unrun.iter().map(|file| file.name().to_string()).collect();
        found.fix = Some(if let Some((detail, fix)) = self.kept_out(unrun) {
            found.detail.push(detail);
            fix
        } else {
            let everything = self.host.everything(&[]);
            let command = everything.shown(&self.asked.environment.cwd);
            Fix::run(command, "to run every test once")
        });
        found
    }

    /// Those of `unrun` whose classes Maven doesn't run, by their names.
    fn misnamed<'b>(&self, unrun: &[&'b Calls]) -> Vec<&'b Calls> {
        if self.asked.project.host != project::Host::Maven {
            return Vec::new();
        }
        let environment = self.asked.environment;
        let (path, files) = (environment.get("PATH"), environment.get("PROPTASTIC_DIR"));
        let maven = Maven::at(&self.asked.project.dir, path, files);
        let Some(maven) = maven.filter(|maven| !maven.names_its_own()) else {
            return Vec::new();
        };
        let left_out = maven.not_included(&[]);
        let named = |file: &Calls| file.class().is_some_and(|class| left_out.contains(&class));
        unrun.iter().copied().filter(|file| named(file)).collect()
    }

    /// A seed every run starts from: the setting's, else those in the code.
    fn seeds(&self) -> Option<Found> {
        if self.setting("PROPTASTIC_SEED").is_some() {
            let fix = Fix::run(
                "unset PROPTASTIC_SEED",
                "a failure prints the seed to run it again with",
            );
            let says = "Every property tries the same inputs every run, as PROPTASTIC_SEED is set";
            let found = Found::new(Check::FixedSeed, says, Some(fix));
            return Some(found.reading("concepts/seeds-and-replay/"));
        }
        let seeded = self.known.iter();
        let seeded: Vec<&Known> = seeded.filter(|(_, p)| p.seeded == Seeded::Chain).collect();
        let language = self.language(Some(seeded.first()?));
        let seed = language.chained("seed");
        let says = if seeded.len() == 1 {
            format!("1 property tries the same inputs every run, as {seed} is in its code")
        } else {
            format!(
                "{} properties try the same inputs every run, as {seed} is in their code",
                thousands(seeded.len() as u64)
            )
        };
        let fix = Fix::edit(format!(
            "take {seed} out, and pin the one input that matters with {}",
            language.chained("example")
        ));
        let mut found = Found::new(Check::FixedSeed, says, Some(fix));
        found.properties = seeded
            .iter()
            .map(|(_, property)| Measured {
                property: names::header(property),
                ..Measured::default()
            })
            .collect();
        Some(found.reading("concepts/seeds-and-replay/"))
    }

    /// Tries set from outside to fewer than the default, over whatever the code asks for.
    fn tries(&self) -> Option<Found> {
        let tries = settings::number(self.setting("PROPTASTIC_TRIES")?)?;
        if tries >= TRIES_BY_DEFAULT {
            return None;
        }
        let makes = match tries {
            0 => "no new tries".to_string(),
            tries => count(tries, "try", "tries"),
        };
        Some(Found::new(
            Check::FewTries,
            format!(
                "PROPTASTIC_TRIES is {tries}, so every property makes {makes}, whatever its code \
                 asks for"
            ),
            Some(Fix::run(
                "unset PROPTASTIC_TRIES",
                "where time is short, PROPTASTIC_BUDGET=2s limits only slow properties",
            )),
        ))
    }

    /// The properties that threw away half or more of what they drew, the most first.
    fn discards(&self, ran: &[Ran<'_>]) -> Option<Found> {
        let mut wasteful: Vec<(Measured, &Known)> = ran
            .iter()
            .filter_map(|each| {
                let (tries, discarded) = each.drawn?;
                (discarded > 0 && discarded >= tries).then(|| {
                    let measured = Measured {
                        property: each.name(),
                        tries,
                        discarded,
                        ..Measured::default()
                    };
                    (measured, each.known)
                })
            })
            .collect();
        wasteful
            .sort_by_cached_key(|(each, _)| (Reverse(thrown_away(each)), each.property.clone()));
        let language = self.language(Some(wasteful.first()?.1));
        let says = if wasteful.len() == 1 {
            "1 property throws away half or more of what it draws".to_string()
        } else {
            format!(
                "{} properties throw away half or more of what they draw",
                thousands(wasteful.len() as u64)
            )
        };
        let fix = Fix::edit(format!(
            "draw only what the check can use, in place of {} or {}",
            language.word("assume"),
            language.word("filter")
        ));
        let mut found = Found::new(Check::ManyDiscards, says, Some(fix));
        found.properties = wasteful.into_iter().map(|(each, _)| each).collect();
        Some(found.reading("concepts/health-checks/#filter"))
    }

    /// The few properties that take most of the time: each takes a second and ten times what the
    /// middle one does, and between them they take half the time, of ten seconds or more in all.
    fn slow(&self, ran: &[Ran<'_>]) -> Option<Found> {
        let mut timed: Vec<Measured> = ran
            .iter()
            .filter_map(|each| {
                Some(Measured {
                    property: each.name(),
                    duration_ms: each.took?,
                    ..Measured::default()
                })
            })
            .collect();
        timed.sort_by_cached_key(|each| (Reverse(each.duration_ms), each.property.clone()));
        // of an even number, the faster of the two in the middle
        let middle = timed.get(timed.len() / 2)?.duration_ms;
        let least = SLOW_PROPERTY.max(middle * 10);
        let of = timed.len();
        let all = total(&timed);
        timed.retain(|each| each.duration_ms >= least);
        let slow = total(&timed);
        if all < SLOW_RUN || slow * 2 < all {
            return None;
        }
        let says = format!(
            "{} of {of} properties take{} {}% of the time, {} of {}",
            timed.len(),
            if timed.len() == 1 { "s" } else { "" },
            slow * 100 / all,
            duration(slow),
            duration(all)
        );
        let fix = Fix::run(
            format!("PROPTASTIC_BUDGET=2s {} --profile=pr", self.command("run")),
            "on pull requests; the nightly profile with no budget each night",
        );
        let mut found = Found::new(Check::SlowProperties, says, Some(fix));
        found.properties = timed;
        found.took = all;
        Some(found)
    }

    /// The directories of saved inputs no property uses; none before a run registers any.
    fn orphans(&self) -> Result<Vec<PathBuf>, Failure> {
        let environment = self.asked.environment;
        if self.known.is_empty() || environment.get("PROPTASTIC_CORPUS") == Some("off") {
            return Ok(Vec::new());
        }
        corpus::unused(&self.known, self.host, environment)
    }

    fn corpus(&self, orphans: &[PathBuf]) -> Option<Found> {
        let root = orphans.first()?.parent().unwrap_or(Path::new("."));
        let folders = count(orphans.len() as u64, "folder", "folders");
        let belong = if orphans.len() == 1 {
            "belongs"
        } else {
            "belong"
        };
        let says = format!("{folders} of saved inputs {belong} to no property");
        let fix = Fix::run(
            format!("{} --prune", self.command("corpus")),
            "to drop them",
        );
        let mut found = Found::new(Check::CorpusUnused, says, Some(fix));
        found.file = Some(shown_path(root, &self.asked.environment.cwd));
        found.detail.push(format!(
            "A renamed test leaves its old folder. {} on a property keeps it.",
            self.language(self.known.first()).chained("id")
        ));
        Some(found)
    }
}

fn total(timed: &[Measured]) -> u64 {
    timed.iter().map(|each| each.duration_ms).sum()
}

/// An error's line, when it says one, and the rest: `line 3: the proposal has no id`.
fn placed(problem: &str) -> (Option<u64>, &str) {
    problem
        .strip_prefix("line ")
        .and_then(|rest| rest.split_once(": "))
        .and_then(|(line, rest)| Some((Some(line.parse().ok()?), rest)))
        .unwrap_or((None, problem))
}

/// To give `misnamed`, of `unrun` files, a name Maven runs, or to tell it theirs.
fn renamed(misnamed: &[&Calls], unrun: usize) -> Fix {
    let (these, one) = match misnamed {
        [one] => ("it", one.name()),
        _ => ("them", "those that aren't"),
    };
    let which = if misnamed.len() == unrun { these } else { one };
    Fix::edit(format!(
        "rename {which}, or list {these} in the <includes> of maven-surefire-plugin"
    ))
}

#[cfg(test)]
mod tests;
