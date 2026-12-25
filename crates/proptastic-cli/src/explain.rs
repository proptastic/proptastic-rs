//! `explain`: what proptastic knows of a property from its last run (decision 57), in mutastic's
//! shape: a headline with the file and line, the facts aligned on their colons, then About. Its
//! `how sure` fact is decision 41's long form, worked from the numbers the event holds; with an
//! outcome, where the outcome sits in the model, its share of the last run and the smallest input
//! that reached it. Bare, every property the manifests have, a line each.
//!
//! It reads the manifest, the events, a saved counterexample, the proposals and the corpus, and
//! runs the property once only when there's no last run of it. It explains, it doesn't judge: it
//! exits 0 whatever it finds.

use std::path::{Path, PathBuf};

use proptastic_files::events::{self, Event, Failed, Inconclusive, Outcome, Passed, Stamp};
use proptastic_files::manifest::Property;
use proptastic_files::proposals::{self, Proposal};
use proptastic_files::{corpus, counterexamples};
use proptastic_hosts::process::{self, Output, Variable};
use proptastic_hosts::{Host, Module, quoted};
use serde_json::{Value, json};
use tastic_output::{glyphs, paint, similar};

use crate::failure::{Code, Failure};
use crate::how_sure::{self, Casing, Unit};
use crate::line::Line;
use crate::names;
use crate::project::{self, Project, Words};
use crate::select::{self, Known, Named};
use crate::summary::{NO_COUNTEREXAMPLE, count, rerun_unsaid, thousands};
use crate::{Answer, Environment, run};

/// How the answer is written: `--format`'s, and whether it's in colour.
#[derive(Debug, Clone, Copy)]
pub struct Said<'a> {
    pub format: &'a str,
    pub color: bool,
}

/// What `explain` was asked, and where.
pub struct Asked<'a> {
    pub line: &'a Line,
    pub words: &'a Words,
    pub project: &'a Project,
    pub environment: &'a Environment,
    pub args: &'a [String],
}

/// Explains what `asked` names: every property, one, or one of its outcomes.
pub fn explain(asked: &Asked<'_>, said: Said<'_>) -> Result<Answer, Failure> {
    let host = run::host(asked.project, asked.environment, false)?;
    let known = run::owned(host.as_ref(), run::known(&host.ran())?);
    let at = asked.line.values("at");
    let named: Vec<&str> = asked.words.property.iter().map(String::as_str).collect();
    let reading = Reading {
        known: &known,
        host: host.as_ref(),
        asked,
    };
    if named.is_empty() && at.is_empty() {
        return Ok(answered(listed(&reading, said)));
    }
    let rooted = match &asked.project.host {
        project::Host::Cargo(workspace) => Some(select::Rooted {
            root: &workspace.root,
            cwd: &asked.environment.cwd,
        }),
        _ => None,
    };
    let chosen = select::chosen_in(&known, &named, &at, asked.args, rooted)?;
    let mut out = String::new();
    for (index, chosen) in chosen.iter().enumerate() {
        let mut found = Found::of(chosen, &reading)?;
        // A property another has taken the place of has an event, from before, so isn't run.
        if found.event.is_none() {
            found.event = ran_once(chosen, asked)?;
            found.ended = ended(chosen);
        }
        if index > 0 && said.format != "jsonl" {
            out.push('\n');
        }
        out.push_str(&match (&asked.words.outcome, said.format) {
            (_, "jsonl") => format!("{}\n", found.json()),
            (Some(outcome), _) => outcome_card(&found, outcome, said, asked.args)?,
            (None, _) => card(&found, said, asked.words),
        });
    }
    Ok(answered(out))
}

fn answered(stdout: String) -> Answer {
    Answer {
        stdout,
        stderr: String::new(),
        exit: 0,
    }
}

/// What `explain` reads a property's files with: the properties known, the host that runs them,
/// and what it was asked.
struct Reading<'a> {
    known: &'a [Known],
    host: &'a dyn Host,
    asked: &'a Asked<'a>,
}

/// What's known of one property: the manifest's record, the name a command gives it, its last
/// event, the property that has taken its place since, its saved counterexample, its proposals and
/// its corpus.
struct Found<'a> {
    module: &'a Module,
    property: &'a Named,
    name: String,
    rust: bool,
    casing: Casing,
    event: Option<Event>,
    /// Its event when it failed with no counterexample, which [`Event`] doesn't have.
    ended: Option<Inconclusive>,
    replaced_by: Option<String>,
    saved: Option<counterexamples::Counterexample>,
    proposals: Vec<Proposal>,
    kept: Kept,
    source: Option<PathBuf>,
    project: &'a Path,
}

/// The corpus kept for a property: its entries, and how many are stale.
#[derive(Default)]
struct Kept {
    entries: usize,
    stale: usize,
}

impl<'a> Found<'a> {
    fn of(known: &'a Known, reading: &Reading<'a>) -> Result<Found<'a>, Failure> {
        let (module, property) = known;
        let project = reading.asked.project;
        let home = reading.host.home(module, property);
        let event = events::read(&module.files, &property.id).map_err(disk)?;
        let ended = ended(known);
        let saved = counterexamples::read(&module.files, &property.id)
            .ok()
            .flatten();
        let proposals = proposals::read(&project.dir)
            .map_err(disk)?
            .into_iter()
            .filter(|proposal| proposal.property == property.id)
            .collect();
        let root = crate::corpus::root_of(&home, reading.asked.environment);
        let source = property
            .at
            .as_ref()
            .and_then(|at| source(&sources_of(project, module), &at.path));
        let last = stamped(event.as_ref(), ended.as_ref());
        let replaced_by = replaced::by(reading.known, known, last, source.as_deref())
            .map(|other| select::name_in(reading.known, other));
        Ok(Found {
            module,
            property,
            name: select::name_in(reading.known, property),
            rust: project.edition() == "rust",
            casing: Casing::of(project.edition()),
            event,
            ended,
            replaced_by,
            saved,
            proposals,
            kept: kept(&root, property),
            source,
            project: &project.dir,
        })
    }

    /// Its last run's event: none when another property has taken its place since, as its event
    /// is from before.
    fn last_run(&self) -> Option<&Event> {
        self.event.as_ref().filter(|_| self.replaced_by.is_none())
    }

    /// Its last run's event when that failed with no counterexample.
    fn inconclusive(&self) -> Option<&Inconclusive> {
        self.ended.as_ref().filter(|_| self.replaced_by.is_none())
    }

    /// The property as one JSON line, for a tool, `proptastic.explain/v1`: who and where it is, its
    /// last run's event as the library wrote it, or what has taken its place since, its
    /// counterexample, its proposals and its corpus.
    fn json(&self) -> Value {
        let event = self
            .replaced_by
            .is_none()
            .then(|| events::file(&self.module.files, &self.property.id))
            .and_then(|file| std::fs::read_to_string(file).ok())
            .and_then(|line| serde_json::from_str::<Value>(&line).ok());
        json!({
            "schema": "proptastic.explain/v1",
            "id": self.property.id,
            "name": select::header(self.property),
            "displayName": self.property.display_name,
            "at": self.property.at,
            "source": self.source.as_ref().map(|file| shown(file, self.project)),
            "task": self.property.task,
            "event": event,
            "replacedBy": self.replaced_by,
            "counterexample": self.saved.as_ref().map(|saved| json!({
                "id": saved.id_or_computed(&self.property.id),
                "file": shown(&saved.file, self.project),
            })),
            "proposals": self.proposals.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(),
            "corpus": { "entries": self.kept.entries, "stale": self.kept.stale },
        })
    }
}

/// The last event of `known` when it failed with no counterexample; none where the file can't be
/// read, which reading its event has said already.
fn ended((module, property): &Known) -> Option<Inconclusive> {
    events::read_inconclusive(&module.files, &property.id)
        .ok()
        .flatten()
}

/// The stamp of a property's last event, whichever kind it is.
fn stamped<'a>(event: Option<&'a Event>, ended: Option<&'a Inconclusive>) -> Option<&'a Stamp> {
    let ended = ended.map(|ended| &ended.stamp);
    ended.or_else(|| event.and_then(Event::stamp))
}

fn disk(error: proptastic_files::Error) -> Failure {
    Code::Disk.with(format!(
        "couldn't read {}: {}",
        error.file.display(),
        error.problem
    ))
}

/// The directory the manifest's `at` paths are from: a Rust workspace's root, as cargo passes
/// paths to rustc; else the module's, under a source root.
pub(crate) fn sources_of(project: &Project, module: &Module) -> PathBuf {
    match &project.host {
        project::Host::Cargo(workspace) => workspace.root.clone(),
        _ => module.dir.clone(),
    }
}

/// The inputs kept for `property` in the corpus `root` its tests read, and how many its domains no
/// longer draw as they were found.
fn kept(root: &Path, property: &Property) -> Kept {
    let dir = corpus::dir(root, &property.key);
    let Ok(read) = corpus::read_kept(&dir) else {
        return Kept::default();
    };
    let fingerprint = corpus::fingerprint(&property.domains);
    Kept {
        entries: read.entries.len(),
        stale: read
            .entries
            .iter()
            .filter(|entry| entry.stale_under(&fingerprint))
            .count(),
    }
}

/// The source file `path`, as the manifest's `at` names it under a source root, in `module`: under
/// `src/<set>/<language>/`, the test sets first; or a Swift file's, its `#fileID`, in the module's
/// directory under a package's `Tests` or `Sources`, else in an Xcode project's folders.
pub fn source(module: &Path, path: &str) -> Option<PathBuf> {
    let direct = module.join(path);
    if direct.is_file() {
        return Some(direct);
    }
    let swift = || {
        path.ends_with(".swift")
            .then(|| proptastic_hosts::xcode::source(module, path))
            .flatten()
    };
    in_source_sets(module, path).or_else(swift)
}

/// The file `path` in one of `module`'s source sets, `src/<set>/<language>/`, the test sets first.
fn in_source_sets(module: &Path, path: &str) -> Option<PathBuf> {
    let mut sets: Vec<PathBuf> = std::fs::read_dir(module.join("src"))
        .ok()?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .collect();
    sets.sort_by_key(|set| (set.ends_with("main"), set.clone()));
    sets.iter()
        .flat_map(|set| ["java", "kotlin", "groovy"].map(|language| set.join(language).join(path)))
        .find(|file| file.is_file())
}

/// There's no last run of `known`: it runs once, alone, as `run --only` would, and its event is
/// read. `None` when it wrote none, as when the build failed before it, or when the host can't
/// run it alone, which is said.
fn ran_once(known: &Known, asked: &Asked<'_>) -> Result<Option<Event>, Failure> {
    use std::io::Write as _;
    let (module, property) = known;
    let host = run::host(asked.project, asked.environment, true)?;
    if !host.alone(property) {
        let _ = writeln!(
            std::io::stderr(),
            "proptastic: there's no last run of {}, and {} can't run it alone: it's named by its \
             .id(…), not by its test's path. A run of every property runs it:\n  proptastic run{}",
            property.id,
            host.name(),
            dir_word(asked.words)
        );
        return Ok(None);
    }
    let invocation = host.only(&[(module, property)], &[], &[]);
    let shown = invocation.shown(&asked.environment.cwd);
    let _ = writeln!(
        std::io::stderr(),
        "proptastic: there's no last run of {}, so it runs once: {shown}",
        names::shown(property)
    );
    let variables = [Variable::Set(
        "PROPTASTIC_COMMANDS".to_string(),
        "proptastic".to_string(),
    )];
    process::run(&invocation, &variables, Output::Kept)
        .map_err(|error| Code::Other.with(format!("couldn't run {shown}: {error}")))?;
    events::read(&module.files, &property.id).map_err(disk)
}

/// Every property the manifests have, a line each: how its last run went, and where it is.
fn listed(reading: &Reading<'_>, said: Said<'_>) -> String {
    let (known, asked) = (reading.known, reading.asked);
    if known.is_empty() {
        return format!(
            "proptastic knows no property here yet: a first run registers them.\n\n {} \
             proptastic run{}\n",
            paint::paint(said.color, paint::BLUE, "Next:"),
            dir_word(asked.words)
        );
    }
    let mut rows = Vec::new();
    let mut lines = String::new();
    let mut first = None;
    for known in known {
        let Ok(found) = Found::of(known, reading) else {
            continue;
        };
        if said.format == "jsonl" {
            lines.push_str(&format!("{}\n", found.json()));
            continue;
        }
        first.get_or_insert_with(|| found.name.clone());
        rows.push((
            verdict(&found, said.color),
            names::with_display(found.name.clone(), found.property),
            summary_of(&found),
        ));
    }
    if said.format == "jsonl" {
        return lines;
    }
    let width = rows
        .iter()
        .map(|(_, name, _)| name.chars().count())
        .max()
        .unwrap_or(0);
    for (glyph, name, summary) in &rows {
        let pad = " ".repeat(width - name.chars().count());
        lines.push_str(&format!(" {glyph} {name}{pad}  {summary}\n"));
    }
    let first = first.unwrap_or_default();
    lines.push_str(&format!(
        "\n {} proptastic explain {}{}\n",
        paint::paint(said.color, paint::BLUE, "Next:"),
        quoted(&first),
        dir_word(asked.words)
    ));
    lines
}

/// The directory as typed, after a command it prints: nothing for `.`.
fn dir_word(words: &Words) -> String {
    if words.dir == "." {
        String::new()
    } else {
        format!(" {}", quoted(&words.dir))
    }
}

/// The glyph for how a property's last run went.
fn verdict(found: &Found<'_>, color: bool) -> String {
    match found.last_run() {
        Some(Event::Passed(_)) => paint::paint(color, paint::GREEN, glyphs::PASS),
        Some(Event::Failed(_)) => paint::paint(color, paint::RED, glyphs::FAIL),
        _ if found.inconclusive().is_some() => paint::paint(color, paint::RED, glyphs::FAIL),
        _ => paint::paint(color, paint::AMBER, glyphs::OPEN),
    }
}

/// A property's last run in a few words, and where its `forAll` is.
fn summary_of(found: &Found<'_>) -> String {
    let mut said = match (found.last_run(), &found.replaced_by) {
        (_, Some(other)) => vec![format!("didn't run: {other} is at its line now")],
        (Some(Event::Passed(passed)), _) => vec![passed_said(passed)],
        (Some(Event::Failed(failed)), _) => vec![failed_said(failed)],
        _ if found.inconclusive().is_some() => vec![NO_COUNTEREXAMPLE.to_string()],
        _ => vec!["no last run".to_string()],
    };
    if let Some(Event::Passed(passed)) = found.last_run()
        && let Some(model) = &passed.model
    {
        said.push(format!("followed {}", model.name));
    }
    if let Some(at) = &found.property.at {
        said.push(format!("{}:{}", at.path, at.line));
    }
    said.join(" · ")
}

fn passed_said(passed: &Passed) -> String {
    let noun = if passed.tries == 1 { "try" } else { "tries" };
    format!("passed {} {noun}", thousands(passed.tries))
}

fn failed_said(failed: &Failed) -> String {
    match (&failed.id, failed.example) {
        (_, Some(example)) => format!("failed on example {example}"),
        (Some(id), None) => format!("failed · counterexample {id}"),
        (None, None) => "failed".to_string(),
    }
}

/// A property's card: the headline, where its `forAll` is, its facts, what to run next, then
/// About.
fn card(found: &Found<'_>, said: Said<'_>, words: &Words) -> String {
    let color = said.color;
    let name = names::shown(found.property);
    let (label, code) = match found.last_run() {
        Some(Event::Passed(_)) => (format!("{} PASSED", glyphs::PASS), paint::GREEN),
        Some(Event::Failed(_)) => (format!("{} FAILED", glyphs::FAIL), paint::RED),
        _ if found.inconclusive().is_some() => (format!("{} FAILED", glyphs::FAIL), paint::RED),
        _ => (format!("{} NOT RUN", glyphs::OPEN), paint::AMBER),
    };
    let mut out = format!(
        "  {}  {}\n",
        paint::paint(color, code, &label),
        paint::paint(color, paint::BOLD, &name)
    );
    out.push_str(&located(found, color));
    out.push('\n');
    out.push_str(&aligned(&facts(found), color));
    out.push('\n');
    out.push_str(&next(found, color, &dir_word(words)));
    out.push_str(&about(found, color));
    out
}

/// Where the `forAll` is: the file and line, and the line itself, in mutastic's gutter.
fn located(found: &Found<'_>, color: bool) -> String {
    let Some(at) = &found.property.at else {
        return format!(
            "    {} where its {} is isn't known: the manifest has no at\n",
            glyphs::CORNER,
            if found.rust { "for_all" } else { "forAll" }
        );
    };
    let Some(file) = &found.source else {
        return format!("    {} {}:{}\n", glyphs::CORNER, at.path, at.line);
    };
    let place = format!("{}:{}", shown(file, found.project), at.line);
    let mut out = format!(
        "    {} {}\n",
        glyphs::CORNER,
        paint::paint(color, paint::CYAN, &place)
    );
    let text = std::fs::read_to_string(file).unwrap_or_default();
    let number = usize::try_from(at.line).unwrap_or(0);
    if let Some(code) = text.lines().nth(number.saturating_sub(1)) {
        let gutter = " ".repeat(number.to_string().len());
        out.push_str(&format!(" {gutter} {}\n", glyphs::GUTTER));
        out.push_str(&format!(" {number} {} {code}\n", glyphs::GUTTER));
        out.push_str(&format!(" {gutter} {}\n", glyphs::GUTTER));
    }
    out
}

/// A fact: its name, and its lines; a line after the first hangs under the first's value, but
/// the long form's lines, which start with spaces, stay as the library wraps them.
type Fact = (&'static str, Vec<String>);

/// The facts of a property's last run.
fn facts(found: &Found<'_>) -> Vec<Fact> {
    let mut facts = match (found.last_run(), &found.replaced_by) {
        (_, Some(other)) => vec![("last run", replaced_said(found, other))],
        _ if let Some(ended) = found.inconclusive() => inconclusive_facts(ended),
        (Some(Event::Passed(passed)), _) => passed_facts(passed, found.casing),
        (Some(Event::Failed(failed)), _) => failed_facts(failed),
        _ => vec![(
            "last run",
            vec!["none: it didn't run, so nothing is known of it".into()],
        )],
    };
    facts.push(("counterexample", vec![saved_said(found)]));
    let corpus = match found.kept {
        Kept { entries: 0, .. } => "no inputs kept".to_string(),
        Kept { entries, stale: 0 } => format!("{} kept", inputs(entries)),
        Kept { entries, stale } => format!(
            "{} kept, {} stale",
            inputs(entries),
            thousands(stale as u64)
        ),
    };
    facts.push(("corpus", vec![corpus]));
    let proposed: Vec<String> = found
        .proposals
        .iter()
        .map(|p| format!("{}: {}", p.id, p.reason))
        .collect();
    facts.push((
        "proposals",
        if proposed.is_empty() {
            vec!["none".into()]
        } else {
            proposed
        },
    ));
    facts
}

/// Why a property another has taken the place of didn't run, and when its event is from.
fn replaced_said(found: &Found<'_>, other: &str) -> Vec<String> {
    let started = stamped(found.event.as_ref(), found.ended.as_ref())
        .map_or("", |stamp| stamp.started.as_str());
    vec![
        format!("none since {other} took its line, and this test is named nowhere in its file"),
        format!("its last event, from {started}, is from before"),
    ]
}

fn inputs(count: usize) -> String {
    let noun = if count == 1 { "input" } else { "inputs" };
    format!("{} {noun}", thousands(count as u64))
}

/// A pass's facts: the run, how sure it is in full, the model and its outcomes, and what
/// `classify` counted. The long form's advice is cased as `casing`.
fn passed_facts(passed: &Passed, casing: Casing) -> Vec<Fact> {
    let mut run = vec![passed_said(passed)];
    if passed.discarded > 0 {
        run.push(format!("{} discarded", thousands(passed.discarded)));
    }
    if passed.corpus > 0 {
        run.push(format!("{} from the corpus", thousands(passed.corpus)));
    }
    run.push(format!("seed {}", passed.seed));
    run.push(format!("{} profile", profile(&passed.profile)));
    run.push(format!("{}ms", thousands(passed.duration_ms)));
    let mut facts = vec![
        ("last run", vec![run.join(" · ")]),
        ("started", vec![passed.stamp.started.clone()]),
    ];
    facts.push(("how sure", how_sure(passed, casing)));
    if let Some(model) = &passed.model {
        let version = model
            .version
            .as_deref()
            .map_or_else(String::new, |v| format!(" {v}"));
        let mut said = format!("{}{version} ({})", model.name, model.kind);
        if !model.proved.is_empty() {
            said.push_str(&format!(" · proved {}", model.proved.join(", ")));
        }
        facts.push(("model", vec![said]));
    }
    if let Some(outcomes) = &passed.outcomes {
        let total: u64 = outcomes.iter().map(|o| o.count).sum();
        let shares: Vec<String> = outcomes.iter().map(|o| outcome_share(o, total)).collect();
        facts.push(("outcomes", vec![shares.join(" · ")]));
    }
    if !passed.statistics.is_empty() {
        let cases: Vec<String> = passed
            .statistics
            .iter()
            .map(|(label, count)| {
                format!(
                    "{label} {} ({})",
                    thousands(*count),
                    share(*count, passed.tries)
                )
            })
            .collect();
        facts.push(("cases", vec![cases.join(" · ")]));
    }
    facts
}

fn profile(profile: &proptastic_files::manifest::Profile) -> String {
    serde_json::to_value(profile)
        .ok()
        .and_then(|value| value.as_str().map(str::to_string))
        .unwrap_or_default()
}

/// The `how sure` fact: the line, then decision 41's long form, from the event's numbers. An event
/// without them drew nothing at random, in every edition.
fn how_sure(passed: &Passed, casing: Casing) -> Vec<String> {
    let Some(sure) = &passed.how_sure else {
        return vec!["nothing was drawn at random, so a pass claims no share of inputs".into()];
    };
    let Some(unit) = Unit::named(&sure.unit) else {
        return vec![format!("{} {} passed", thousands(sure.passed), sure.unit)];
    };
    let mut lines = vec![how_sure::said(sure.passed, unit)];
    lines.extend(how_sure::explained(sure.passed, unit, casing));
    lines
}

/// `breach 36 (36%)`, or why it can't come up.
fn outcome_share(outcome: &Outcome, total: u64) -> String {
    match &outcome.unreachable {
        Some(why) => format!("{} unreachable ({why})", outcome.name),
        None => format!(
            "{} {} ({})",
            outcome.name,
            thousands(outcome.count),
            share(outcome.count, total)
        ),
    }
}

/// `count` of `total` as a percentage, to one place below 10%: `36%`, `0.4%`.
pub(crate) fn share(count: u64, total: u64) -> String {
    if total == 0 {
        return "0%".to_string();
    }
    #[expect(
        clippy::cast_precision_loss,
        reason = "counts of tries are far below 2^52, where a double holds them exactly"
    )]
    let percent = count as f64 * 100.0 / total as f64;
    if percent >= 10.0 || percent == 0.0 {
        format!("{percent:.0}%")
    } else {
        let one = format!("{percent:.1}");
        format!("{}%", one.trim_end_matches('0').trim_end_matches('.'))
    }
}

/// A failure's facts when no input broke the check: how it ended, its whole message, and its rerun
/// line where the message has none.
fn inconclusive_facts(ended: &Inconclusive) -> Vec<Fact> {
    let run = [
        NO_COUNTEREXAMPLE.to_string(),
        format!("after {}", count(ended.tries, "try", "tries")),
        format!("seed {}", ended.seed),
    ];
    // Trimmed, as a line four spaces in is taken for the long form's.
    let said = ended.rendered.lines().map(str::trim);
    let mut facts = vec![
        ("last run", vec![run.join(" · ")]),
        ("started", vec![ended.stamp.started.clone()]),
        (
            "it said",
            said.filter(|line| !line.is_empty())
                .map(str::to_string)
                .collect(),
        ),
    ];
    if let Some(rerun) = rerun_unsaid(ended) {
        facts.push(("rerun", vec![rerun.to_string()]));
    }
    facts
}

/// How a failure was found: after how many tries, or by replaying its saved counterexample, which
/// runs before any try, so its event says 0.
fn found_after(tries: u64) -> String {
    if tries == 0 {
        return "on its saved counterexample".to_string();
    }
    format!("after {}", count(tries, "try", "tries"))
}

/// A failure's facts: how it failed, the counterexample as found and as source, and the check's
/// own message.
fn failed_facts(failed: &Failed) -> Vec<Fact> {
    let mut run = vec![failed_said(failed)];
    if let Some(tries) = failed.tries {
        run.push(found_after(tries));
    }
    if let Some(seed) = &failed.seed {
        run.push(format!("seed {seed}"));
    }
    if failed.flaky {
        run.push("flaky: it passed when run again".to_string());
    }
    let mut facts = vec![
        ("last run", vec![run.join(" · ")]),
        ("started", vec![failed.stamp.started.clone()]),
        (
            "input",
            failed
                .counterexample
                .text
                .lines()
                .map(str::to_string)
                .collect(),
        ),
    ];
    if let Some(pin) = &failed.pin {
        facts.push(("pin it", vec![pin.clone()]));
    }
    if let Some(assertion) = failed.assertion.as_deref().filter(|said| !said.is_empty()) {
        facts.push((
            "check said",
            assertion.lines().map(str::to_string).collect(),
        ));
    }
    if let Some(rerun) = &failed.rerun {
        facts.push(("rerun", vec![rerun.clone()]));
    }
    facts
}

/// The saved counterexample, by its id and file, or none.
fn saved_said(found: &Found<'_>) -> String {
    match &found.saved {
        Some(saved) => format!(
            "{} saved in {}, replayed first next run",
            saved.id_or_computed(&found.property.id),
            shown(&saved.file, found.project)
        ),
        None => "none saved".to_string(),
    }
}

/// The facts, each name right-aligned so the colons line up, a value's later lines hanging under
/// its first; a line of the long form, already indented, as it is.
fn aligned(facts: &[Fact], color: bool) -> String {
    let width = facts.iter().map(|(name, _)| name.len()).max().unwrap_or(0) + 1;
    let mut out = String::new();
    for (name, lines) in facts {
        let label = format!(
            "{}{}",
            " ".repeat(width - name.len() - 1),
            paint::paint(color, paint::DIM, &format!("{name}:"))
        );
        for (index, line) in lines.iter().enumerate() {
            if index == 0 {
                out.push_str(&format!("  {label} {line}\n"));
            } else if line.starts_with("    ") {
                out.push_str(&format!("{}\n", dim_label(line, color)));
            } else {
                out.push_str(&format!("  {} {line}\n", " ".repeat(width)));
            }
        }
    }
    out
}

/// A long-form line with its label dim: a fact's first line is four spaces in, its label up to
/// the first colon; a line after it, six in, has none.
fn dim_label(line: &str, color: bool) -> String {
    let fact = line
        .strip_prefix("    ")
        .filter(|rest| !rest.starts_with(' '));
    match fact.and_then(|rest| rest.split_once(':')) {
        Some((label, rest)) => format!(
            "    {}{rest}",
            paint::paint(color, paint::DIM, &format!("{label}:"))
        ),
        None => line.to_string(),
    }
}

/// What to run next: pin or propose a counterexample; else explain an outcome of the model;
/// else run it again.
fn next(found: &Found<'_>, color: bool, dir: &str) -> String {
    let id = &found.name;
    if let Some(other) = &found.replaced_by {
        return said_next(&format!("proptastic explain {}{dir}", quoted(other)), color);
    }
    let command = match (found.last_run(), &found.saved) {
        (_, Some(saved)) => format!(
            "proptastic example {}{dir} · proptastic example {} --propose --reason=\"<why>\"{dir}",
            saved.id_or_computed(&found.property.id),
            saved.id_or_computed(&found.property.id)
        ),
        (Some(Event::Passed(passed)), None) if passed.outcomes.is_some() => {
            let first = passed
                .outcomes
                .as_ref()
                .and_then(|outcomes| outcomes.first())
                .map_or("<outcome>", |o| o.name.as_str());
            format!("proptastic explain {} {}{dir}", quoted(id), quoted(first))
        }
        _ => format!("proptastic run --only={}{dir}", quoted(id)),
    };
    said_next(&command, color)
}

fn said_next(command: &str, color: bool) -> String {
    format!(
        " {} {}\n\n",
        paint::paint(color, paint::BLUE, "Next:"),
        paint::paint(color, paint::CYAN, command)
    )
}

/// About this property: its id, its domains, where its corpus is kept, and what runs it.
fn about(found: &Found<'_>, color: bool) -> String {
    let name = " About this property ";
    let rule = glyphs::RULE.repeat(64 - name.chars().count());
    let property = found.property;
    let mut facts: Vec<Fact> = vec![
        (
            "id",
            vec![format!("{}, as the manifest names it", property.id)],
        ),
        ("domains", vec![property.domains.clone()]),
        (
            "corpus key",
            vec![format!(
                "{}, the directory its inputs are kept in",
                property.key
            )],
        ),
    ];
    facts.push(("runs under", vec![runs_under(found)]));
    format!(
        "{}\n{}",
        paint::paint(color, paint::BOLD, &format!("{name}{rule}")),
        aligned(&facts, color)
    )
}

/// What runs the property: a Rust test binary, by its binary id, and its package; else the host's
/// task, and its module.
fn runs_under(found: &Found<'_>) -> String {
    let property = found.property;
    if found.rust {
        let binary = property.class.split(' ').next().unwrap_or_default();
        let (package, _) = proptastic_hosts::cargo::target(binary);
        return format!("the test binary {binary}, of package {package}");
    }
    let task = property.task.as_deref().unwrap_or("the host's default");
    format!("{task}, in {}", module_said(found))
}

fn module_said(found: &Found<'_>) -> String {
    if found.module.path == ":" || found.module.path.is_empty() {
        "the build's root".to_string()
    } else {
        format!("module {}", found.module.path)
    }
}

/// One outcome of the model a property followed: where it sits in the model, its share of the
/// last run, and the smallest input that reached it.
fn outcome_card(
    found: &Found<'_>,
    named: &str,
    said: Said<'_>,
    args: &[String],
) -> Result<String, Failure> {
    let color = said.color;
    let property = found.name.clone();
    let Some(Event::Passed(passed)) = found.last_run() else {
        return Err(Code::UnknownOutcome.with(format!(
            "{property}'s last run didn't pass, so it says nothing of its model's outcomes. To \
             see what it knows:\n  proptastic explain {}",
            quoted(&property)
        )));
    };
    let (Some(model), Some(outcomes)) = (&passed.model, &passed.outcomes) else {
        return Err(Code::UnknownOutcome.with(format!(
            "{property} follows no model, so it has no outcomes. To see what it knows:\n  \
             proptastic explain {}",
            quoted(&property)
        )));
    };
    let Some((place, outcome)) = outcomes.iter().enumerate().find(|(_, o)| o.name == named) else {
        return Err(unknown_outcome(&property, named, outcomes, args));
    };
    let facts = outcome_facts(&property, model, outcomes, place);
    let mut out = format!(
        "  {}  {} {}\n",
        paint::paint(color, paint::BOLD, "OUTCOME"),
        paint::paint(color, paint::BOLD, &outcome.name),
        paint::paint(color, paint::DIM, &format!("of {}", model.name))
    );
    out.push_str(&located(found, color));
    out.push('\n');
    out.push_str(&aligned(&facts, color));
    Ok(out)
}

/// An outcome's facts: the property, the model, where the outcome sits among the model's, what it
/// means, its share of the last run and the smallest input that reached it.
fn outcome_facts(
    property: &str,
    model: &proptastic_files::events::Model,
    outcomes: &[Outcome],
    place: usize,
) -> Vec<Fact> {
    let outcome = &outcomes[place];
    let total: u64 = outcomes.iter().map(|o| o.count).sum();
    let names: Vec<&str> = outcomes.iter().map(|o| o.name.as_str()).collect();
    let version = model
        .version
        .as_deref()
        .map_or_else(|| ", no version".to_string(), |v| format!(" {v}"));
    let mut facts: Vec<Fact> = vec![
        ("property", vec![property.to_string()]),
        (
            "model",
            vec![format!("{}{version} ({})", model.name, model.kind)],
        ),
        (
            "place",
            vec![format!(
                "outcome {} of {}: {}",
                place + 1,
                names.len(),
                names.join(", ")
            )],
        ),
        (
            "means",
            vec![
                outcome
                    .about
                    .clone()
                    .unwrap_or_else(|| "the model doesn't say".into()),
            ],
        ),
    ];
    let run = match &outcome.unreachable {
        Some(why) => format!("unreachable, as .unreachable said: {why}"),
        None => format!(
            "{} of {} tries ({})",
            thousands(outcome.count),
            thousands(total),
            share(outcome.count, total)
        ),
    };
    facts.push(("last run", vec![run]));
    let smallest = match (&outcome.smallest, outcome.count) {
        (Some(input), _) => input.clone(),
        (None, 0) => "none: no try reached it".to_string(),
        (None, _) => "not kept: the library that ran it doesn't keep one".to_string(),
    };
    facts.push(("smallest", vec![smallest]));
    facts
}

/// The model has no outcome `named`: the one close name, as typed again; else every outcome.
fn unknown_outcome(property: &str, named: &str, outcomes: &[Outcome], args: &[String]) -> Failure {
    let names: Vec<&str> = outcomes.iter().map(|o| o.name.as_str()).collect();
    let said = format!("{property}'s model has no outcome {named}.");
    match similar::closest(named, names.iter().copied()) {
        Some(close) => {
            let words: Vec<String> = args
                .iter()
                .map(|arg| {
                    if arg == named {
                        quoted(close)
                    } else {
                        quoted(arg)
                    }
                })
                .collect();
            Code::UnknownOutcome.with(format!(
                "{said} There's one called {close}.\n  proptastic {}",
                words.join(" ")
            ))
        }
        None => Code::UnknownOutcome.with(format!(
            "{said} Its outcomes: {}.",
            select::listed(names.iter().copied())
        )),
    }
}

/// `path` as typed from `here`: relative when it's within `here`, else whole.
fn shown(path: &Path, here: &Path) -> String {
    let path = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let here = std::fs::canonicalize(here).unwrap_or_else(|_| here.to_path_buf());
    path.strip_prefix(&here).map_or_else(
        |_| path.display().to_string(),
        |inside| inside.display().to_string(),
    )
}

mod replaced;
#[cfg(test)]
mod tests;
