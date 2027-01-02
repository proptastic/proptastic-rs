//! `run`: the build's own test runner runs the properties, and the CLI makes the settings arrive
//! and says what happened (decisions 49 and 50).
//!
//! 1. The manifests say which tests are properties. Before there's one, the first run runs every
//!    test and registers the properties it finds; after, a run runs only the properties, or those
//!    `--only`, `--at` and `--skip` choose, each by its exact id.
//! 2. Each setting goes to the tests as its `PROPTASTIC_*` variable, with `PROPTASTIC_COMMANDS`
//!    set to `proptastic`, so a failure's rerun line is this CLI's (decision 63). Every other
//!    `PROPTASTIC_*` already set passes through.
//! 3. The run's events are those that started since the CLI started the build (decision 61): the
//!    summary is made from them, never from the build's output.
//!
//! It exits 0 when every property chosen passed, 1 when one failed, and 3, `host-failed`, when the
//! build failed and no property did: the build itself, or a test that isn't a property. Gradle,
//! Maven, cargo, SwiftPM and Xcode run the same way; only the commands differ, which
//! `proptastic-hosts` writes. Under Xcode each variable is set again as `TEST_RUNNER_PROPTASTIC_*`,
//! as only those reach a test there (S12).
//! cargo builds the test binaries first, on a run of the properties chosen, so only those whose
//! binary it built run, by their exact paths: by `cargo test`, or by `cargo nextest run` where
//! nextest is installed, unless `--host=cargo` says otherwise (decision 132).

use std::path::Path;
use std::time::SystemTime;

use proptastic_files::events::{self, Event, Inconclusive};
use proptastic_files::manifest::{self, Property};
use proptastic_files::time::Instant;
use proptastic_hosts::cargo::Cargo;
use proptastic_hosts::dotnet::Dotnet;
use proptastic_hosts::gradle::Gradle;
use proptastic_hosts::maven::Maven;
use proptastic_hosts::process::{self, Output, Ran, Variable};
use proptastic_hosts::swiftpm::SwiftPM;
use proptastic_hosts::xcode::{Unchosen, Xcode};
use proptastic_hosts::{Host, Module, Whole};

use crate::corpus::dir_word;
use crate::failure::{Code, Failure};
use crate::line::Line;
use crate::project::{self, Project};
use crate::select::{self, Known, Named};
use crate::summary::{self, Report, Style};
use crate::{Answer, Environment};
use crate::{formats, overridden, reports};

/// How the run's answer is written: `--format`'s, and whether it's in colour.
#[derive(Debug, Clone, Copy)]
pub struct Said<'a> {
    pub format: &'a str,
    pub color: bool,
    /// Whether `--statistics` asked for what `Classify` counted.
    pub statistics: bool,
}

impl<'a> Said<'a> {
    /// The answer `line` asks for, in `format`, in colour or not.
    pub fn asked(format: &'a str, color: bool, line: &Line) -> Self {
        Said {
            format,
            color,
            statistics: line.flag("statistics"),
        }
    }

    /// Whether the answer is for a tool or an agent, as lines of JSON.
    fn streams(&self) -> bool {
        matches!(self.format, "agent" | "jsonl")
    }
}

/// Runs `line`'s properties in `project`, a Gradle, Maven, cargo, SwiftPM or Xcode build, typed as
/// `args`.
pub fn run(
    line: &Line,
    project: &Project,
    environment: &Environment,
    args: &[String],
    said: Said<'_>,
) -> Result<Answer, Failure> {
    let path = environment.get("PATH");
    let files = environment.get("PROPTASTIC_DIR");
    let asked = Asked {
        line,
        environment,
        args,
        said,
        project,
    };
    match &project.host {
        project::Host::Gradle => {
            let mut gradle = Gradle::at(&project.dir, path, files)
                .ok_or_else(|| no_host(&project.dir, "Gradle", "gradlew", "gradle"))?;
            // Gradle says the projects' paths, where a build has several, and on a first run
            // the test tasks to run: one configuration of the build, before the run.
            if gradle.modules || gradle.registered().is_empty() {
                if !said.streams() {
                    use std::io::Write as _;
                    let _ = writeln!(
                        std::io::stderr(),
                        "proptastic: asking Gradle for the build's projects and test tasks"
                    );
                }
                gradle.ask();
            }
            hosted(&gradle, &asked, &|_| Vec::new())
        }
        project::Host::Maven => {
            let maven = Maven::at(&project.dir, path, files)
                .ok_or_else(|| no_host(&project.dir, "Maven", "mvnw", "mvn"))?;
            let unincluded = |known: &[Known]| {
                let classes: Vec<&str> = known.iter().map(|(_, p)| p.class.as_str()).collect();
                not_included(&maven.not_included(&classes))
            };
            hosted(&maven, &asked, &unincluded)
        }
        project::Host::Cargo(workspace) => {
            let cargo = cargo(workspace, project, environment);
            hosted(&cargo, &asked, &|_| Vec::new())
        }
        project::Host::SwiftPM => {
            let swift = swiftpm(project, environment)?;
            hosted(&swift, &asked, &|_| Vec::new())
        }
        project::Host::Xcode => {
            let xcode = xcode_of(project, environment, &line.build)?;
            hosted(&xcode, &asked, &|_| Vec::new())
        }
        project::Host::Dotnet => {
            let dotnet = dotnet(project, environment)?;
            hosted(&dotnet, &asked, &|_| Vec::new())
        }
    }
}

/// The Xcode project `project` is, run by the `xcodebuild` on the PATH, `build` the words given for
/// it after `--`: what it builds and its scheme chosen, or why not, with the words that choose.
pub(crate) fn xcode_of(
    project: &Project,
    environment: &Environment,
    build: &[String],
) -> Result<Xcode, Failure> {
    let files = environment.get("PROPTASTIC_DIR");
    Xcode::at(&project.dir, environment.get("PATH"), files, build)
        .map_err(|unchosen| unchosen_said(&project.dir, &environment.cwd, &unchosen))
}

/// Why no Xcode run could be chosen in `dir`, with the words that choose one, typed in `cwd`.
fn unchosen_said(dir: &Path, cwd: &Path, unchosen: &Unchosen) -> Failure {
    let shown = dir.display();
    let place = if std::fs::canonicalize(cwd).is_ok_and(|cwd| cwd == dir) {
        String::new()
    } else {
        format!(" {}", proptastic_hosts::quoted(&shown.to_string()))
    };
    let tool = <crate::declared::Proptastic as tastic_cli::commands::Declaring>::TOOL;
    let choose = |option: &str, names: &[String]| -> String {
        names
            .iter()
            .map(|name| {
                let word = proptastic_hosts::quoted(name);
                format!("\n  {tool} run{place} -- {option} {word}")
            })
            .collect()
    };
    Code::Other.with(match unchosen {
        Unchosen::NoXcodebuild => format!(
            "{shown} is an Xcode project, and there's no xcodebuild on the PATH to run its tests \
             with: it comes with Xcode, on macOS. Install Xcode, and choose it with:\n  sudo \
             xcode-select --switch /Applications/Xcode.app"
        ),
        Unchosen::Containers(names) => format!(
            "{shown} has {}, so proptastic can't tell which to build: name one after --, and \
             later commands use the scheme it ran:{}",
            crate::select::listed(names.iter().map(String::as_str)),
            choose(
                if names[0].ends_with(".xcworkspace") {
                    "-workspace"
                } else {
                    "-project"
                },
                names
            )
        ),
        Unchosen::NoContainer => format!(
            "{shown} has no .xcworkspace, .xcodeproj or Package.swift for xcodebuild to build."
        ),
        Unchosen::Unlisted(tail) => format!(
            "xcodebuild couldn't list the schemes of {shown}. Its last lines:\n{}\nTo see why:\n  \
             cd {} && xcodebuild -list",
            tail.iter()
                .map(|line| format!("  {line}"))
                .collect::<Vec<_>>()
                .join("\n"),
            proptastic_hosts::quoted(&shown.to_string())
        ),
        Unchosen::NoSchemes => format!(
            "{shown} has no scheme for xcodebuild to test: share one in Xcode's Manage Schemes, \
             or name one after --:\n  {tool} run{place} -- -scheme <scheme>"
        ),
        Unchosen::Schemes(names) => format!(
            "{shown} has the schemes {}, and none is named as the project, so proptastic can't \
             tell which to test: name one after --, and later commands use the scheme it ran:{}",
            crate::select::listed(names.iter().map(String::as_str)),
            choose("-scheme", names)
        ),
    })
}

/// The Swift package `project` is, run by the `swift` on the PATH: none there is said.
pub(crate) fn swiftpm(project: &Project, environment: &Environment) -> Result<SwiftPM, Failure> {
    let files = environment.get("PROPTASTIC_DIR");
    SwiftPM::at(&project.dir, environment.get("PATH"), files).ok_or_else(|| {
        Code::Other.with(format!(
            "{} is a Swift package, by its Package.swift, and there's no swift on the PATH to run \
             its tests with. Put Swift's toolchain on the PATH, as swift.org's installer or Xcode \
             does, and run again.",
            project.dir.display()
        ))
    })
}

/// The C# or F# solution or project `project` is, run by the `dotnet` on the PATH: none there is
/// said.
pub(crate) fn dotnet(project: &Project, environment: &Environment) -> Result<Dotnet, Failure> {
    let files = environment.get("PROPTASTIC_DIR");
    Dotnet::at(&project.dir, environment.get("PATH"), files).ok_or_else(|| {
        let build = proptastic_hosts::dotnet::build_in(&project.dir).unwrap_or_default();
        let kind = if build.ends_with(".fsproj") {
            "an F#"
        } else {
            "a C#"
        };
        Code::Other.with(format!(
            "{} is {kind} project, by its {build}, and there's no dotnet on the PATH to run its \
             tests with. Install the .NET SDK, which puts dotnet on the PATH, and run again.",
            project.dir.display(),
        ))
    })
}

/// `workspace`'s tests, run from `project`'s directory, by nextest where the project says.
pub(crate) fn cargo(
    workspace: &proptastic_hosts::cargo::Workspace,
    project: &Project,
    environment: &Environment,
) -> Cargo {
    let files = environment.get("PROPTASTIC_DIR");
    Cargo::at(workspace.clone(), &project.dir, files).on_nextest(project.nextest)
}

/// What a run was asked: the line, as read and as typed, where, and how to answer.
#[derive(Clone, Copy)]
struct Asked<'a> {
    line: &'a Line,
    environment: &'a Environment,
    args: &'a [String],
    said: Said<'a>,
    project: &'a Project,
}

/// Runs the properties `asked` chooses on `host`; `warned` says what's worth a warning of the
/// properties known after the run.
fn hosted(
    host: &dyn Host,
    asked: &Asked<'_>,
    warned: &dyn Fn(&[Known]) -> Vec<String>,
) -> Result<Answer, Failure> {
    let Asked { line, args, .. } = *asked;
    let variables = variables(line)?;
    let asked_reports = reports::asked(line)?;
    let known = owned(host, known(&host.registered())?);
    let chosen = select::selected(&known, line, args)?;
    let first = known.is_empty();
    let began = std::time::Instant::now();
    let began_at = SystemTime::now();
    let start = Instant::from_system(began_at)
        .ok_or_else(|| Code::Other.with("this computer's clock is before 1970, so proptastic can't tell this run's events from older ones."))?;
    let planned = Planned {
        known: &known,
        chosen: &chosen,
        bare: !select::chooses(line),
        variables: &variables,
    };
    let Some((shown, ran, unmade)) = ran(host, &planned, asked)? else {
        return Ok(stopped(args));
    };
    let Some(replayed) = crash_replayed(host, &planned, asked, (began_at, start))? else {
        return Ok(stopped(args));
    };
    let after = owned(host, self::known(&host.registered())?);
    let report = Report {
        registered: first.then_some(after.len()),
        ran: shown,
        warnings: [warned(&after), unmade.said(), replayed].concat(),
        unmade: unmade.properties.into_iter().map(|(id, _)| id).collect(),
        project: asked.project.dir.display().to_string(),
        edition: asked.project.edition(),
        host: host.name().to_lowercase(),
        chosen: chosen.iter().map(|(_, p)| p.id.clone()).collect(),
        named: !planned.bare,
        duration_ms: u64::try_from(began.elapsed().as_millis()).unwrap_or(u64::MAX),
        started: start.written(),
        asked_reports,
        files: host.files(),
        typed_host: line.value("host").map(str::to_string),
        ..Report::default()
    };
    let new: Vec<&Known> = after
        .iter()
        .filter(|(_, p)| !first && !known.iter().any(|(_, had)| had.id == p.id))
        .collect();
    let report = Report {
        added: new.iter().map(|(_, p)| p.id.clone()).collect(),
        ..report
    };
    let ran_now: Vec<&Known> = if first {
        after.iter().collect()
    } else {
        chosen.iter().copied().chain(new).collect()
    };
    let found = found(&ran_now, start)?;
    let report = Report {
        ended: ended(&found, &known, &after),
        ..report
    };
    answered(&found, &after, &ran, report, *asked)
}

/// The properties found that started in this run and ended with no event: they failed a health
/// check, gave up, or their process died. A property writes its manifest line as it starts, with
/// the run's seed, so its line isn't the one it had before. One run again from the same fixed
/// seed writes the same line, so it can't be told from one that never started, and isn't here.
fn ended(found: &[Found<'_>], known: &[Known], after: &[Known]) -> Vec<String> {
    let line = |of: &[Known], (module, property): &Known| {
        of.iter()
            .find(|(had, one)| had.files == module.files && one.id == property.id)
            .map(|(_, one)| one.property.clone())
    };
    found
        .iter()
        .filter(|found| found.event.is_none())
        .filter(|found| {
            let now = line(after, found.known);
            now.is_some() && now != line(known, found.known)
        })
        .map(|found| found.known.1.id.clone())
        .collect()
}

/// What a run is to run: the properties the manifests have, those chosen, whether none of
/// `--only`, `--at` and `--skip` chose them, and the variables the build runs with.
struct Planned<'a> {
    known: &'a [Known],
    chosen: &'a [&'a Known],
    bare: bool,
    variables: &'a [Variable],
}

/// The properties of `known` that `host` runs from where it runs.
pub(crate) fn owned(host: &dyn Host, known: Vec<Known>) -> Vec<Known> {
    known
        .into_iter()
        .filter(|(_, property)| host.owns(property))
        .collect()
}

/// The properties chosen whose test binary the build didn't make, each by its id and that
/// binary's, and the binaries it made (decision 125).
#[derive(Debug, Default)]
struct Unmade {
    properties: Vec<(String, String)>,
    built: Vec<String>,
}

impl Unmade {
    /// Of the properties `chosen`, those whose binary on `host` isn't one of those `built`.
    fn of(host: &dyn Host, chosen: &[&Known], built: Vec<String>) -> Unmade {
        let properties = chosen
            .iter()
            .filter_map(|(_, property)| {
                let binary = host.binary(property)?;
                let made = built.iter().any(|id| id == binary);
                (!made).then(|| (property.id.clone(), binary.to_string()))
            })
            .collect();
        Unmade { properties, built }
    }

    /// What the run says of them: nothing when there are none.
    fn said(&self) -> Vec<String> {
        if self.properties.is_empty() {
            return Vec::new();
        }
        vec![summary::unmade(&self.properties, &self.built)]
    }
}

/// The build run as `planned`, its command as shown, and the properties chosen whose binary it
/// didn't make; or `None` when Ctrl-C stopped it. On a host that builds its tests apart, they're
/// built first, and only the properties chosen whose tests were built run: when the build fails,
/// or builds none of them, it's the build that's said.
fn ran(
    host: &dyn Host,
    planned: &Planned<'_>,
    asked: &Asked<'_>,
) -> Result<Option<(String, Ran, Unmade)>, Failure> {
    let build = &asked.line.build;
    let mut runnable = planned.chosen.to_vec();
    let mut unmade = Unmade::default();
    if let Some(building) = host.build(build).filter(|_| !planned.known.is_empty()) {
        let shown = building.shown(&asked.environment.cwd);
        let output = said(asked.said, "building", &shown);
        let read = caught(|| process::read(&building, planned.variables, output));
        let (built, said) = match read {
            Ok(_) if tastic_terminal::stopping() => return Ok(None),
            read => read.map_err(|error| couldnt_run(&shown, &error))?,
        };
        let ids = host.built(&said);
        runnable.retain(|(_, property)| host.runs(property, &ids));
        unmade = Unmade::of(host, planned.chosen, ids);
        if !built.passed() || runnable.is_empty() {
            return Ok(Some((shown, built, unmade)));
        }
    }
    let invocation = invocation(host, planned.known, &runnable, planned.bare, build);
    let shown = invocation.shown(&asked.environment.cwd);
    let output = said(asked.said, "running", &shown);
    match caught(|| process::run(&invocation, planned.variables, output)) {
        Ok(_) if tastic_terminal::stopping() => Ok(None),
        ran => ran
            .map(|ran| Some((shown.clone(), ran, unmade)))
            .map_err(|error| couldnt_run(&shown, &error)),
    }
}

/// The tests whose property's try ended their process since the run began (S10), as `began` says it
/// twice, by the clock and as the events stamp it, run once more with the same variables: the
/// library sees the crash its running file marked, replays the try in child processes, shrinks it
/// there and reports it as any failure. What the run says of it, nothing when no try crashed, or
/// the crashes were reported; `None` when Ctrl-C stopped it. A crash of a property the manifest
/// doesn't have yet, as one on a pinned example is, runs every test once more.
fn crash_replayed(
    host: &dyn Host,
    planned: &Planned<'_>,
    asked: &Asked<'_>,
    began: (SystemTime, Instant),
) -> Result<Option<Vec<String>>, Failure> {
    let places = host.crashed(began.0);
    let known = owned(host, known(&host.registered())?);
    let at = |property: &Property| {
        let at = property.at.as_ref()?;
        Some(format!("{}:{}", at.path, at.line))
    };
    let crashed: Vec<(&Module, &Property)> = known
        .iter()
        .filter(|(_, property)| at(property).is_some_and(|place| places.contains(&place)))
        .filter(|(module, property)| !reported_since(module, property, began.1))
        .map(|(module, property)| (module, &property.property))
        .collect();
    let unknown = places
        .iter()
        .any(|place| !known.iter().any(|(_, p)| at(p).as_ref() == Some(place)));
    if crashed.is_empty() && !unknown {
        return Ok(Some(Vec::new()));
    }
    let build = &asked.line.build;
    let invocation = if unknown {
        host.everything(build)
    } else {
        host.only(&crashed, &[], build)
    };
    let shown = invocation.shown(&asked.environment.cwd);
    let output = said(asked.said, "replaying a crash, running", &shown);
    match caught(|| process::run(&invocation, planned.variables, output)) {
        Ok(_) if tastic_terminal::stopping() => Ok(None),
        Ok(_) => Ok(Some(vec![crashes_said(&places, &shown)])),
        Err(error) => Err(couldnt_run(&shown, &error)),
    }
}

/// Whether `property` in `module` wrote an event since `start`.
fn reported_since(module: &Module, property: &Property, start: Instant) -> bool {
    let event = events::read(&module.files, &property.id).ok().flatten();
    event.is_some_and(|event| event.started_since(start))
        || ended_since(module, &property.id, start).is_some()
}

/// What a run says of the tries at `places` that crashed their test's process, replayed by `shown`.
fn crashes_said(places: &[String], shown: &str) -> String {
    let (tries, processes) = if places.len() == 1 {
        ("A try of the property", "its test's process")
    } else {
        ("Tries of the properties", "their tests' processes")
    };
    format!(
        "{tries} at {} crashed {processes}, so proptastic ran {shown} once more, and the library \
         replayed the crash in child processes.",
        select::listed(places.iter().map(String::as_str))
    )
}

/// Where the build's output goes as `said` asks: kept back for a tool or an agent; else shown,
/// after a line saying what proptastic is `doing`, running `shown`.
fn said(said: Said<'_>, doing: &str, shown: &str) -> Output {
    if said.streams() {
        return Output::Kept;
    }
    use std::io::Write as _;
    let _ = writeln!(std::io::stderr(), "proptastic: {doing} {shown}");
    Output::Shown
}

/// The command `shown` couldn't be started.
fn couldnt_run(shown: &str, error: &std::io::Error) -> Failure {
    Code::Other.with(format!("couldn't run {shown}: {error}"))
}

/// The command that runs `chosen` among `known` on `host`: every test on a first run, before any
/// manifest; else the properties chosen, and on a `bare` run, with no `--only`, `--at` or `--skip`, the
/// classes changed since, whole.
fn invocation(
    host: &dyn Host,
    known: &[Known],
    chosen: &[&Known],
    bare: bool,
    build: &[String],
) -> proptastic_hosts::Invocation {
    if known.is_empty() {
        return host.everything(build);
    }
    let pairs: Vec<_> = chosen
        .iter()
        .map(|(module, property)| (module, &property.property))
        .collect();
    let whole = if bare { added(host, known) } else { Vec::new() };
    host.only(&pairs, &whole, build)
}

/// The test classes to run whole beside the properties, so a property added since the manifests
/// were written is registered: each class whose source calls `forAll` and changed since its
/// module's manifest. It runs under the task of a property it has, else, on Gradle, the task its
/// source set is named for, `docsTest` for `src/docsTest`.
fn added(host: &dyn Host, known: &[Known]) -> Vec<Whole> {
    let mut whole = Vec::new();
    for module in host.registered() {
        let written = std::fs::metadata(module.files.join(manifest::FILE))
            .and_then(|metadata| metadata.modified());
        let Ok(written) = written else {
            continue;
        };
        for (class, set) in host.added(&module, written) {
            let had = known
                .iter()
                .find(|(theirs, p)| *theirs == module && p.class == class)
                .and_then(|(_, p)| p.task.clone());
            let task = had.or_else(|| (host.name() == "Gradle").then_some(set));
            whole.push(Whole {
                module: module.clone(),
                class,
                task,
            });
        }
    }
    whole
}

/// The properties each registered module's manifest has, with the module.
pub(crate) fn known(modules: &[Module]) -> Result<Vec<Known>, Failure> {
    let mut known = Vec::new();
    for module in modules {
        let unread = |error| Code::Disk.with(format!("couldn't read the manifest: {error}"));
        let manifest = manifest::read(&module.files).map_err(unread)?;
        let mut display_names = manifest::read_display_names(&module.files).map_err(unread)?;
        for property in manifest
            .map(|manifest| manifest.properties)
            .unwrap_or_default()
        {
            let display_name = display_names.remove(&property.id);
            known.push((
                module.clone(),
                Named {
                    property,
                    display_name,
                },
            ));
        }
    }
    Ok(known)
}

/// What the run found of each property chosen: its event, if it wrote one since `start`, with
/// the event's line as the library wrote it.
struct Found<'a> {
    known: &'a Known,
    event: Option<(Event, String)>,
    /// Its event when it failed with no counterexample, which [`Event`] doesn't have.
    inconclusive: Option<Inconclusive>,
}

fn found<'a>(chosen: &[&'a Known], start: Instant) -> Result<Vec<Found<'a>>, Failure> {
    let mut found = Vec::new();
    for known in chosen {
        let (module, property) = known;
        let unread = |error| Code::Disk.with(format!("couldn't read an event: {error}"));
        let event = events::read(&module.files, &property.id).map_err(unread)?;
        let line = event
            .as_ref()
            .and_then(|_| std::fs::read_to_string(events::file(&module.files, &property.id)).ok());
        let inconclusive = ended_since(module, &property.id, start);
        found.push(Found {
            known,
            event: event
                .filter(|event| inconclusive.is_some() || event.started_since(start))
                .zip(line.map(|line| line.trim().to_string())),
            inconclusive,
        });
    }
    Ok(found)
}

/// The event of the property `id` of `module`, when it failed with no counterexample and started
/// since `start`; none where the file can't be read, which reading its event says.
pub(crate) fn ended_since(module: &Module, id: &str, start: Instant) -> Option<Inconclusive> {
    let event = events::read_inconclusive(&module.files, id)
        .ok()
        .flatten()?;
    let began = event.stamp.started()?;
    (began >= start).then_some(event)
}

/// Each property found, put with the passes, the failures or those that didn't run, its event's
/// line kept.
fn sorted(found: &[Found<'_>], report: &mut Report) {
    for found in found {
        let id = found.known.1.id.clone();
        match &found.event {
            Some((_, line)) if let Some(inconclusive) = &found.inconclusive => {
                report.events.insert(id.clone(), line.clone());
                report.inconclusive.push((id, inconclusive.clone()));
                report.lines.push(line.clone());
            }
            Some((Event::Passed(passed), line)) => {
                report.events.insert(id.clone(), line.clone());
                report.passed.push((id, (**passed).clone()));
                report.lines.push(line.clone());
            }
            Some((Event::Failed(failed), line)) => {
                report.events.insert(id.clone(), line.clone());
                report.failed.push((id, (**failed).clone()));
                report.lines.push(line.clone());
            }
            _ => report.missing.push(id),
        }
    }
}

/// The properties that ran, as the manifest has them after the run, each with whether its saved
/// counterexample failed again, so its seed was that counterexample's.
fn ran_with<'a>(after: &'a [Known], report: &Report) -> Vec<(&'a Property, bool)> {
    after
        .iter()
        .map(|(_, property)| &property.property)
        .filter_map(|property| {
            let id = &property.id;
            let failed = report.failed.iter().find(|(had, _)| had == id);
            let replayed = failed.is_some_and(|(_, failed)| failed.tries == Some(0));
            let ran = report.events.contains_key(id);
            ran.then_some((property, replayed))
        })
        .collect()
}

/// `report` in the format `said` asks for.
fn rendered(report: &Report, said: Said<'_>, exit: u8) -> String {
    match said.format {
        "jsonl" => formats::jsonl(report, exit),
        "agent" => formats::agent(report, &formats::token(&report.printed())),
        _ => summary::render(
            report,
            Style {
                color: said.color,
                concise: said.format == "concise",
                statistics: said.statistics,
            },
        ),
    }
}

/// The answer to a run that `ran`, its `report` begun: the summary, or under the agent and jsonl
/// formats the run's events a line each; and its exit, or `host-failed` when the build failed and
/// no property did.
fn answered(
    found: &[Found<'_>],
    after: &[Known],
    ran: &Ran,
    mut report: Report,
    asked: Asked<'_>,
) -> Result<Answer, Failure> {
    let said = asked.said;
    sorted(found, &mut report);
    report.hosted();
    report.overridden = overridden::overridden(asked.line, &ran_with(after, &report));
    // Rust's settings are its environment's alone (E1): only a chain's own `.seed(…)` beats an
    // option, and a property whose saved counterexample failed again kept its last line.
    if asked.project.edition() == "rust" {
        report.overridden.retain(|overridden| overridden.chain);
    }
    let failed_host = report.failures() == 0 && !ran.passed();
    report.build_failed = failed_host;
    if !failed_host && report.passed.is_empty() && report.failures() == 0 {
        let words = project::words(asked.line)?;
        return Err(nothing_ran(&report, &dir_word(&words)));
    }
    let exit = if failed_host {
        Code::HostFailed.exit()
    } else {
        u8::from(report.failures() > 0)
    };
    let wanted = std::mem::take(&mut report.asked_reports);
    let files = report.files.clone();
    let sources = reports::Sources {
        line: asked.line,
        after,
        files: &files,
        cwd: &asked.environment.cwd,
    };
    reports::write(&wanted, &mut report, &sources, exit);
    if failed_host {
        let remedy = if ran.tail.is_empty() {
            proptastic_hosts::dotnet::likely_remedy(&asked.project.dir)
        } else {
            proptastic_hosts::dotnet::remedy(&ran.tail)
        };
        return Ok(host_failed(&report, ran, &remedy, said));
    }
    let stdout = rendered(&report, said, exit);
    Ok(Answer {
        stdout,
        stderr: String::new(),
        exit,
    })
}

/// The build failed and no property did: what's known, the build's last lines when they were
/// kept, the `remedy` where there is one, and the command to see it all, exit 3.
fn host_failed(report: &Report, ran: &Ran, remedy: &str, said: Said<'_>) -> Answer {
    let headline = if !report.ended.is_empty() {
        format!("the build failed. {}", summary::ended(&report.ended))
    } else if report.passed.is_empty() {
        "the build failed before any property ran.".to_string()
    } else {
        "the build failed, and no property did: a test that isn't a property failed, or the \
         build did."
            .to_string()
    };
    let exited = match ran.exit {
        Some(code) => format!("It exited with {code}"),
        None => "It was stopped by a signal".to_string(),
    };
    let tail = if ran.tail.is_empty() {
        ".".to_string()
    } else {
        let lines: Vec<String> = ran.tail.iter().map(|line| format!("  {line}")).collect();
        format!(". Its last lines:\n{}", lines.join("\n"))
    };
    let failure = Code::HostFailed.with(format!(
        "{headline}\n{exited}{tail}\n{remedy}To see why, run it as proptastic did:\n  {}",
        report.ran
    ));
    let event = failure.event(Some(report.edition));
    let stdout = match said.format {
        "jsonl" => {
            let mut lines = format!("{}\n", formats::started(report));
            for line in &report.lines {
                lines.push_str(&format!("{line}\n"));
            }
            format!("{lines}{event}\n")
        }
        "agent" => format!("{event}\n"),
        _ => summary::render(
            report,
            Style {
                color: said.color,
                concise: said.format == "concise",
                statistics: said.statistics,
            },
        ),
    };
    Answer {
        stdout,
        stderr: failure.rendered(),
        exit: failure.code.exit(),
    }
}

/// `run`, the first Ctrl-C stopping the build it runs, which the CLI waits for; a second ends the
/// CLI at once.
fn caught<T>(run: impl FnOnce() -> std::io::Result<T>) -> std::io::Result<T> {
    tastic_terminal::catch_interrupts(true);
    let ran = run();
    tastic_terminal::catch_interrupts(false);
    ran
}

/// Ctrl-C stopped the build: nothing it left is reported, exit 130.
fn stopped(args: &[String]) -> Answer {
    let typed: Vec<String> = args
        .iter()
        .map(|arg| proptastic_hosts::option_quoted(arg))
        .collect();
    let shown = format!("proptastic {}", typed.join(" "));
    Answer {
        stdout: String::new(),
        stderr: format!(
            "proptastic: stopped with Ctrl-C, so the build was stopped and nothing it left is \
             reported. To run it again:\n  {shown}\n"
        ),
        exit: 130,
    }
}

/// The build passed, and no property chosen wrote an event; `dir` is the directory as typed after
/// a command.
fn nothing_ran(report: &Report, dir: &str) -> Failure {
    if !report.warnings.is_empty() {
        return Code::Other.with(format!(
            "{} passed, and no property ran. {}",
            report.ran,
            report.warnings.join(" ")
        ));
    }
    if report.registered.is_some() {
        let for_all = if report.edition == "rust" {
            "for_all"
        } else {
            "forAll"
        };
        return Code::Other.with(format!(
            "{} ran every test, and none was a property: no test called {for_all}, so there's \
             nothing for proptastic to run.\nTo see why: proptastic doctor{dir}",
            report.ran
        ));
    }
    if !report.ended.is_empty() {
        return Code::Other.with(format!(
            "{} passed, and no property finished. {}",
            report.ran,
            summary::ended(&report.ended)
        ));
    }
    if report.named {
        return none_selected(report);
    }
    Code::Other.with(format!(
        "{} passed, and none of the properties chosen ran: {}. If they're gone or renamed, \
         delete the manifest, properties.json, and run again to register the properties afresh.",
        report.ran,
        report.missing.join(", ")
    ))
}

/// The build passed, and no property `--only` or `--at` named wrote an event: the test runner's
/// filter, made from the manifest's ids, selected no test, so the mapping from a property's id to
/// the host's filter is the first suspect, not the manifest.
fn none_selected(report: &Report) -> Failure {
    let one = report.missing.len() == 1;
    Code::Other.with(format!(
        "{} passed, and the test runner selected no test for {}: the host's filter matched no \
         test, though the manifest has {}, {}",
        report.ran,
        crate::select::listed(report.missing.iter().map(String::as_str)),
        if one { "it" } else { "them" },
        crate::summary::unselected(one),
    ))
}

/// The variables the build runs with: each setting asked for, and `PROPTASTIC_COMMANDS`, so a
/// rerun line is the CLI's; `PROPTASTIC_EVENTS` taken away, as the run is read from its events.
fn variables(line: &Line) -> Result<Vec<Variable>, Failure> {
    let set = |name: &str, value: &str| Variable::Set(name.to_string(), value.to_string());
    let mut variables = vec![
        set("PROPTASTIC_COMMANDS", "proptastic"),
        Variable::Removed("PROPTASTIC_EVENTS".to_string()),
    ];
    for (option, variable) in [
        ("seed", "PROPTASTIC_SEED"),
        ("tries", "PROPTASTIC_TRIES"),
        ("profile", "PROPTASTIC_PROFILE"),
        ("color", "PROPTASTIC_COLOR"),
    ] {
        if let Some(value) = line.value(option) {
            variables.push(set(variable, value));
        }
    }
    if line.flag("replay") {
        if let Some(tries) = line.value("tries") {
            return Err(Code::OptionValue.with(format!(
                "--replay runs no new tries, so it doesn't go with --tries={tries}: give one or \
                 the other."
            )));
        }
        variables.push(match line.token() {
            Some(token) => set("PROPTASTIC_REPLAY", token),
            None => set("PROPTASTIC_TRIES", "0"),
        });
    }
    if line.flag("no-shrink") {
        variables.push(set("PROPTASTIC_SHRINK", "false"));
    }
    if line.flag("statistics") {
        variables.push(set("PROPTASTIC_STATISTICS", "on"));
    }
    if line.flag("tokens") {
        variables.push(set("PROPTASTIC_TOKENS", "on"));
    }
    Ok(variables)
}

/// The host that runs `project`'s tests, for a command that reads what its runs left and may run
/// one property: Gradle asked for the build's projects first when `asked` and it has several, so
/// a property runs under its own project's task.
pub(crate) fn host(
    project: &Project,
    environment: &Environment,
    asked: bool,
) -> Result<Box<dyn Host>, Failure> {
    let path = environment.get("PATH");
    let files = environment.get("PROPTASTIC_DIR");
    match &project.host {
        project::Host::Gradle => {
            let mut gradle = Gradle::at(&project.dir, path, files)
                .ok_or_else(|| no_host(&project.dir, "Gradle", "gradlew", "gradle"))?;
            if asked && gradle.modules {
                gradle.ask();
            }
            Ok(Box::new(gradle))
        }
        project::Host::Maven => Ok(Box::new(
            Maven::at(&project.dir, path, files)
                .ok_or_else(|| no_host(&project.dir, "Maven", "mvnw", "mvn"))?,
        )),
        project::Host::Cargo(workspace) => Ok(Box::new(cargo(workspace, project, environment))),
        project::Host::SwiftPM => Ok(Box::new(swiftpm(project, environment)?)),
        project::Host::Xcode => Ok(Box::new(xcode_of(project, environment, &[])?)),
        project::Host::Dotnet => Ok(Box::new(dotnet(project, environment)?)),
    }
}

/// No wrapper, and the build tool `name` isn't on the PATH as `program`.
fn no_host(dir: &Path, name: &str, wrapper: &str, program: &str) -> Failure {
    Code::Other.with(format!(
        "{} is a {name} build, and there's no {name} wrapper ({wrapper}) in it or above it, nor \
         {program} on the PATH, to run its tests with. Add the build's wrapper, or put {name} on \
         the PATH, and run again.",
        dir.display()
    ))
}

/// The classes that call `forAll` and that Surefire doesn't run, as the pom stands, said with the
/// include that runs them.
fn not_included(classes: &[String]) -> Vec<String> {
    let Some(first) = classes.first() else {
        return Vec::new();
    };
    let simple = |class: &str| class.rsplit('.').next().unwrap_or(class).to_string();
    let include = if classes.iter().all(|class| class.ends_with("Properties")) {
        "**/*Properties.java".to_string()
    } else {
        format!("**/{}.java", simple(first))
    };
    let names: Vec<String> = classes.iter().map(|class| simple(class)).collect();
    let (they, them) = if names.len() == 1 {
        ("it calls", "it")
    } else {
        ("they call", "them")
    };
    vec![format!(
        "Surefire didn't run {}, though {they} forAll: it runs only classes named *Test, Test*, \
         *Tests or *TestCase unless the pom includes others. To run {them}, add \
         <include>{include}</include> to Surefire's <includes> in pom.xml.",
        select::listed(names.iter().map(String::as_str))
    )]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// A Rust project in `/w/bank`, its tests run by nextest when `nextest` says.
    fn rust(nextest: bool) -> Project {
        let workspace = proptastic_hosts::cargo::Workspace {
            root: PathBuf::from("/w"),
            target: PathBuf::from("/w/target"),
            proptastic: true,
            packages: Vec::new(),
        };
        Project {
            dir: PathBuf::from("/w/bank"),
            host: project::Host::Cargo(workspace),
            nextest,
        }
    }

    /// A property of the manifest's, by its id and class.
    fn property(id: &str, class: &str) -> Property {
        serde_json::from_value(serde_json::json!({
            "id": id, "class": class, "method": "m", "signature": "m", "key": id,
            "domains": "", "seed": "0x1", "seeded": "random", "tries": 100,
            "budget": null, "profile": "local", "at": null,
        }))
        .unwrap()
    }

    #[test]
    fn an_event_with_no_counterexample_is_this_runs_from_the_moment_it_started() {
        let files = std::env::temp_dir().join(format!("proptastic-ended-{}", std::process::id()));
        let line =
            include_str!("../../proptastic-files/tests/fixtures/events/failed-a-health-check.json");
        let file = events::file(&files, "A#a");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, line).unwrap();
        let module = Module {
            dir: files.clone(),
            files: files.clone(),
            path: String::new(),
        };
        let since = |text: &str| {
            let start = Instant::parse(text).unwrap();
            ended_since(&module, "A#a", start).is_some()
        };
        assert!(since("2026-12-03T03:56:14.945Z"));
        assert!(!since("2026-12-03T03:56:14.946Z"));
        let long_ago = Instant::parse("1970-01-01T00:00:00Z").unwrap();
        assert!(ended_since(&module, "A#none", long_ago).is_none());
        let undated = line.replace("2026-12-03T03:56:14.945Z", "today");
        std::fs::write(events::file(&files, "A#a"), undated).unwrap();
        assert!(ended_since(&module, "A#a", long_ago).is_none());
        std::fs::remove_dir_all(files).ok();
    }

    #[test]
    fn a_property_whose_line_this_run_wrote_and_no_event_ended_early() {
        let known = |files: &str, id: &str, seed: &str| -> Known {
            let module = Module {
                dir: PathBuf::from("/w"),
                files: PathBuf::from(files),
                path: String::new(),
            };
            let mut property = property(id, "A");
            property.seed = seed.to_string();
            (module, property.into())
        };
        let before = [
            known("/a", "A#again", "0x1"),
            known("/a", "A#gone", "0x1"),
            known("/a", "A#started", "0x1"),
            known("/b", "A#started", "0x2"),
            known("/a", "A#taken away", "0x1"),
        ];
        let after = [
            known("/a", "A#again", "0x1"),
            known("/a", "A#first", "0x2"),
            known("/a", "A#gone", "0x1"),
            known("/b", "A#started", "0x2"),
            known("/a", "A#started", "0x2"),
        ];
        let quiet: Vec<Found<'_>> = before
            .iter()
            .chain(&after[1..2])
            .map(|known| Found {
                known,
                event: None,
                inconclusive: None,
            })
            .collect();
        assert_eq!(ended(&quiet, &before, &after), ["A#started", "A#first"]);
    }

    #[test]
    fn only_a_property_with_a_binary_the_build_didnt_make_is_unmade() {
        let workspace = proptastic_hosts::cargo::Workspace {
            root: PathBuf::from("/w"),
            target: PathBuf::from("/w/target"),
            proptastic: true,
            packages: Vec::new(),
        };
        let cargo = Cargo::at(workspace, Path::new("/w"), None);
        let module = Module {
            dir: PathBuf::from("/w"),
            files: PathBuf::from("/w/target/proptastic"),
            path: String::new(),
        };
        let known: Vec<Known> = [
            ("time::integration a", "time::integration"),
            ("time::tests b", "time::tests"),
            ("leap-february", "time::tests"),
        ]
        .map(|(id, class)| (module.clone(), property(id, class).into()))
        .to_vec();
        let chosen: Vec<&Known> = known.iter().collect();
        let unmade = Unmade::of(&cargo, &chosen, vec!["time::tests".to_string()]);
        assert_eq!(
            unmade.properties,
            [(
                "time::integration a".to_string(),
                "time::integration".to_string()
            )]
        );
        assert_eq!(unmade.built, ["time::tests"]);
        assert_eq!(Unmade::default().said(), Vec::<String>::new());
    }

    #[test]
    fn an_xcode_run_not_chosen_is_said_with_the_words_that_choose_it() {
        let dir = std::fs::canonicalize(std::env::temp_dir()).unwrap();
        let said = |unchosen: Unchosen| unchosen_said(&dir, Path::new("/"), &unchosen).message;
        let place = format!(" {}", proptastic_hosts::quoted(&dir.display().to_string()));
        let two = vec!["A.xcworkspace".to_string(), "B.xcworkspace".to_string()];
        assert!(said(Unchosen::Containers(two)).ends_with(&format!(
            "use the scheme it ran:\n  proptastic run{place} -- -workspace A.xcworkspace\n  \
                 proptastic run{place} -- -workspace B.xcworkspace"
        )));
        let projects = vec!["A.xcodeproj".to_string(), "B.xcodeproj".to_string()];
        assert!(said(Unchosen::Containers(projects)).contains(" -- -project A.xcodeproj\n"));
        assert_eq!(
            said(Unchosen::NoContainer),
            format!(
                "{} has no .xcworkspace, .xcodeproj or Package.swift for xcodebuild to build.",
                dir.display()
            )
        );
        assert!(said(Unchosen::NoSchemes).ends_with(&format!(
            "name one after --:\n  proptastic run{place} -- -scheme <scheme>"
        )));
        let unlisted = said(Unchosen::Unlisted(vec!["a".to_string(), "b".to_string()]));
        assert!(unlisted.contains(". Its last lines:\n  a\n  b\nTo see why:\n  cd "));
        let here = unchosen_said(&dir, &dir, &Unchosen::NoSchemes).message;
        assert!(
            here.ends_with(":\n  proptastic run -- -scheme <scheme>"),
            "{here}"
        );
        assert_eq!(
            unchosen_said(&dir, &dir, &Unchosen::NoXcodebuild).code,
            Code::Other
        );
    }

    #[test]
    fn a_property_named_that_the_runner_selected_no_test_for_blames_the_filter() {
        let report = |missing: &[&str], named: bool| Report {
            ran: "swift test --filter 'SorterTests.Outer.Inner/testKeepsSize$'".to_string(),
            missing: missing.iter().map(|id| (*id).to_string()).collect(),
            named,
            ..Report::default()
        };
        let one = nothing_ran(
            &report(&["SorterTests.Outer.Inner/testKeepsSize"], true),
            "",
        );
        assert_eq!(one.code, Code::Other);
        assert_eq!(
            one.message,
            "swift test --filter 'SorterTests.Outer.Inner/testKeepsSize$' passed, and the test \
             runner selected no test for SorterTests.Outer.Inner/testKeepsSize: the host's \
             filter matched no test, though the manifest has it, so the filter proptastic made \
             from its id names its test otherwise than the runner does. If it's gone or renamed \
             instead, delete the manifest, properties.json, and run again to register the \
             properties afresh."
        );
        let two = nothing_ran(&report(&["A/a", "B/b"], true), "").message;
        assert!(
            two.contains(
                "selected no test for A/a and B/b: the host's filter matched no test, though the \
                 manifest has them, so the filters proptastic made from their ids name their \
                 tests otherwise than the runner does. If they're gone or renamed instead"
            ),
            "{two}"
        );
        let bare = nothing_ran(&report(&["A/a"], false), "").message;
        assert!(
            bare.ends_with(
                "passed, and none of the properties chosen ran: A/a. If they're gone or \
                 renamed, delete the manifest, properties.json, and run again to register the \
                 properties afresh."
            ),
            "{bare}"
        );
    }

    #[test]
    fn a_crash_replayed_is_said_with_its_place_and_the_command() {
        let one = crashes_said(&["Days.swift:11".to_string()], "swift test");
        assert!(one.starts_with("A try of the property at Days.swift:11 crashed its test's"));
        let two = crashes_said(
            &["A.swift:1".to_string(), "B.swift:2".to_string()],
            "swift test",
        );
        assert_eq!(
            two,
            "Tries of the properties at A.swift:1 and B.swift:2 crashed their tests' processes, \
             so proptastic ran swift test once more, and the library replayed the crash in child \
             processes."
        );
    }

    /// The tests that start a process or wait on the clock: the end-to-end tier.
    mod e2e;
}
