//! `fuzz`: a search for a counterexample for as long as it's given, the corpus first (decision
//! 56). It says which search it ran:
//!
//! - **coverage-guided** ([`guided`]) when it can start fuzz's worker on the tests' own class path
//!   with the agent adding coverage to `--cover`'s packages (decision 70): the worker searches
//!   each property's choices, keeping the inputs that reach new branches, and the summary counts
//!   branches reached over branches loaded;
//! - **host rounds** ([`rounds`]) otherwise: the build runs the properties in rounds, a fresh seed
//!   each, and the first line says why it isn't coverage-guided;
//! - **coverage-guided in the test binaries** ([`armed`]) on a Rust project: cargo builds the
//!   properties' test targets with coverage counters, with proptastic as its wrapper, and each
//!   property is searched in a process of its own, armed through its environment, counting
//!   branches reached over branches loaded in the workspace's crates, proptastic's own left out;
//! - **unguided in the test apps** ([`dotnet`]) on a C# project on the Microsoft Testing Platform:
//!   dotnet builds the tests, and each property is searched in a process of its own, its test
//!   project's app, armed through its environment, drawing at random, as the C# edition counts no
//!   branches yet;
//! - **rounds of the test binaries** ([`binaries`]) on a Rust project where that can't run: cargo
//!   builds them once, plainly, and each round runs each property in a process of its own, with
//!   its share of the round, and the first line says why it isn't coverage-guided.
//!
//! A second line says how many of the properties it searches, and what ends each one's search
//! ([`opening`]). Every search's seed comes from `--seed`, or one drawn at random, which the first line and the
//! summary say ([`seeds`]); with `--tries` and one worker, the same seed searches the same way on
//! the same build. Whichever it ran, it stops when `--for` runs out, once `--tries` has searched
//! each property, or on Ctrl-C, and never says a property passed: `searched 31m · 2.1M tries ·
//! 1,204 of 3,977 branches in com/example · nothing found`. A find ends its own property's search
//! and the others go on ([`turns`]); with neither `--for` nor `--tries`, someone is watching, and
//! the first find ends them all. What it finds goes into the property's corpus, which every run
//! replays, unless `PROPTASTIC_CORPUS_RECORD` says otherwise. A property that already fails, on a
//! pinned example, its saved counterexample or an entry of its corpus, is said and not searched
//! ([`already`]). It exits 1 for a counterexample it found, and 3 when all it met was a failure a
//! property already had, or an input that hung.

use std::path::{Path, PathBuf};
use std::time::Duration;

use proptastic_files::events::{self, Event};
use proptastic_files::manifest::Seeded;
use proptastic_hosts::Host;
use proptastic_hosts::cargo::Cargo;
use proptastic_hosts::dotnet::Dotnet;
use proptastic_hosts::swiftpm::SwiftPM;
use serde_json::{Value, json};
use tastic_output::{glyphs, paint};

use crate::failure::{Code, Failure};
use crate::line::Line;
use crate::names;
use crate::project::{self, Project, Words};
use crate::select::{self, Known};
use crate::summary::{Report, thousands};
use crate::{Answer, Environment, formats, reports, run};

pub mod already;
pub mod armed;
pub mod binaries;
pub mod dotnet;
pub mod guided;
pub mod jars;
pub mod live;
mod opening;
pub mod rounds;
pub mod seeds;
pub mod swift;
mod turns;

use already::{Already, Before};

/// What the first line says of a search in rounds, before why: `host rounds, not
/// coverage-guided: the test JDK is 17, and the agent needs 24`.
pub const NOT_GUIDED: &str = ", not coverage-guided: ";

/// How long a search of one property lasts before the next, when `--for` doesn't say.
pub const SLICE: Duration = Duration::from_secs(60);

/// How the answer is written: `--format`'s, and whether it's in colour.
#[derive(Debug, Clone, Copy)]
pub struct Said<'a> {
    pub format: &'a str,
    pub color: bool,
}

/// What `fuzz` was asked, and where.
pub struct Asked<'a> {
    pub line: &'a Line,
    pub words: &'a Words,
    pub project: &'a Project,
    pub environment: &'a Environment,
    pub args: &'a [String],
    pub said: Said<'a>,
}

/// What to search, for how long, and how.
pub struct Plan<'a> {
    pub chosen: Vec<&'a Known>,
    /// How many properties it was chosen from: every one the manifests have here.
    pub known: usize,
    /// `--for`; `None` searches until stopped.
    pub budget: Option<Duration>,
    /// `--tries`: a property's search stops after this many.
    pub tries: Option<u64>,
    /// `--workers`.
    pub workers: usize,
    /// `--seed`, or one drawn at random: every search's seed comes from it ([`seeds`]).
    pub seed: u64,
    /// `--cover`, or the properties' test classes' packages, as the agent takes them.
    pub cover: String,
    /// Whether to have the library add what a search finds to the property's corpus: unless the
    /// environment already says whether to, which the tests then read themselves.
    pub records: bool,
    /// What the properties had before the search, to tell a find from a failure they already had.
    pub before: Before,
    /// How the search shows it's going, and whether the terminal's tab shows it too.
    pub live: live::Style,
    pub tab: bool,
}

impl Plan<'_> {
    /// Whether the search has an end: `--for` shares its time among the properties, and `--tries`
    /// alone searches each for that many tries, then fuzz ends. Neither searches round after round.
    fn once(&self) -> bool {
        self.budget.is_some() || self.tries.is_some()
    }

    /// Whether the others are searched on past a property's find: with an end, `--for` or
    /// `--tries`. Without one, someone is watching, and the first find ends the search.
    pub fn goes_on(&self) -> bool {
        self.once()
    }

    /// Whether what `searched` found ends the whole search.
    fn ends_with(&self, searched: &Searched) -> bool {
        !searched.found.is_empty() && !self.goes_on()
    }

    /// ` · seed 0x5eed`, as the first line ends.
    pub fn seed_said(&self) -> String {
        format!(" · seed {:#x}", self.seed)
    }
}

/// What a search did, of every property it searched.
#[derive(Debug, Default, Clone)]
pub struct Searched {
    pub tries: u64,
    /// Tries no filter or assumption rejected; a worker's only.
    pub valid: Option<u64>,
    pub kept: u64,
    /// Branches reached, and loaded, in the covered packages; a worker's only.
    pub reached: Option<u64>,
    pub loaded: Option<u64>,
    /// How a search in the C# edition's test apps counts branches; none in another's.
    pub apps: Option<Apps>,
    /// Whether the branches are every probe of the test binaries, proptastic's own among them, as
    /// a binary's symbols couldn't be read to tell them apart (decision 165).
    pub whole_binaries: bool,
    /// Each property a counterexample was found for, by the manifest's id, and the
    /// counterexample's id, when it was saved.
    pub found: Vec<(String, Option<String>)>,
    /// The properties that already failed, so they weren't searched on.
    pub already: Vec<Already>,
    /// The inputs that hung, as written, each with its property's id; and those running when a
    /// worker ended.
    pub hangs: Vec<(String, PathBuf)>,
    pub crashes: Vec<PathBuf>,
    /// What else the person should know: a test that isn't a property, one that didn't start.
    pub notes: Vec<String>,
    /// How long it searched.
    pub elapsed: Duration,
    /// The command it ran: the worker's, or the build's.
    pub ran: String,
    /// The build, or a test binary, failed, and no property did: what failed, and its last
    /// lines.
    pub host_failed: Option<(String, Vec<String>)>,
    /// Whether Ctrl-C stopped it.
    pub stopped: bool,
}

/// How a search in the C# edition's test apps counts branches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Apps {
    /// Not at all, each input drawn at random: why.
    Unguided(String),
    /// In the code under test the apps' copies were rewritten with probes for: the assemblies'
    /// names, as `a, b and c`.
    Covered(String),
}

impl Searched {
    /// Whether the search counts no branches, unguided.
    pub fn unguided(&self) -> bool {
        matches!(self.apps, Some(Apps::Unguided(_)))
    }
}

/// Searches `asked`'s properties.
pub fn fuzz(asked: &Asked<'_>) -> Result<Answer, Failure> {
    // A Rust project's test binaries are built by cargo, and run by fuzz itself, nextest or not.
    let cargo = match &asked.project.host {
        project::Host::Cargo(workspace) => {
            Some(run::cargo(workspace, asked.project, asked.environment).on_nextest(false))
        }
        _ => None,
    };
    // A Swift package's test binary is built by SwiftPM, and run by fuzz itself.
    let swift = match &asked.project.host {
        project::Host::SwiftPM => Some(run::swiftpm(asked.project, asked.environment)?),
        _ => None,
    };
    // A C# project's test apps are built by dotnet, and run by fuzz itself.
    let dotnet = match &asked.project.host {
        project::Host::Dotnet => Some(run::dotnet(asked.project, asked.environment)?),
        _ => None,
    };
    let host: Box<dyn Host> = match (&cargo, &swift, &dotnet) {
        (Some(cargo), _, _) => Box::new(cargo.clone()),
        (None, Some(swift), _) => Box::new(swift.clone()),
        (None, None, Some(dotnet)) => Box::new(dotnet.clone()),
        (None, None, None) => run::host(asked.project, asked.environment, true)?,
    };
    let known = run::owned(host.as_ref(), run::known(&host.registered())?);
    if known.is_empty() {
        return Err(Code::Other.with(format!(
            "fuzz searches the properties a run has registered, and none has here yet. To run \
             every test once, and register them:\n  proptastic run{}",
            dir_word(asked.words)
        )));
    }
    let asked_reports = reports::asked(asked.line)?;
    let mut plan = plan(asked, &known, host.as_ref())?;
    if let Some(cargo) = &cargo {
        // On Rust, the wrapper adds coverage to the workspace's own crates, whatever `--cover` says.
        plan.cover = crate_names(cargo);
    }
    if swift.is_some() {
        // On Swift, the library counts the modules it's told, by name.
        plan.cover = asked
            .line
            .value("cover")
            .map_or_else(|| swift::modules(&plan.chosen), str::to_string);
    }
    let started = proptastic_files::time::Instant::from_system(std::time::SystemTime::now())
        .ok_or_else(|| Code::Other.with("this computer's clock is before 1970."))?;
    // The first Ctrl-C stops the search, which says what it searched; a second ends it at once.
    tastic_terminal::catch_interrupts(true);
    let built = Built {
        cargo: cargo.as_ref(),
        swift: swift.as_ref(),
        dotnet: dotnet.as_ref(),
    };
    let searched = searched_on(&plan, &built, host.as_ref(), asked);
    tastic_terminal::catch_interrupts(false);
    let mut searched = searched?;
    searched.stopped = tastic_terminal::stopping();
    answered(
        &mut searched,
        &plan,
        host.as_ref(),
        asked,
        (started, asked_reports),
    )
}

/// The host whose tests fuzz builds and starts itself, where it's one of those.
struct Built<'a> {
    cargo: Option<&'a Cargo>,
    swift: Option<&'a SwiftPM>,
    dotnet: Option<&'a Dotnet>,
}

/// Searches `plan`'s properties on `host`: coverage-guided in the test binaries cargo or SwiftPM
/// build, unguided in the test apps dotnet builds, where `built` has the one, else by a worker;
/// and where that can't be, in rounds.
fn searched_on(
    plan: &Plan<'_>,
    built: &Built<'_>,
    host: &dyn Host,
    asked: &Asked<'_>,
) -> Result<Searched, Failure> {
    let in_rounds = |why: String| {
        fixed_seed(plan, asked).and_then(|()| rounds::search(plan, host, asked, &why))
    };
    if let Some(dotnet) = built.dotnet {
        return match dotnet::search(plan, dotnet, asked) {
            armed::Guided::Searched(searched) => Ok(*searched),
            armed::Guided::Rounds(why) => in_rounds(why),
        };
    }
    match (built.cargo, built.swift) {
        (Some(cargo), _) => match armed::search(plan, cargo, asked) {
            Ok(armed::Guided::Searched(searched)) => Ok(*searched),
            Ok(armed::Guided::Rounds(why)) => {
                fixed_seed(plan, asked).and_then(|()| binaries::search(plan, cargo, asked, &why))
            }
            Err(failure) => Err(failure),
        },
        (None, Some(swift)) => match swift::search(plan, swift, asked) {
            Ok(armed::Guided::Searched(searched)) => Ok(*searched),
            Ok(armed::Guided::Rounds(why)) => in_rounds(why),
            Err(failure) => Err(failure),
        },
        (None, None) => match guided::ready(plan, host, asked) {
            Ok(workers) => guided::search(plan, workers, asked),
            Err(why) => in_rounds(why),
        },
    }
}

/// The plan `asked`'s line makes of `known`.
fn plan<'a>(asked: &Asked<'_>, known: &'a [Known], host: &dyn Host) -> Result<Plan<'a>, Failure> {
    let line = asked.line;
    let chosen = select::selected(known, line, asked.args)?;
    let budget = line.value("for").map(duration);
    let tries = line
        .value("tries")
        .and_then(|tries| tries.parse::<u64>().ok());
    let workers = match line.value("workers") {
        None => 1,
        Some(given) => given
            .parse::<usize>()
            .ok()
            .filter(|n| *n > 0)
            .ok_or_else(|| {
                Code::OptionValue.with(format!(
                    "--workers takes how many workers search at once, a whole number from 1, not \
                 {given}:\n  proptastic fuzz --workers=2{}",
                    dir_word(asked.words)
                ))
            })?,
    };
    let cover = line
        .value("cover")
        .map_or_else(|| packages(&chosen), covered);
    let seed = line
        .value("seed")
        .and_then(|seed| u64::from_str_radix(seed.trim_start_matches("0x"), 16).ok())
        .unwrap_or_else(guided::seed);
    let said = asked.environment.get("PROPTASTIC_CORPUS_RECORD");
    Ok(Plan {
        records: said.is_none_or(|said| said.trim().is_empty()),
        before: Before::of(&chosen, host, asked),
        chosen,
        known: known.len(),
        budget,
        tries,
        workers,
        seed,
        cover,
        live: live::Style::asked(line.value("progress"), asked.environment),
        tab: live::tab(asked.environment),
    })
}

/// The names of the workspace's crates the wrapper instruments, all but proptastic's own, a comma
/// between, as `cover` holds them on Rust.
fn crate_names(cargo: &proptastic_hosts::cargo::Cargo) -> String {
    let names: Vec<&str> = cargo
        .workspace
        .packages
        .iter()
        .map(|package| package.name.as_str())
        .filter(|name| !proptastic_probes::wrapper::is_proptastic(name))
        .collect();
    names.join(",")
}

/// `cover`, its packages or crates as a person reads them: `com/example, org/x`.
pub fn crates(cover: &str) -> String {
    let each: Vec<&str> = cover
        .split(',')
        .map(|package| package.trim_end_matches('/'))
        .filter(|package| !package.is_empty())
        .collect();
    each.join(", ")
}

/// Where the branches counted are, as a person reads it: `cover`'s crates or packages; or, where
/// they're every probe of the test binaries (decision 165), `codec's test binary`, so the count
/// never claims more than it measures.
pub fn counted_in(cover: &str, whole_binaries: bool) -> String {
    let crates = crates(cover);
    if !whole_binaries {
        crates
    } else if crates.contains(", ") {
        format!("the test binaries of {crates}")
    } else {
        format!("{crates}'s test binary")
    }
}

/// `500ms`, `90s`, `30m`, `2h` or `PT30M`, as the line has already checked it; none if it isn't one.
pub fn duration(value: &str) -> Duration {
    proptastic_files::duration::read(value).unwrap_or_default()
}

/// `--cover`'s packages as the agent takes them: `com.example,org/x` is `com/example/,org/x/`.
pub fn covered(given: &str) -> String {
    given
        .split(',')
        .map(str::trim)
        .filter(|package| !package.is_empty())
        .map(|package| format!("{}/", package.replace('.', "/").trim_end_matches('/')))
        .collect::<Vec<_>>()
        .join(",")
}

/// The packages of `chosen`'s test classes, as the agent takes them: `com/example/`, a comma
/// between; the default package's classes as no package.
pub fn packages(chosen: &[&Known]) -> String {
    let mut packages: Vec<String> = chosen
        .iter()
        .filter_map(|(_, property)| {
            let (package, _) = property.class.rsplit_once('.')?;
            Some(format!("{}/", package.replace('.', "/")))
        })
        .collect();
    packages.sort();
    packages.dedup();
    packages.join(",")
}

/// A property whose chain fixes its seed would be searched on one stream, round after round.
fn fixed_seed(plan: &Plan<'_>, asked: &Asked<'_>) -> Result<(), Failure> {
    let Some((_, fixed)) = plan
        .chosen
        .iter()
        .find(|(_, property)| property.seeded == Seeded::Chain)
    else {
        return Ok(());
    };
    let place = fixed
        .at
        .as_ref()
        .map_or_else(String::new, |at| format!(", at {}:{}", at.path, at.line));
    let others: Vec<&&Known> = plan
        .chosen
        .iter()
        .filter(|(_, p)| p.seeded != Seeded::Chain)
        .collect();
    let then = match others.first() {
        Some((_, other)) => format!(
            "To search the others:\n  proptastic fuzz --only={}{}",
            proptastic_hosts::quoted(&select::header(other)),
            dir_word(asked.words)
        ),
        None => "Take .seed(…) off its chain, then fuzz it.".to_string(),
    };
    Err(Code::FixedSeed.with(format!(
        "{} fixes its seed in its chain, .seed(0x{}…){place}, so fuzz would search one stream \
         round after round. {then}",
        names::shown(fixed),
        fixed
            .seed
            .trim_start_matches("0x")
            .chars()
            .take(4)
            .collect::<String>()
    )))
}

/// The directory as typed, after a command it prints: nothing for `.`.
pub fn dir_word(words: &Words) -> String {
    if words.dir == "." {
        String::new()
    } else {
        format!(" {}", proptastic_hosts::quoted(&words.dir))
    }
}

/// The answer to a search: what it found, the failures the properties already had, a hang, or
/// nothing found; the reports written. It's an error when no property could be searched to an
/// answer: each already failed, or an input of each hung.
fn answered(
    searched: &mut Searched,
    plan: &Plan<'_>,
    host: &dyn Host,
    asked: &Asked<'_>,
    (started, wanted): (proptastic_files::time::Instant, Vec<reports::Asked>),
) -> Result<Answer, Failure> {
    if let Some((what, tail)) = only_host_failed(searched) {
        return Err(host_failed(&what, &tail, searched));
    }
    let exit = searched.exit();
    let mut report = report(searched, plan, host, asked, started);
    let known: Vec<Known> = plan.chosen.iter().map(|known| (*known).clone()).collect();
    let files = report.files.clone();
    let sources = reports::Sources {
        line: asked.line,
        after: &known,
        files: &files,
        cwd: &asked.environment.cwd,
    };
    reports::write(&wanted, &mut report, &sources, exit);
    if searched.already.len() == plan.chosen.len() {
        return Err(failed_before(&searched.already, asked));
    }
    if let [(property, hang)] = &searched.hangs[..]
        && plan.chosen.len() == 1
    {
        return Err(hung(property, hang, asked));
    }
    let stdout = match asked.said.format {
        "jsonl" => formats::jsonl(&report, exit),
        "agent" => {
            let data: String = report
                .failed
                .iter()
                .map(|(_, f)| f.rendered.as_str())
                .collect();
            formats::agent(&report, &formats::token(&data))
        }
        _ => summary(searched, plan, &report, asked),
    };
    Ok(Answer {
        stdout,
        stderr: String::new(),
        exit,
    })
}

impl Searched {
    /// The status fuzz exits with: 1 when it found something new, whatever else it met; 130 when
    /// Ctrl-C stopped it; 3 when all it met was a failure a property already had, or an input that
    /// hung; else 0.
    fn exit(&self) -> u8 {
        if !self.found.is_empty() {
            1
        } else if self.stopped {
            130
        } else if !self.already.is_empty() || !self.hangs.is_empty() {
            3
        } else {
            0
        }
    }
}

/// What failed of the host, and its last lines, when that's all the search came to. What was found
/// is said first of all: beside it, or a failure a property already had, the host's is a note.
fn only_host_failed(searched: &mut Searched) -> Option<(String, Vec<String>)> {
    let (what, tail) = searched.host_failed.take()?;
    if searched.found.is_empty() && searched.already.is_empty() {
        return Some((what, tail));
    }
    searched.notes.push(format!(
        "{what}, so the search ended there. To see why, run it as proptastic did: {}",
        searched.ran
    ));
    None
}

/// The build, or a test binary, failed, as `what` says, and no property did: its last lines, and
/// how to run it.
fn host_failed(what: &str, tail: &[String], searched: &Searched) -> Failure {
    let lines: Vec<String> = tail.iter().map(|line| format!("\n  {line}")).collect();
    let remedy = proptastic_hosts::dotnet::remedy(tail);
    let tail = if lines.is_empty() {
        ".".to_string()
    } else {
        format!(". Its last lines:{}", lines.concat())
    };
    Code::HostFailed.with(format!(
        "{what}, and no property did{tail}\n{remedy}To see why, run it as proptastic did:\n  {}",
        searched.ran
    ))
}

/// Every property chosen `already` failed, so there was nothing to search: each with what it said
/// and how to see it.
fn failed_before(already: &[Already], asked: &Asked<'_>) -> Failure {
    let each: Vec<String> = already
        .iter()
        .map(|failing| {
            format!(
                "{} failed before its search began, on a pinned example, its saved counterexample \
                 or an input in its corpus{}",
                failing.name,
                colon(&failing.said)
            )
        })
        .collect();
    let commands: Vec<String> = already
        .iter()
        .map(|failing| {
            format!(
                "\n  proptastic run --only={}{}",
                proptastic_hosts::quoted(&failing.name),
                dir_word(asked.words)
            )
        })
        .collect();
    let them = if already.len() == 1 { "it" } else { "them" };
    Code::FailedBeforeSearch.with(format!(
        "{}\nFix that first, then fuzz. To see {them}:{}",
        each.join("\n"),
        commands.concat()
    ))
}

/// `: ` and what a failure said, where it said something.
fn colon(said: &str) -> String {
    let said = said.lines().next().unwrap_or_default().trim();
    if said.is_empty() {
        String::new()
    } else {
        format!(": {said}")
    }
}

/// An input of `property` ran past its limit: the file it was written to, and how to run it
/// again.
fn hung(property: &str, hang: &Path, asked: &Asked<'_>) -> Failure {
    let file = shown(hang, &asked.environment.cwd);
    Code::InputHung.with(format!(
        "an input of {property} ran past its limit, so its search ended there; it's in {file}, its \
         choices in the corpus's form. To search again, the hang aside:\n  proptastic fuzz{}",
        dir_word(asked.words)
    ))
}

/// What the person should know beside the finds: the properties not searched as they already
/// fail, each with how to see it, the inputs that hung, then the search's own notes.
fn notes(searched: &Searched, asked: &Asked<'_>) -> Vec<String> {
    let host = asked
        .line
        .value("host")
        .map_or_else(String::new, |host| format!(" --host={host}"));
    let already = searched.already.iter().map(|failing| {
        format!(
            "{} already fails, so fuzz didn't search it{}. To see it: proptastic run{host} \
             --only={}{}",
            failing.name,
            colon(&failing.said).trim_end_matches('.'),
            proptastic_hosts::quoted(&failing.id),
            dir_word(asked.words)
        )
    });
    let hangs = searched.hangs.iter().map(|(property, file)| {
        format!(
            "an input of {property} ran past its limit, so its search ended there; it's in {}, \
             its choices in the corpus's form",
            shown(file, &asked.environment.cwd)
        )
    });
    already
        .chain(hangs)
        .chain(searched.notes.iter().cloned())
        .collect()
}

/// `path` as typed from `here`: relative when it's within `here`, else whole.
pub fn shown(path: &Path, here: &Path) -> String {
    let path = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let here = std::fs::canonicalize(here).unwrap_or_else(|_| here.to_path_buf());
    path.strip_prefix(&here).map_or_else(
        |_| path.display().to_string(),
        |inside| inside.display().to_string(),
    )
}

/// The run's report, from what the search did: each property it found a counterexample for, then
/// each that already failed, with its event, and the search itself as `fuzz`.
fn report(
    searched: &Searched,
    plan: &Plan<'_>,
    host: &dyn Host,
    asked: &Asked<'_>,
    started: proptastic_files::time::Instant,
) -> Report {
    let mut report = Report {
        ran: searched.ran.clone(),
        project: asked.project.dir.display().to_string(),
        edition: asked.project.edition(),
        host: host.name().to_lowercase(),
        chosen: plan.chosen.iter().map(|(_, p)| p.id.clone()).collect(),
        duration_ms: u64::try_from(searched.elapsed.as_millis()).unwrap_or(u64::MAX),
        started: started.written(),
        files: host.files(),
        warnings: notes(searched, asked),
        fuzz: Some(fuzz_json(searched, plan, &asked.environment.cwd)),
        typed_host: asked.line.value("host").map(str::to_string),
        ..Report::default()
    };
    // In the order the properties were chosen, whichever worker was first to find.
    let found = |id: &str| searched.found.iter().any(|(found, _)| found == id);
    let already = |id: &str| searched.already.iter().any(|failing| failing.id == id);
    let finds = plan.chosen.iter().filter(|(_, p)| found(&p.id));
    let known = plan.chosen.iter().filter(|(_, p)| already(&p.id));
    for (module, property) in finds.chain(known) {
        let Some((failed, line)) = failure(module, &property.id) else {
            continue;
        };
        // A property that failed with no event this time has only an earlier run's.
        if already(&property.id) && failed.stamp.started() < Some(started) {
            continue;
        }
        report.events.insert(property.id.clone(), line.clone());
        report.lines.push(line);
        report.failed.push((property.id.clone(), failed));
    }
    report.hosted();
    report
}

/// The failure `id`'s event in `module`'s files says, and its line as the library wrote it.
fn failure(module: &proptastic_hosts::Module, id: &str) -> Option<(events::Failed, String)> {
    let line = std::fs::read_to_string(events::file(&module.files, id)).ok()?;
    match events::read(&module.files, id).ok()?? {
        Event::Failed(failed) => Some((*failed, line.trim().to_string())),
        _ => None,
    }
}

/// The report's `fuzz`: what was searched, and how.
fn fuzz_json(searched: &Searched, plan: &Plan<'_>, cwd: &Path) -> Value {
    let guided = searched.reached.is_some();
    json!({
        "guided": guided,
        "why": searched.notes.iter().find_map(|note| note.split_once(NOT_GUIDED).map(|(_, why)| why)),
        "cover": guided.then_some(plan.cover.as_str()),
        "durationMs": u64::try_from(searched.elapsed.as_millis()).unwrap_or(u64::MAX),
        "tries": searched.tries,
        "valid": searched.valid,
        "branchesReached": searched.reached,
        "branchesLoaded": searched.loaded,
        "kept": searched.kept,
        "seed": format!("{:#x}", plan.seed),
        "found": searched.found.iter().map(|(id, _)| id).collect::<Vec<_>>(),
        "alreadyFailing": searched.already.iter().map(|failing| &failing.id).collect::<Vec<_>>(),
        "hangs": searched.hangs.iter().map(|(_, file)| shown(file, cwd)).collect::<Vec<_>>(),
        "crashes": searched.crashes.iter().map(|file| shown(file, cwd)).collect::<Vec<_>>(),
    })
}

/// The human answer: each find's card and what to run next, the notes, then the line that
/// says what was searched.
fn summary(searched: &Searched, plan: &Plan<'_>, report: &Report, asked: &Asked<'_>) -> String {
    let color = asked.said.color;
    let mut out = String::new();
    let new = |id: &String| searched.found.iter().any(|(found, _)| found == id);
    for (id, failed) in report.failed.iter().filter(|(id, _)| new(id)) {
        let name = " Found ";
        let rule = glyphs::RULE.repeat(72 - name.chars().count());
        out.push_str(&format!("{name}{rule}\n\n"));
        out.push_str(&format!(
            "  {} {}  counterexample {}\n",
            paint::paint(color, paint::RED, glyphs::FAIL),
            paint::paint(color, paint::BOLD, &failed.stamp.property),
            paint::paint(color, paint::CYAN, failed.id.as_deref().unwrap_or("-"))
        ));
        for line in failed.rendered.lines() {
            out.push_str(&format!("    {line}\n").replace("    \n", "\n"));
        }
        let next = match &failed.id {
            Some(counterexample) => format!(
                "proptastic example {counterexample}{} · or propose: proptastic example \
                 {counterexample} --propose --reason=\"<why>\"{}",
                dir_word(asked.words),
                dir_word(asked.words)
            ),
            None => report.only(id),
        };
        out.push_str(&format!(
            "\n {} {next} · search again: {}\n\n",
            paint::paint(color, paint::BLUE, "Next:"),
            again(plan, asked)
        ));
    }
    for note in notes(searched, asked) {
        out.push_str(&format!(
            " {} {note}\n",
            paint::paint(color, paint::AMBER, "!")
        ));
    }
    if !report.reports.is_empty() {
        out.push_str(&format!(" Reports  {}\n", report.reports.join(" · ")));
    }
    if !out.is_empty() {
        out.push('\n');
    }
    out.push_str(&format!("{}\n", said(searched, plan)));
    out
}

/// The search again, as it was asked: `proptastic fuzz --seed=0x5eed` and the options that shaped
/// it, as given, the host `--host` chose among them.
fn again(plan: &Plan<'_>, asked: &Asked<'_>) -> String {
    let mut words = vec![format!("proptastic fuzz --seed={:#x}", plan.seed)];
    for name in [
        "host", "tries", "for", "workers", "only", "at", "skip", "cover",
    ] {
        words.extend(
            asked
                .line
                .values(name)
                .into_iter()
                .map(|value| format!("--{name}={}", proptastic_hosts::quoted(value))),
        );
    }
    format!("{}{}", words.join(" "), dir_word(asked.words))
}

/// `searched 31m · 2.1M tries · 1,204 of 3,977 branches in com/example · seed 0x5eed · nothing
/// found`.
pub fn said(searched: &Searched, plan: &Plan<'_>) -> String {
    let mut parts = vec![
        format!("searched {}", live::elapsed(searched.elapsed)),
        format!(
            "{} {}",
            live::count(searched.tries),
            if searched.tries == 1 { "try" } else { "tries" }
        ),
    ];
    if let (Some(reached), Some(loaded @ 1..)) = (searched.reached, searched.loaded) {
        parts.push(format!(
            "{} of {} branches in {}",
            thousands(reached),
            thousands(loaded),
            branches_in(searched, plan)
        ));
    }
    parts.push(format!("seed {:#x}", plan.seed));
    parts.push(found_said(searched));
    if !searched.already.is_empty() {
        let count = searched.already.len();
        let noun = if count == 1 { "property" } else { "properties" };
        parts.push(format!("{count} {noun} already failing"));
    }
    parts.join(" · ")
}

/// Where the branches `searched` counted are: the assemblies a search in the test apps covered,
/// or the crates or packages `--cover` names.
fn branches_in(searched: &Searched, plan: &Plan<'_>) -> String {
    match &searched.apps {
        Some(Apps::Covered(assemblies)) => assemblies.clone(),
        _ => counted_in(&plan.cover, searched.whole_binaries),
    }
}

/// What the search came to, as the summary says it: `found c657fb13a`, `found 2 counterexamples`,
/// or `nothing found`; `nothing new found` where a property already failed.
fn found_said(searched: &Searched) -> String {
    let nothing = if searched.already.is_empty() {
        "nothing found"
    } else {
        "nothing new found"
    };
    match &searched.found[..] {
        [(_, Some(id))] => format!("found {id}"),
        [(property, None)] => format!("found a counterexample of {property}"),
        [] if searched.stopped => format!("stopped with Ctrl-C, {nothing}"),
        [] => nothing.to_string(),
        finds => format!("found {} counterexamples", finds.len()),
    }
}

#[cfg(test)]
mod tests;
