//! `example`: a counterexample kept as an `.example(…)` in the property's code, only when a person
//! says so (decisions 51, 54 and 55).
//!
//! - Bare, it lists what's waiting: each counterexample saved, and each proposal.
//! - `example ID` pins it: the failure's pin line and `.via("proptastic: ID")`, on a line of its
//!   own in the chain ([`proptastic_pin`]), then the property alone with `--replay`, so a line that
//!   doesn't compile is taken out again (`pin-not-compiling`). It says whether the example still
//!   fails or passes, and deletes the counterexample and any proposal.
//! - `--propose --reason=WHY` records it in `.proptastic/proposals.yaml`, committed, with all it
//!   takes to pin it after a clean, for a person to `--accept`: an agent's way.
//! - `--remove` takes back a proposal, or the line proptastic pinned, if it hasn't changed;
//!   `--prune` drops counterexamples and proposals whose property has gone or whose line changed.
//!
//! With `CI` set, pinning and accepting are refused (`ci-refused`): CI doesn't edit source.
//! Every action prints how to undo it.
//!
//! On a Rust project the chain starts with `for_all(…)`, in the file the manifest names from the
//! workspace's root, and a chain in a macro or outside the test function is refused
//! ([`proptastic_pin::rust`]). The pin goes in as rustfmt would lay it out, breaking a chain
//! rustfmt kept on one line, and `--remove` finds it by its tokens wherever `cargo fmt` moved it
//! (decision 126). cargo compiles the property's own test binary first, `cargo test
//! --no-run`, so a pinned line that doesn't compile is taken out before anything runs.
//!
//! On a Swift package the chain starts with `forAll(…)`, in the file the manifest's `#fileID`
//! names under the module's `Tests` or `Sources`, a chain `swift format` kept on one line broken
//! to take the pin ([`proptastic_pin::swift`]); SwiftPM builds the tests first, `swift build
//! --build-tests`, so a pinned line that doesn't compile is taken out before anything runs.
//!
//! On a C# project the chain starts with `ForAll(…)`, in the file the manifest names from the test
//! project's folder, the pin in C#'s casing, `.Example(…).Via(…)`, a chain kept on one line broken
//! to take it ([`proptastic_pin::csharp`]); `dotnet build` builds the tests first, so a pinned
//! line that doesn't compile is taken out before anything runs. A typed pin, a step builder's
//! calls, brings the `using static` its failure's note names, where neither the file nor the
//! project's global usings have it, and `--remove` takes it out with the file's last pin.
//!
//! In an F# source, a `.fs`, the chain is a pipeline that starts with `forAll`, and the pin is
//! F#'s, `|> example (…) |> via "proptastic: ID"`, after the pipeline's last example, all its
//! lines where steps take several ([`proptastic_pin::fsharp`]).

use std::path::{Path, PathBuf};

use proptastic_files::counterexamples::{self, Counterexample};
use proptastic_files::events::{self, Event, Failed};
use proptastic_files::manifest::At;
use proptastic_files::proposals::{self, Proposal};
use proptastic_files::time::Instant;
use proptastic_hosts::process::{self, Output, Variable};
use proptastic_hosts::{Module, quoted};
use tastic_output::{glyphs, paint};

use crate::failure::{Code, Failure};
use crate::line::Line;
use crate::names;
use crate::project::{Host, Project, Words};
use crate::select::{self, Known};
use crate::{Answer, Environment, explain, run};

/// What `example` was asked, and where.
pub struct Asked<'a> {
    pub line: &'a Line,
    pub words: &'a Words,
    pub project: &'a Project,
    pub environment: &'a Environment,
    /// Whether the answer is in colour.
    pub color: bool,
}

/// Does what `asked` says: lists, pins, proposes, accepts, removes or prunes.
pub fn example(asked: &Asked<'_>) -> Result<Answer, Failure> {
    let host = run::host(asked.project, asked.environment, false)?;
    let known = run::known(&host.ran())?;
    let waiting = Waiting::read(&known, &asked.project.dir)?;
    let Some(id) = asked.words.id.as_deref() else {
        if asked.line.flag("prune") {
            return prune(&known, &waiting, asked);
        }
        return Ok(done(listed(&waiting, asked)));
    };
    let line = asked.line;
    if line.flag("remove") {
        return remove(id, &known, &waiting, asked);
    }
    if line.flag("propose") {
        let reason = line.value("reason").unwrap_or_default();
        return propose(id, reason, &waiting, asked);
    }
    refused_in_ci(id, asked)?;
    let pending = if line.flag("accept") {
        let proposal = waiting
            .proposals
            .iter()
            .find(|p| p.id == id)
            .ok_or_else(|| not_proposed(id, &waiting, asked))?;
        let failed = waiting.saved(id).and_then(|saved| saved.failed.as_ref());
        Pending::proposed(proposal, &known, call(asked.project), failed)?
    } else {
        let saved = waiting
            .saved(id)
            .ok_or_else(|| unknown_id(id, &waiting, asked))?;
        Pending::saved(saved, call(asked.project))?
    };
    pin(&pending, &waiting, asked)
}

fn done(stdout: String) -> Answer {
    Answer {
        stdout,
        stderr: String::new(),
        exit: 0,
    }
}

/// What's waiting for a person: each counterexample saved for a property the manifests have, with
/// its last event, and each proposal.
struct Waiting<'a> {
    saved: Vec<Saved<'a>>,
    /// Counterexample files no property the manifests have is saved under.
    orphans: Vec<PathBuf>,
    proposals: Vec<Proposal>,
}

/// A counterexample saved, its property, and the failure that saved it.
struct Saved<'a> {
    known: &'a Known,
    counterexample: Counterexample,
    id: String,
    failed: Option<Failed>,
}

/// The property in `module` whose counterexample's file is `file`.
fn owner<'a>(known: &'a [Known], module: &Module, file: &Path) -> Option<&'a Known> {
    known.iter().find(|(theirs, property)| {
        theirs == module && counterexamples::file(&module.files, &property.id) == file
    })
}

impl<'a> Waiting<'a> {
    fn read(known: &'a [Known], project: &Path) -> Result<Waiting<'a>, Failure> {
        let mut saved = Vec::new();
        let mut orphans = Vec::new();
        let mut modules: Vec<&Module> = known.iter().map(|(module, _)| module).collect();
        modules.dedup();
        for module in modules {
            let read = counterexamples::read_all(&module.files).map_err(disk)?;
            for counterexample in read.counterexamples {
                match owner(known, module, &counterexample.file) {
                    Some(owner) => saved.push(Saved::of(owner, counterexample)?),
                    None => orphans.push(counterexample.file),
                }
            }
        }
        let proposals = proposals::read(project).map_err(disk)?;
        Ok(Waiting {
            saved,
            orphans,
            proposals,
        })
    }

    fn saved(&self, id: &str) -> Option<&Saved<'a>> {
        self.saved.iter().find(|saved| saved.id == id)
    }

    /// Every id there is, saved or proposed.
    fn ids(&self) -> Vec<&str> {
        let saved = self.saved.iter().map(|saved| saved.id.as_str());
        saved
            .chain(self.proposals.iter().map(|p| p.id.as_str()))
            .collect()
    }
}

impl<'a> Saved<'a> {
    fn of(known: &'a Known, counterexample: Counterexample) -> Result<Saved<'a>, Failure> {
        let (module, property) = known;
        let id = counterexample.id_or_computed(&property.id);
        let failed = match events::read(&module.files, &property.id).map_err(disk)? {
            Some(Event::Failed(failed)) if failed.id.as_deref() == Some(id.as_str()) => {
                Some(*failed)
            }
            _ => None,
        };
        Ok(Saved {
            known,
            counterexample,
            id,
            failed,
        })
    }
}

fn disk(error: proptastic_files::Error) -> Failure {
    Code::Disk.with(format!(
        "couldn't read {}: {}",
        error.file.display(),
        error.problem
    ))
}

/// What's waiting, listed: the counterexamples, then the proposals, then what to run.
fn listed(waiting: &Waiting<'_>, asked: &Asked<'_>) -> String {
    let color = asked.color;
    let dir = dir_word(asked.words);
    if waiting.saved.is_empty() && waiting.proposals.is_empty() {
        return "nothing is waiting: no counterexample is saved, and no example is proposed.\n"
            .to_string();
    }
    let mut out = String::new();
    if !waiting.saved.is_empty() {
        out.push_str(&heading(" Counterexamples ", color));
        for saved in &waiting.saved {
            let (input, pin) = saved.failed.as_ref().map_or(("", ""), |failed| {
                (
                    failed.counterexample.text.as_str(),
                    failed.pin.as_deref().unwrap_or(""),
                )
            });
            out.push_str(&format!(
                "  {}  {}  {}\n",
                paint::paint(color, paint::CYAN, &saved.id),
                paint::paint(color, paint::BOLD, &names::shown(&saved.known.1)),
                one_line(input)
            ));
            if !pin.is_empty() {
                out.push_str(&format!("             pin it: {pin}\n"));
            }
        }
        out.push('\n');
    }
    if !waiting.proposals.is_empty() {
        out.push_str(&heading(" Proposed ", color));
        for proposal in &waiting.proposals {
            out.push_str(&format!(
                "  {}  {}  {}\n             reason: {}\n",
                paint::paint(color, paint::CYAN, &proposal.id),
                paint::paint(color, paint::BOLD, &header_of(&proposal.property)),
                one_line(&proposal.counterexample),
                proposal.reason
            ));
        }
        out.push('\n');
    }
    let next = match (waiting.saved.first(), waiting.proposals.first()) {
        (_, Some(proposal)) => format!("proptastic example {} --accept{dir}", proposal.id),
        (Some(saved), None) => format!(
            "proptastic example {}{dir} · or propose: proptastic example {} --propose \
             --reason=\"<why>\"{dir}",
            saved.id, saved.id
        ),
        (None, None) => String::new(),
    };
    out.push_str(&format!(
        " {} {next}\n",
        paint::paint(color, paint::BLUE, "Next:")
    ));
    out
}

fn heading(name: &str, color: bool) -> String {
    let rule = glyphs::RULE.repeat(72 - name.chars().count());
    format!(
        "{}\n\n",
        paint::paint(color, paint::BOLD, &format!("{name}{rule}"))
    )
}

/// A counterexample's text on one line: a stateful test's steps joined by ` · `.
fn one_line(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

/// The name a failure's header gives the property whose exact id is `id`:
/// `com.example.SortTest#sortKeepsSize()` is `SortTest#sortKeepsSize`, and a Rust property's,
/// `bank account::tests::sort_keeps_size`, is `tests::sort_keeps_size`.
fn header_of(id: &str) -> String {
    if let Some((_, path)) = id.split_once(' ').filter(|_| !id.contains('#')) {
        let mut parts = path.rsplit("::");
        let function = parts.next().unwrap_or(path);
        return match parts.next() {
            Some(module) => format!("{module}::{function}"),
            None => function.to_string(),
        };
    }
    let (class, method) = id.split_once('#').unwrap_or((id, ""));
    let class = class.rsplit(['.', '$']).next().unwrap_or(class);
    let method = method.split('(').next().unwrap_or(method);
    format!("{class}#{method}")
}

/// The directory as typed, after a command it prints: nothing for `.`.
fn dir_word(words: &Words) -> String {
    if words.dir == "." {
        String::new()
    } else {
        format!(" {}", quoted(&words.dir))
    }
}

/// What a pin needs: the property, where its `forAll` or `for_all` is, the code on that line when
/// it was found, the pin line and the counterexample, and where it came from.
struct Pending<'a> {
    id: String,
    known: &'a Known,
    at: At,
    /// The line at `at` as it was saved, for a proposal; `None` for a counterexample pinned now.
    code: Option<String>,
    pin: String,
    counterexample: String,
    /// The type whose `using static` a C# typed pin needs, as its failure's note names it.
    using: Option<String>,
}

impl<'a> Pending<'a> {
    fn saved(saved: &Saved<'a>, call: &str) -> Result<Pending<'a>, Failure> {
        let property = &saved.known.1;
        let failed = saved.failed.as_ref();
        let Some(pin) = failed.and_then(|failed| failed.pin.clone()) else {
            return Err(no_pin_line(&saved.id, property.id.as_str()));
        };
        let Some(at) = property.at.clone() else {
            return Err(where_unknown(&saved.id, &pin, call));
        };
        Ok(Pending {
            id: saved.id.clone(),
            known: saved.known,
            at,
            code: None,
            pin,
            counterexample: failed
                .map(|f| f.counterexample.text.clone())
                .unwrap_or_default(),
            using: failed.and_then(|f| proptastic_pin::csharp::using_of(&f.rendered)),
        })
    }

    /// `proposal`, to accept; `failed`, its counterexample's last failure where it's still saved,
    /// says the `using static` a C# typed pin needs, which a proposal doesn't keep.
    fn proposed(
        proposal: &Proposal,
        known: &'a [Known],
        call: &str,
        failed: Option<&Failed>,
    ) -> Result<Pending<'a>, Failure> {
        let Some(owner) = known.iter().find(|(_, p)| p.id == proposal.property) else {
            return Err(Code::PinRefused.with(format!(
                "{} was proposed for {}, which the manifests no longer have: it's gone or \
                 renamed, so proptastic changed nothing. Paste this line into its chain \
                 yourself, then take the proposal back:\n  {}\n  proptastic example {} --remove",
                proposal.id,
                proposal.property,
                proptastic_pin::pinned(&proposal.pin, &proposal.id),
                proposal.id
            )));
        };
        let Some(at) = proposal.at.clone() else {
            return Err(where_unknown(&proposal.id, &proposal.pin, call));
        };
        Ok(Pending {
            id: proposal.id.clone(),
            known: owner,
            at,
            code: Some(proposal.code.clone()),
            pin: proposal.pin.clone(),
            counterexample: proposal.counterexample.clone(),
            using: failed.and_then(|f| proptastic_pin::csharp::using_of(&f.rendered)),
        })
    }

    /// The line to paste, with the `using static` a C# typed pin needs as its note.
    fn line_to_paste(&self) -> String {
        pasted(&self.pin, &self.id, self.using.as_deref())
    }
}

/// The line to paste for `pin`, pinning `id`, with `using static <owner>;` as its note where a C#
/// typed pin needs one.
fn pasted(pin: &str, id: &str, owner: Option<&str>) -> String {
    let line = proptastic_pin::pinned(pin, id);
    match owner {
        Some(owner) => format!("{line}  // using static {owner};"),
        None => line,
    }
}

/// With `CI` set, pinning and accepting are refused: CI doesn't edit source.
fn refused_in_ci(id: &str, asked: &Asked<'_>) -> Result<(), Failure> {
    if asked.environment.get("CI").is_none() {
        return Ok(());
    }
    let dir = dir_word(asked.words);
    Err(Code::CiRefused.with(format!(
        "CI is set, and CI doesn't edit source, so {id} wasn't pinned: pin it on your machine. \
         To propose it for a person to accept instead:\n  proptastic example {id} --propose \
         --reason=\"<why>\"{dir}"
    )))
}

/// Pins `pending` in its source, checks it with `--replay`, and clears what's waiting for it.
fn pin(pending: &Pending<'_>, waiting: &Waiting<'_>, asked: &Asked<'_>) -> Result<Answer, Failure> {
    let (module, property) = pending.known;
    let Some(file) = source(asked.project, module, &pending.at.path) else {
        return Err(refused(
            pending,
            &format!("{} isn't there now", pending.at.path),
        ));
    };
    let shown = shown(&file, &asked.environment.cwd);
    let before = std::fs::read_to_string(&file)
        .map_err(|error| Code::Disk.with(format!("couldn't read {shown}: {error}")))?;
    let line = line_now(asked.project, &before, &pending.at, pending.code.as_deref());
    let now = line_of(&before, line);
    if let Some(code) = &pending.code
        && now != Some(code.trim())
    {
        return Err(refused(
            pending,
            &format!(
                "line {line} of {shown} isn't what was proposed now, {}",
                quoted_code(code)
            ),
        ));
    }
    let pinned = inserted(asked.project, pending, &before, line).map_err(|why| {
        let said = why.said(call_in(asked.project, &pending.at.path));
        refused(pending, &format!("in {shown}:{line}, {said}"))
    })?;
    write(&file, &pinned.text, &shown)?;
    let checked = checked(pending.known, asked)?;
    let Some(verdict) = checked.verdict else {
        write(&file, &before, &shown)?;
        return Err(not_compiling(pending, &shown, &checked));
    };
    cleared(pending, waiting, &asked.project.dir)?;
    let place = format!("{shown}:{}", pinned.line);
    let dir = dir_word(asked.words);
    let using = pinned.using.as_ref().map_or_else(String::new, |found| {
        format!(
            "with the using it needs, {shown}:{}:\n  {}\n",
            found.line,
            found.text.trim()
        )
    });
    Ok(done(format!(
        "pinned {} in {}, {}:\n  {}\n{using}{verdict}\n\nTo take it out again:\n  proptastic \
         example {} --remove{dir}\n",
        paint::paint(asked.color, paint::CYAN, &pending.id),
        paint::paint(asked.color, paint::CYAN, &place),
        names::shown(property),
        indented(&pinned.inserted),
        pending.id
    )))
}

/// The line of `text` that `at`'s chain starts on now: `at`'s own, unless pins put in above it
/// since moved it down, as the manifest has each line as its property's last run found it. The
/// line is known by `code`, what was on it when it was proposed, else by the call a chain starts
/// with, or F#'s `forAll`.
fn line_now(project: &Project, text: &str, at: &At, code: Option<&str>) -> usize {
    let line = usize::try_from(at.line).unwrap_or(0);
    let call = format!("{}(", call(project));
    proptastic_pin::now_at(text, line, |now| match code {
        Some(code) => now.trim() == code.trim(),
        None => now.contains(&call) || proptastic_pin::fsharp::starts(now),
    })
}

/// Whether the source `path` names is F#'s, a `.fs`, whose pipelines `proptastic_pin::fsharp`
/// pins.
fn is_fsharp(path: impl AsRef<Path>) -> bool {
    path.as_ref()
        .extension()
        .is_some_and(|ending| ending == "fs")
}

/// The call a chain starts with in the source `path` of `project`: [`call`]'s, but `forAll` in an
/// F# source of a .NET project.
fn call_in(project: &Project, path: &str) -> &'static str {
    match project.host {
        Host::Dotnet if is_fsharp(path) => proptastic_pin::fsharp::CALL,
        _ => call(project),
    }
}

/// The code on line `line` of `text`, from 1.
fn line_of(text: &str, line: usize) -> Option<&str> {
    text.lines().nth(line.checked_sub(1)?).map(str::trim)
}

/// `code`'s lines, as the source has them, moved to start two spaces in, after the first: a pin
/// on one line or several.
fn indented(code: &str) -> String {
    let lines: Vec<&str> = code.lines().collect();
    let indent = lines
        .iter()
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.len() - line.trim_start().len())
        .min()
        .unwrap_or(0);
    let moved: Vec<String> = lines
        .iter()
        .map(|line| match line.get(indent..).unwrap_or("") {
            "" => String::new(),
            line => format!("  {line}"),
        })
        .collect();
    moved.join("\n").trim_start().to_string()
}

/// `before`, the source, with `pending`'s line inserted in the chain on its line `line`: a Rust
/// chain the property's own test function builds.
fn inserted(
    project: &Project,
    pending: &Pending<'_>,
    before: &str,
    line: usize,
) -> Result<proptastic_pin::Pinned, proptastic_pin::Refused> {
    match project.host {
        Host::Cargo(_) => {
            let function = &pending.known.1.method;
            proptastic_pin::rust::insert(before, line, &pending.pin, &pending.id, function)
        }
        Host::Gradle | Host::Maven => {
            proptastic_pin::insert(before, line, &pending.pin, &pending.id)
        }
        Host::SwiftPM | Host::Xcode => {
            proptastic_pin::swift::insert(before, line, &pending.pin, &pending.id)
        }
        Host::Dotnet if is_fsharp(&pending.at.path) => {
            proptastic_pin::fsharp::insert(before, line, &pending.pin, &pending.id)
        }
        Host::Dotnet => {
            let module = &pending.known.0;
            let using = pending
                .using
                .as_deref()
                .filter(|owner| !global_using(&module.dir, &project.dir, owner));
            proptastic_pin::csharp::insert(before, line, &pending.pin, &pending.id, using)
        }
    }
}

/// Whether the C# test project in `dir`, in the project `root`, has `using static <owner>;` for
/// every file: a `global using` in one of its files, or a `<Using Include="…" Static="true" />` in
/// its `.csproj` or a `Directory.Build.props` from its folder up to the root.
fn global_using(dir: &Path, root: &Path, owner: &str) -> bool {
    let global = |text: &str| {
        text.lines().any(|line| {
            line.trim_start().starts_with("global ")
                && proptastic_pin::csharp::has_using(line, owner)
        })
    };
    let item = format!("Include=\"{owner}\"");
    let static_item = |text: &str| {
        text.lines()
            .any(|line| line.contains(&item) && line.contains("Static=\"true\""))
    };
    let read = |file: &Path| std::fs::read_to_string(file).unwrap_or_default();
    let props = dir
        .ancestors()
        .take_while(|folder| folder.starts_with(root))
        .map(|folder| folder.join("Directory.Build.props"));
    let projects = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ending| ending == "csproj"));
    props.chain(projects).any(|file| static_item(&read(&file)))
        || csharp_files(dir).iter().any(|file| global(&read(file)))
}

/// The C# files in `dir` and below it, but in `bin`, `obj` and hidden folders.
fn csharp_files(dir: &Path) -> Vec<PathBuf> {
    let entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .collect();
    let searched = |path: &&PathBuf| {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        !(name.starts_with('.') || name == "bin" || name == "obj")
    };
    let below = entries
        .iter()
        .filter(|path| path.is_dir())
        .filter(searched)
        .flat_map(|folder| csharp_files(folder));
    let here = entries
        .iter()
        .filter(|path| path.is_file() && path.extension().is_some_and(|ending| ending == "cs"));
    here.cloned().chain(below).collect()
}

/// The call a chain starts with in `project`'s edition: `for_all` in Rust, `forAll` in Java and
/// Swift.
fn call(project: &Project) -> &'static str {
    match project.host {
        Host::Cargo(_) => proptastic_pin::rust::CALL,
        Host::Gradle | Host::Maven => proptastic_pin::JAVA,
        Host::SwiftPM | Host::Xcode => proptastic_pin::swift::CALL,
        Host::Dotnet => proptastic_pin::csharp::CALL,
    }
}

/// The source file `path` names, of a property in `module`: a Rust property's from its
/// workspace's root, where the library writes it from; a Java property's in its module.
fn source(project: &Project, module: &Module, path: &str) -> Option<PathBuf> {
    explain::source(&explain::sources_of(project, module), path)
}

fn quoted_code(code: &str) -> String {
    format!("which was `{}`", code.trim())
}

/// A pin refused: the chain isn't one proptastic edits, or its code changed. It prints the line
/// to paste.
fn refused(pending: &Pending<'_>, why: &str) -> Failure {
    Code::PinRefused.with(format!(
        "{} wasn't pinned, as {why}: proptastic changed nothing. Paste this line into the chain \
         of {} yourself:\n  {}",
        pending.id,
        names::shown(&pending.known.1),
        pending.line_to_paste()
    ))
}

fn no_pin_line(id: &str, property: &str) -> Failure {
    Code::PinRefused.with(format!(
        "{id} has no pin line to insert: the failure of {} that saved it printed none, as its \
         input has no source form, or its event is from another run. Run it again to see its \
         failure:\n  proptastic run --only={}",
        header_of(property),
        quoted(property)
    ))
}

fn where_unknown(id: &str, pin: &str, call: &str) -> Failure {
    Code::PinRefused.with(format!(
        "{id} wasn't pinned, as the manifest doesn't say where its {call} is: proptastic changed \
         nothing. Paste this line into its chain yourself:\n  {}",
        proptastic_pin::pinned(pin, id)
    ))
}

fn write(file: &Path, text: &str, shown: &str) -> Result<(), Failure> {
    std::fs::write(file, text)
        .map_err(|error| Code::Disk.with(format!("couldn't write {shown}: {error}")))
}

/// What running the property alone with `--replay` said: how the example did, `None` when it
/// wrote no event, as when the line didn't compile; and the build's last lines.
struct Checked {
    verdict: Option<String>,
    ran: String,
    tail: Vec<String>,
}

/// Runs `known` alone, replaying its examples only, and reads how the example did; on a host that
/// compiles the tests apart, compiles them first.
fn checked(known: &Known, asked: &Asked<'_>) -> Result<Checked, Failure> {
    let (module, property) = known;
    let host = run::host(asked.project, asked.environment, true)?;
    if let Some(failed) = uncompiled(host.as_ref(), known, asked)? {
        return Ok(failed);
    }
    let invocation = host.only(&[(module, property)], &[], &[]);
    let ran = invocation.shown(&asked.environment.cwd);
    let start = Instant::from_system(std::time::SystemTime::now())
        .ok_or_else(|| Code::Other.with("this computer's clock is before 1970."))?;
    let set = |name: &str, value: &str| Variable::Set(name.to_string(), value.to_string());
    let variables = [
        set("PROPTASTIC_COMMANDS", "proptastic"),
        set("PROPTASTIC_TRIES", "0"),
    ];
    let output = process::run(&invocation, &variables, Output::Kept)
        .map_err(|error| Code::Other.with(format!("couldn't run {ran}: {error}")))?;
    let event = events::read(&module.files, &property.id)
        .map_err(disk)?
        .filter(|event| event.started_since(start));
    let ended = run::ended_since(module, &property.id, start);
    let verdict = match event {
        _ if let Some(ended) = &ended => Some(format!(
            "and {ran} passes on it, but the property {}: {}",
            crate::summary::NO_COUNTEREXAMPLE,
            ended.rendered.lines().next().unwrap_or_default()
        )),
        Some(Event::Passed(_)) => Some(format!(
            "and {ran} passes with it: the fix is in, and it stays checked first every run."
        )),
        Some(Event::Failed(_)) => Some(format!(
            "and {ran} still fails on it, as saved: fix the code, and it's checked first every \
             run until then."
        )),
        _ if output.passed() => Some(format!(
            "and {ran} passed, though it wrote no event for the property: check it ran."
        )),
        _ => None,
    };
    Ok(Checked {
        verdict,
        ran,
        tail: output.tail,
    })
}

/// Where `host` compiles a property's tests apart, `known`'s compiled: how it failed, when it
/// did, with no verdict; `None` when it compiled, or the run compiles it.
fn uncompiled(
    host: &dyn proptastic_hosts::Host,
    known: &Known,
    asked: &Asked<'_>,
) -> Result<Option<Checked>, Failure> {
    let (module, property) = known;
    let Some(compiling) = host.compile(&[(module, property)]) else {
        return Ok(None);
    };
    let ran = compiling.shown(&asked.environment.cwd);
    // Its last lines are quoted in proptastic's error, so they come without colour.
    let plain = [Variable::Set(
        "CARGO_TERM_COLOR".to_string(),
        "never".to_string(),
    )];
    let output = process::run(&compiling, &plain, Output::Kept)
        .map_err(|error| Code::Other.with(format!("couldn't run {ran}: {error}")))?;
    Ok((!output.passed()).then_some(Checked {
        verdict: None,
        ran,
        tail: output.tail,
    }))
}

fn not_compiling(pending: &Pending<'_>, shown: &str, checked: &Checked) -> Failure {
    let tail = build_said(&checked.tail);
    Code::PinNotCompiling.with(format!(
        "the line pinning {} in {shown} didn't compile, or the build failed before the property \
         ran, so it was taken out again.{tail}To see why, pin it yourself and run:\n  {}\n  {}",
        pending.id,
        pending.line_to_paste(),
        checked.ran
    ))
}

/// What a build that failed said, as a refusal quotes it after a sentence: the compiler's errors
/// where its last lines, `tail`, hold some, else those lines; nothing where there are none.
fn build_said(tail: &[String]) -> String {
    let errors = build_errors(tail);
    let (said, lines) = if errors.is_empty() {
        ("Its last lines", tail.to_vec())
    } else {
        ("Its errors", errors)
    };
    if lines.is_empty() {
        return String::new();
    }
    let lines: Vec<String> = lines
        .iter()
        .filter(|line| !line.trim().is_empty())
        .map(|line| format!("  {line}"))
        .collect();
    format!(" {said}:\n{}\n", lines.join("\n"))
}

/// The compiler's errors among a build's last lines, each once, in order: what says why a pin
/// didn't compile, where a build's warnings would bury it.
fn build_errors(tail: &[String]) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    tail.iter()
        .filter(|line| proptastic_hosts::process::is_error(line))
        .map(|line| line.trim().to_string())
        .filter(|line| seen.insert(line.clone()))
        .collect()
}

/// Once pinned, the counterexample and any proposal for it are done with.
fn cleared(pending: &Pending<'_>, waiting: &Waiting<'_>, project: &Path) -> Result<(), Failure> {
    if let Some(saved) = waiting.saved(&pending.id) {
        std::fs::remove_file(&saved.counterexample.file).ok();
    }
    let kept: Vec<Proposal> = waiting
        .proposals
        .iter()
        .filter(|p| p.id != pending.id)
        .cloned()
        .collect();
    if kept.len() != waiting.proposals.len() {
        save_proposals(project, &kept)?;
    }
    Ok(())
}

fn save_proposals(project: &Path, kept: &[Proposal]) -> Result<(), Failure> {
    let file = project.join(proposals::FILE);
    let written = match proposals::write(kept) {
        Some(text) => file
            .parent()
            .map_or(Ok(()), crate::folder::create_dir_all)
            .and_then(|()| std::fs::write(&file, text)),
        None => std::fs::remove_file(&file).or_else(|error| match error.kind() {
            std::io::ErrorKind::NotFound => Ok(()),
            _ => Err(error),
        }),
    };
    written.map_err(|error| Code::Disk.with(format!("couldn't write {}: {error}", proposals::FILE)))
}

/// Records `id` in the proposals, for a person to accept, with all it takes to pin it after a
/// clean.
fn propose(
    id: &str,
    reason: &str,
    waiting: &Waiting<'_>,
    asked: &Asked<'_>,
) -> Result<Answer, Failure> {
    let saved = waiting
        .saved(id)
        .ok_or_else(|| unknown_id(id, waiting, asked))?;
    let pending = Pending::saved(saved, call(asked.project))?;
    let (module, property) = saved.known;
    let text = source(asked.project, module, &pending.at.path)
        .and_then(|file| std::fs::read_to_string(file).ok())
        .unwrap_or_default();
    let line = line_now(asked.project, &text, &pending.at, None);
    let at = At {
        line: u32::try_from(line).unwrap_or(pending.at.line),
        ..pending.at.clone()
    };
    let failed = saved.failed.as_ref();
    let searched = failed.is_some_and(|f| f.rendered.contains("of a search"));
    let proposal = Proposal {
        id: id.to_string(),
        property: property.id.clone(),
        at: Some(at),
        code: line_of(&text, line).unwrap_or_default().to_string(),
        pin: pending.pin.clone(),
        counterexample: pending.counterexample.clone(),
        found: if searched { "fuzz" } else { "run" }.to_string(),
        when: failed.map(|f| f.stamp.started.clone()).unwrap_or_default(),
        seed: failed
            .and_then(|f| f.seed.clone())
            .unwrap_or_else(|| saved.counterexample.seed_text()),
        reason: reason.to_string(),
    };
    let mut kept: Vec<Proposal> = waiting
        .proposals
        .iter()
        .filter(|p| p.id != id)
        .cloned()
        .collect();
    kept.push(proposal);
    save_proposals(&asked.project.dir, &kept)?;
    let dir = dir_word(asked.words);
    Ok(done(format!(
        "proposed {id} for {}, in {}:\n  {}\nfor a person to accept, once the pull request is \
         reviewed:\n  proptastic example {id} --accept{dir}\nTo take it back:\n  proptastic \
         example {id} --remove{dir}\n",
        names::shown(property),
        proposals::FILE,
        pending.line_to_paste()
    )))
}

/// Takes back the proposal `id`, or the line proptastic pinned for it, if it hasn't changed.
fn remove(
    id: &str,
    known: &[Known],
    waiting: &Waiting<'_>,
    asked: &Asked<'_>,
) -> Result<Answer, Failure> {
    if waiting.proposals.iter().any(|p| p.id == id) {
        let kept: Vec<Proposal> = waiting
            .proposals
            .iter()
            .filter(|p| p.id != id)
            .cloned()
            .collect();
        save_proposals(&asked.project.dir, &kept)?;
        return Ok(done(format!(
            "took back the proposal {id}, from {}. To propose it again, while its counterexample \
             is saved:\n  proptastic example {id} --propose --reason=\"<why>\"{}\n",
            proposals::FILE,
            dir_word(asked.words)
        )));
    }
    let mut changed = None;
    for file in sources(asked.project, known) {
        let Ok(text) = std::fs::read_to_string(&file) else {
            continue;
        };
        let shown = shown(&file, &asked.environment.cwd);
        match removed(asked.project, &file, &text, id) {
            Some((rest, found)) => {
                write(&file, &rest, &shown)?;
                let usings = taken_usings(&text, &rest);
                return Ok(done(format!(
                    "took out the line pinning {id}, {shown}:{}:\n  {}\n{usings}To put it back, \
                     paste it into the chain again.\n",
                    found.line,
                    indented(&found.text)
                )));
            }
            None if proptastic_pin::mentions(&text, id) => changed = Some(shown),
            None => {}
        }
    }
    Err(match changed {
        Some(shown) => Code::NotThere.with(format!(
            "the line pinning {id} in {shown} has changed since proptastic pinned it, so it \
             wasn't taken out: take it out yourself, the line with .via(\"proptastic: {id}\")."
        )),
        None => Code::NotThere.with(format!(
            "there's no proposal {id}, and no line pinning it in the properties' sources. To see \
             what's waiting:\n  proptastic example{}",
            dir_word(asked.words)
        )),
    })
}

/// The usings proptastic added with C# pins that went from `before` to `after`, as a line each
/// under what `--remove` says it took out; nothing where none went.
fn taken_usings(before: &str, after: &str) -> String {
    let left = proptastic_pin::csharp::marked_usings(after).len();
    let taken = proptastic_pin::csharp::marked_usings(before);
    if left == taken.len() {
        return String::new();
    }
    let lines: Vec<String> = taken
        .iter()
        .map(|found| format!("  {}", found.text.trim()))
        .collect();
    format!(
        "and the using it added, with the file's last pin:\n{}\n",
        lines.join("\n")
    )
}

/// `text` without the pin proptastic inserted for `id`, and the pin: in Rust wherever `cargo fmt`
/// moved it, by its tokens; in Java the line as inserted; in F#, the source `file` a `.fs`, its
/// lines as inserted.
fn removed(
    project: &Project,
    file: &Path,
    text: &str,
    id: &str,
) -> Option<(String, proptastic_pin::Found)> {
    match project.host {
        Host::Dotnet if is_fsharp(file) => proptastic_pin::fsharp::remove(text, id),
        Host::Cargo(_) => proptastic_pin::rust::remove(text, id),
        Host::Gradle | Host::Maven | Host::SwiftPM | Host::Xcode => {
            proptastic_pin::remove(text, id)
        }
        Host::Dotnet => proptastic_pin::csharp::remove(text, id),
    }
}

/// Each source file a property the manifests have is in, once.
fn sources(project: &Project, known: &[Known]) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = known
        .iter()
        .filter_map(|(module, property)| source(project, module, &property.at.as_ref()?.path))
        .collect();
    files.sort();
    files.dedup();
    files
}

/// Drops the counterexamples whose property has gone, and the proposals whose property has gone
/// or whose line changed.
fn prune(known: &[Known], waiting: &Waiting<'_>, asked: &Asked<'_>) -> Result<Answer, Failure> {
    for orphan in &waiting.orphans {
        std::fs::remove_file(orphan).ok();
    }
    let holds = |proposal: &Proposal| {
        let Some((module, _)) = known.iter().find(|(_, p)| p.id == proposal.property) else {
            return false;
        };
        let Some(at) = &proposal.at else {
            return true;
        };
        source(asked.project, module, &at.path)
            .and_then(|file| std::fs::read_to_string(file).ok())
            .is_some_and(|text| {
                let line = line_now(asked.project, &text, at, Some(&proposal.code));
                line_of(&text, line) == Some(proposal.code.trim())
            })
    };
    let (kept, dropped): (Vec<Proposal>, Vec<Proposal>) =
        waiting.proposals.iter().cloned().partition(holds);
    if !dropped.is_empty() {
        save_proposals(&asked.project.dir, &kept)?;
    }
    let ids: Vec<&str> = dropped.iter().map(|p| p.id.as_str()).collect();
    let mut said = format!(
        "pruned {} whose property has gone",
        counted(waiting.orphans.len(), "counterexample", "counterexamples")
    );
    said.push_str(&format!(
        ", and {} whose property has gone or whose line changed",
        counted(dropped.len(), "proposal", "proposals")
    ));
    if !ids.is_empty() {
        said.push_str(&format!(": {}", select::listed(ids.into_iter())));
    }
    Ok(done(format!(
        "{said}. A prune has no undo: a run saves a counterexample again when its property \
         fails.\n"
    )))
}

fn counted(count: usize, one: &str, many: &str) -> String {
    let noun = if count == 1 { one } else { many };
    format!("{} {noun}", crate::summary::thousands(count as u64))
}

/// `id` names no counterexample saved: the ids there are.
fn unknown_id(id: &str, waiting: &Waiting<'_>, asked: &Asked<'_>) -> Failure {
    let ids = waiting.ids();
    let known = if ids.is_empty() {
        "No counterexample is saved now: a run saves one when a property fails.".to_string()
    } else {
        format!("The ids waiting: {}.", select::listed(ids.into_iter()))
    };
    Code::UnknownId.with(format!(
        "no counterexample saved has the id {id}. {known} To see what's waiting:\n  proptastic \
         example{}",
        dir_word(asked.words)
    ))
}

/// `--accept` names an id that isn't proposed.
fn not_proposed(id: &str, waiting: &Waiting<'_>, asked: &Asked<'_>) -> Failure {
    let dir = dir_word(asked.words);
    match waiting.saved(id) {
        Some(_) => Code::NotProposed.with(format!(
            "{id} isn't proposed: it's a counterexample saved, which a person pins as it is. To \
             pin it:\n  proptastic example {id}{dir}"
        )),
        None => Code::NotProposed.with(format!(
            "{id} isn't proposed, so there's nothing to accept. To see what's waiting:\n  \
             proptastic example{dir}"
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

#[cfg(test)]
mod tests;
