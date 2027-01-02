//! `corpus`: the inputs kept, `.proptastic/corpus/` (decision 58). It says `inputs kept`, never
//! coverage: a count of inputs is no measure of what they reach.
//!
//! - Bare, each property's entries, how many are stale, and the orphans, directories no property
//!   in the manifests uses, each with its likely cause, never dropped unsaid.
//! - `--merge=DIR` copies another corpus's entries in, such as CI's: an entry is named by its
//!   choices' hash, so one input found on two machines is one file.
//! - `--prune` drops the orphans; re-keys the stale entries that still decode, by running their
//!   properties with `PROPTASTIC_CORPUS_REKEY=true`, and drops the rest; keeps a minimal cover from
//!   mutastic's record of which entry caught which mutant (`PROPTASTIC_CORPUS_MATRIX`), or says it
//!   needs one; and holds each property to 16 entries, the cover's first, then the smallest.
//!
//! It ends with `the corpus is a cache; a fuzz run rebuilds it`.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use proptastic_files::corpus::{self, Entry, Kept};
use proptastic_hosts::Host;
use proptastic_hosts::process::{self, Output, Variable};
use tastic_output::{glyphs, paint};

use crate::failure::{Code, Failure};
use crate::line::Line;
use crate::names;
use crate::project::{Project, Words};
use crate::select::{self, Known};
use crate::summary::thousands;
use crate::{Answer, Environment, run};

use cover::Cover;

/// The most entries a property keeps after a prune: a backstop above the cover, which needed at
/// most 3 a property on the corpus lifecycle's measured runs.
pub const CAP: usize = 16;

/// What every answer ends with.
pub const CACHE: &str = "the corpus is a cache; a fuzz run rebuilds it";

/// What `corpus` was asked, and where.
pub struct Asked<'a> {
    pub line: &'a Line,
    pub words: &'a Words,
    pub project: &'a Project,
    pub environment: &'a Environment,
    pub args: &'a [String],
    /// Whether the answer is in colour.
    pub color: bool,
}

/// Shows, merges or prunes the corpus.
pub fn corpus(asked: &Asked<'_>) -> Result<Answer, Failure> {
    if asked.environment.get("PROPTASTIC_CORPUS") == Some("off") {
        return Ok(done(format!(
            "the corpus is off here: PROPTASTIC_CORPUS is off, so no inputs are kept.\n\n{CACHE}\n"
        )));
    }
    let host = run::host(asked.project, asked.environment, false)?;
    let known = run::owned(host.as_ref(), run::known(&host.ran())?);
    if known.is_empty() {
        return Ok(done(format!(
            "proptastic knows no property here yet, so it can't tell whose inputs are whose: a \
             first run registers them.\n  proptastic run{}\n\n{CACHE}\n",
            dir_word(asked.words)
        )));
    }
    let chosen = select::selected(&known, asked.line, asked.args)?;
    let mut held = Held::read(&known, &chosen, host.as_ref(), asked.environment)?;
    if let Some(dir) = asked.line.value("merge") {
        return merge(dir, &held, asked);
    }
    if asked.line.flag("prune") {
        return prune(&mut held, &chosen, asked);
    }
    Ok(done(shown(&held, &known, asked)))
}

fn done(stdout: String) -> Answer {
    Answer {
        stdout,
        stderr: String::new(),
        exit: 0,
    }
}

/// The corpus as it is: each property chosen and the inputs it keeps, and the orphans.
struct Held<'a> {
    /// Each property chosen, the corpus root it's under, and its directory as read.
    kept: Vec<(&'a Known, PathBuf, Kept)>,
    /// The directories no property in the manifests uses.
    orphans: Vec<Kept>,
    /// Each corpus root read, in order.
    roots: Vec<PathBuf>,
    /// The names of the directories of the properties not chosen, which a merge leaves out.
    unchosen: Vec<OsString>,
}

impl<'a> Held<'a> {
    fn read(
        known: &'a [Known],
        chosen: &[&'a Known],
        host: &dyn Host,
        environment: &Environment,
    ) -> Result<Held<'a>, Failure> {
        let roots: Vec<PathBuf> = roots(&host.homes(), environment);
        let mut kept = Vec::new();
        let mut orphans = Vec::new();
        let mut read = Vec::new();
        for root in &roots {
            let dirs = corpus::read(root).map_err(disk)?;
            read.extend(dirs.into_iter().map(|dir| (root.clone(), dir)));
        }
        for (root, dir) in read {
            let owner = owner(known, &root, &dir.dir, host, environment);
            let wanted = owner.filter(|owner| chosen.iter().any(|c| std::ptr::eq(*c, *owner)));
            match (owner, wanted) {
                (None, _) => orphans.push(dir),
                (Some(_), Some(owner)) => kept.push((owner, root, dir)),
                (Some(_), None) => {}
            }
        }
        for known in chosen {
            if !kept.iter().any(|(had, _, _)| std::ptr::eq(*had, *known)) {
                let root = root_of(&host.home(&known.0, &known.1), environment);
                let dir = corpus::dir(&root, &known.1.key);
                kept.push((*known, root, empty(dir)));
            }
        }
        let unchosen = known
            .iter()
            .filter_map(|(_, p)| Some(corpus::dir(Path::new(""), &p.key).file_name()?.into()))
            // Every one chosen is kept above; two modules' properties can share a directory's name,
            // and one chosen is enough.
            .filter(|name: &OsString| {
                !kept
                    .iter()
                    .any(|(_, _, k)| k.dir.file_name() == Some(name.as_os_str()))
            })
            .collect();
        Ok(Held {
            kept,
            orphans,
            roots,
            unchosen,
        })
    }
}

/// The directories of inputs kept that no property of `known` uses.
pub(crate) fn unused(
    known: &[Known],
    host: &dyn Host,
    environment: &Environment,
) -> Result<Vec<PathBuf>, Failure> {
    let held = Held::read(known, &[], host, environment)?;
    Ok(held.orphans.into_iter().map(|kept| kept.dir).collect())
}

/// The property whose corpus directory under `root` is `dir`.
fn owner<'a>(
    known: &'a [Known],
    root: &Path,
    dir: &Path,
    host: &dyn Host,
    environment: &Environment,
) -> Option<&'a Known> {
    known.iter().find(|(module, property)| {
        root_of(&host.home(module, property), environment) == root
            && corpus::dir(root, &property.key) == dir
    })
}

fn empty(dir: PathBuf) -> Kept {
    Kept {
        dir,
        property: None,
        entries: Vec::new(),
    }
}

/// The corpus root of the tests that run in `home`: `PROPTASTIC_CORPUS`, from `home` when it's
/// relative, as the library reads it there, else `.proptastic/corpus` in it.
pub(crate) fn root_of(home: &Path, environment: &Environment) -> PathBuf {
    match environment.get("PROPTASTIC_CORPUS") {
        Some(root) => home.join(root),
        None => home.join(corpus::DIR),
    }
}

/// Every corpus root the directories the tests run in have, once each.
fn roots(homes: &[PathBuf], environment: &Environment) -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = homes
        .iter()
        .map(|home| root_of(home, environment))
        .collect();
    roots.sort();
    roots.dedup();
    roots
}

fn disk(error: proptastic_files::Error) -> Failure {
    Code::Disk.with(format!(
        "couldn't read {}: {}",
        error.file.display(),
        error.problem
    ))
}

/// How many of `entries` are stale under the domains of shape `domains`.
fn stale(entries: &[Entry], domains: &str) -> usize {
    let fingerprint = corpus::fingerprint(domains);
    entries
        .iter()
        .filter(|entry| entry.stale_under(&fingerprint))
        .count()
}

/// The corpus, shown: each property's inputs, by the name it has among `known`, then the orphans
/// with their cause, then the facts.
fn shown(held: &Held<'_>, known: &[Known], asked: &Asked<'_>) -> String {
    let color = asked.color;
    let mut out = heading(" Inputs kept ", color);
    let mut rows: Vec<(String, String)> = held
        .kept
        .iter()
        .map(|(property, _, kept)| {
            let stale = stale(&kept.entries, &property.1.domains);
            let mut said = if kept.entries.is_empty() {
                "none".to_string()
            } else {
                inputs(kept.entries.len())
            };
            if stale > 0 {
                said.push_str(&format!(" · {} stale", thousands(stale as u64)));
            }
            (
                names::with_display(select::name_in(known, &property.1), &property.1),
                said,
            )
        })
        .collect();
    rows.sort();
    let width = rows
        .iter()
        .map(|(name, _)| name.chars().count())
        .max()
        .unwrap_or(0);
    for (name, said) in &rows {
        let pad = " ".repeat(width - name.chars().count());
        out.push_str(&format!(
            "  {}{pad}  {said}\n",
            paint::paint(color, paint::BOLD, name)
        ));
    }
    if !held.orphans.is_empty() {
        out.push('\n');
        out.push_str(&orphans(&held.orphans, color));
        out.push_str(&format!(
            "\n  {} drops them; nothing does it unasked.\n",
            paint::paint(
                color,
                paint::CYAN,
                &format!("proptastic corpus --prune{}", dir_word(asked.words))
            )
        ));
    }
    out.push('\n');
    out.push_str(&facts(held, asked));
    out.push_str(&format!("\n{CACHE}\n"));
    out
}

/// `1 input`, `12 inputs`.
fn inputs(count: usize) -> String {
    let noun = if count == 1 { "input" } else { "inputs" };
    format!("{} {noun}", thousands(count as u64))
}

fn heading(name: &str, color: bool) -> String {
    let rule = glyphs::RULE.repeat(72 - name.chars().count());
    format!(
        "{}\n\n",
        paint::paint(color, paint::BOLD, &format!("{name}{rule}"))
    )
}

/// A directory's key: its `property.txt`'s, else its own name.
fn key_of(kept: &Kept) -> String {
    kept.property
        .as_ref()
        .map(|description| description.key.clone())
        .filter(|key| !key.is_empty())
        .unwrap_or_else(|| {
            kept.dir
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default()
        })
}

/// Why a directory is likely an orphan: an `.id(…)` changed or gone for one keyed on an id, else
/// a test renamed, which an `.id(…)` would have survived.
fn cause(kept: &Kept) -> &'static str {
    if key_of(kept).starts_with("id.") {
        "an .id(…) changed, or its property is gone"
    } else {
        "renamed tests? give them .id(…)"
    }
}

/// The orphans, headed by their count and likely cause, each with its inputs.
fn orphans(orphans: &[Kept], color: bool) -> String {
    let causes: BTreeSet<&str> = orphans.iter().map(cause).collect();
    let noun = if orphans.len() == 1 {
        "orphan"
    } else {
        "orphans"
    };
    let head = match causes.iter().next() {
        Some(cause) if causes.len() == 1 => {
            format!("{} {noun}: {cause}", thousands(orphans.len() as u64))
        }
        _ => format!(
            "{} {noun}, directories no property here uses",
            thousands(orphans.len() as u64)
        ),
    };
    let mut out = format!(" {} {head}\n", paint::paint(color, paint::AMBER, "!"));
    let keys: Vec<String> = orphans.iter().map(key_of).collect();
    let width = keys
        .iter()
        .map(|key| key.chars().count())
        .max()
        .unwrap_or(0);
    for (orphan, key) in orphans.iter().zip(&keys) {
        let pad = " ".repeat(width - key.chars().count());
        let why = if causes.len() > 1 {
            format!(": {}", cause(orphan))
        } else {
            String::new()
        };
        out.push_str(&format!(
            "    {key}{pad}  {}{why}\n",
            inputs(orphan.entries.len())
        ));
    }
    out
}

/// The facts: where the corpus is, and what it keeps.
fn facts(held: &Held<'_>, asked: &Asked<'_>) -> String {
    let total: usize = held
        .kept
        .iter()
        .map(|(_, _, kept)| kept.entries.len())
        .sum();
    let with = held
        .kept
        .iter()
        .filter(|(_, _, kept)| !kept.entries.is_empty())
        .count();
    let stale: usize = held
        .kept
        .iter()
        .map(|(known, _, kept)| stale(&kept.entries, &known.1.domains))
        .sum();
    let noun = if with == 1 { "property" } else { "properties" };
    let mut kept = format!(
        "{} kept for {} {noun}",
        inputs(total),
        thousands(with as u64)
    );
    if stale > 0 {
        kept.push_str(&format!(" · {} stale", thousands(stale as u64)));
    }
    if !held.orphans.is_empty() {
        let noun = if held.orphans.len() == 1 {
            "orphan"
        } else {
            "orphans"
        };
        kept.push_str(&format!(
            " · {} {noun}",
            thousands(held.orphans.len() as u64)
        ));
    }
    let places: Vec<String> = held
        .roots
        .iter()
        .map(|root| shown_path(root, &asked.environment.cwd))
        .collect();
    format!("  Corpus  {}\n    Kept  {kept}\n", places.join(" · "))
}

/// The directory as typed, after a command it prints: nothing for `.`.
pub(crate) fn dir_word(words: &Words) -> String {
    if words.dir == "." {
        String::new()
    } else {
        format!(" {}", proptastic_hosts::quoted(&words.dir))
    }
}

/// `path` as typed from `here`: relative when it's within `here`, else whole.
pub(crate) fn shown_path(path: &Path, here: &Path) -> String {
    let resolved = |path: &Path| {
        path.ancestors()
            .find_map(|base| {
                let real = std::fs::canonicalize(base).ok()?;
                Some(real.join(path.strip_prefix(base).ok()?))
            })
            .unwrap_or_else(|| path.to_path_buf())
    };
    let (path, here) = (resolved(path), resolved(here));
    path.strip_prefix(&here).map_or_else(
        |_| path.display().to_string(),
        |inside| inside.display().to_string(),
    )
}

/// Copies another corpus's entries in: each into the directory of the property with its key, or
/// as it's named under the project's corpus; an entry already kept, by its name, is left, and so
/// are those of a property `--only` or `--skip` leaves out.
fn merge(dir: &str, held: &Held<'_>, asked: &Asked<'_>) -> Result<Answer, Failure> {
    let from = asked.environment.cwd.join(dir);
    if !from.is_dir() {
        return Err(Code::NoDirectory.with(format!(
            "--merge={dir} names no directory, so there's nothing to merge. It takes a corpus's \
             directory, such as CI's downloaded artifact:\n  proptastic corpus --merge=<dir>{}",
            dir_word(asked.words)
        )));
    }
    let theirs = corpus::read(&from).map_err(disk)?;
    let fallback = held
        .roots
        .first()
        .cloned()
        .unwrap_or_else(|| asked.project.dir.join(corpus::DIR));
    let (mut added, mut had, mut into) = (0usize, 0usize, BTreeSet::new());
    for kept in &theirs {
        let name = kept.dir.file_name().map(PathBuf::from).unwrap_or_default();
        if held
            .unchosen
            .iter()
            .any(|unchosen| name.as_os_str() == unchosen)
        {
            continue;
        }
        let target = held
            .kept
            .iter()
            .find(|(_, _, ours)| ours.dir.file_name() == Some(name.as_os_str()))
            .map_or_else(|| fallback.join(&name), |(_, _, ours)| ours.dir.clone());
        let copied = copied(kept, &target)?;
        if copied.0 > 0 {
            into.insert(target);
        }
        added += copied.0;
        had += copied.1;
    }
    let whose = if into.len() == 1 {
        "property's corpus"
    } else {
        "properties' corpora"
    };
    Ok(done(format!(
        "merged {} new {} from {dir} into {} {whose}; {} {} kept already, by name.\n\n\
         {CACHE}\n",
        thousands(added as u64),
        if added == 1 { "input" } else { "inputs" },
        thousands(into.len() as u64),
        thousands(had as u64),
        if had == 1 { "was" } else { "were" }
    )))
}

/// Copies `kept`'s entries into `target`, with its description where `target` has none: how many
/// were new, and how many were there already.
fn copied(kept: &Kept, target: &Path) -> Result<(usize, usize), Failure> {
    let write = |from: &Path, to: &Path| {
        crate::folder::create_dir_all(target)
            .and_then(|()| std::fs::copy(from, to).map(|_| ()))
            .map_err(|error| Code::Disk.with(format!("couldn't write {}: {error}", to.display())))
    };
    let description = kept.dir.join(corpus::DESCRIPTION);
    if description.is_file() && !target.join(corpus::DESCRIPTION).is_file() {
        write(&description, &target.join(corpus::DESCRIPTION))?;
    }
    let (mut added, mut had) = (0, 0);
    for entry in &kept.entries {
        let name = format!("{}.txt", entry.hash);
        let to = target.join(&name);
        if to.is_file() {
            had += 1;
        } else {
            write(&kept.dir.join(&name), &to)?;
            added += 1;
        }
    }
    Ok((added, had))
}

/// Drops the orphans, the stale entries that don't decode, those outside the cover, and those
/// past the cap, saying each.
fn prune(held: &mut Held<'_>, chosen: &[&Known], asked: &Asked<'_>) -> Result<Answer, Failure> {
    let mut said = Vec::new();
    for orphan in &held.orphans {
        std::fs::remove_dir_all(&orphan.dir).map_err(|error| {
            Code::Disk.with(format!("couldn't delete {}: {error}", orphan.dir.display()))
        })?;
    }
    if !held.orphans.is_empty() {
        let names: Vec<String> = held.orphans.iter().map(key_of).collect();
        said.push(format!(
            "dropped {} {}: {}",
            thousands(held.orphans.len() as u64),
            if held.orphans.len() == 1 {
                "orphan"
            } else {
                "orphans"
            },
            select::listed(names.iter().map(String::as_str))
        ));
    }
    said.push(rekeyed(held, chosen, asked)?);
    let (cover_said, covers) = covered(held, asked.environment)?;
    said.extend(cover_said);
    said.push(capped(held, &covers)?);
    let lines: Vec<String> = said.iter().map(|line| format!("{line}.\n")).collect();
    Ok(done(format!(
        "{}\n{CACHE}. A prune has no undo.\n",
        lines.concat()
    )))
}

/// The stale entries: the properties that have any run with `PROPTASTIC_CORPUS_REKEY=true`, so
/// the library re-keys those that still decode; then those still stale are dropped.
fn rekeyed(held: &mut Held<'_>, chosen: &[&Known], asked: &Asked<'_>) -> Result<String, Failure> {
    let staled: Vec<&Known> = held
        .kept
        .iter()
        .filter(|(known, _, kept)| stale(&kept.entries, &known.1.domains) > 0)
        .map(|(known, _, _)| *known)
        .filter(|known| chosen.iter().any(|c| std::ptr::eq(*c, *known)))
        .collect();
    if staled.is_empty() {
        return Ok("no entry was stale".to_string());
    }
    rekeying(&staled, asked)?;
    let (mut kept, mut dropped) = (0, 0);
    for (known, _, read) in &mut held.kept {
        let before = stale(&read.entries, &known.1.domains);
        if before == 0 {
            continue;
        }
        *read = corpus::read_kept(&read.dir).map_err(disk)?;
        let fingerprint = corpus::fingerprint(&known.1.domains);
        let still: Vec<Entry> = read
            .entries
            .iter()
            .filter(|e| e.stale_under(&fingerprint))
            .cloned()
            .collect();
        remove(read, &still)?;
        dropped += still.len();
        kept += before - still.len();
    }
    Ok(format!(
        "of the stale entries, {} re-keyed; {} dropped",
        if kept == 1 {
            "1 still decodes and was".to_string()
        } else {
            format!("{} still decode and were", thousands(kept as u64))
        },
        if dropped == 1 {
            "1 didn't, and was".to_string()
        } else {
            format!("{} didn't, and were", thousands(dropped as u64))
        }
    ))
}

/// Runs the properties `staled` once, replaying only, with `PROPTASTIC_CORPUS_REKEY=true`: each
/// alone, or every test when the host can't run one alone, as a Rust property named by its
/// `.id(…)` alone.
fn rekeying(staled: &[&Known], asked: &Asked<'_>) -> Result<(), Failure> {
    let host = run::host(asked.project, asked.environment, true)?;
    let pairs: Vec<_> = staled
        .iter()
        .map(|(module, property)| (module, &property.property))
        .collect();
    let invocation = if staled.iter().all(|(_, property)| host.alone(property)) {
        host.only(&pairs, &[], &[])
    } else {
        host.everything(&[])
    };
    let ran = invocation.shown(&asked.environment.cwd);
    {
        use std::io::Write as _;
        let _ = writeln!(
            std::io::stderr(),
            "proptastic: running the properties with stale inputs, to keep those that still \
             decode: {ran}"
        );
    }
    let set = |name: &str, value: &str| Variable::Set(name.to_string(), value.to_string());
    let variables = [
        set("PROPTASTIC_COMMANDS", "proptastic"),
        set("PROPTASTIC_TRIES", "0"),
        set("PROPTASTIC_CORPUS_REKEY", "true"),
    ];
    process::run(&invocation, &variables, Output::Kept)
        .map_err(|error| Code::Other.with(format!("couldn't run {ran}: {error}")))?;
    Ok(())
}

/// Deletes `gone` from `kept`, its directory and its entries.
fn remove(kept: &mut Kept, gone: &[Entry]) -> Result<(), Failure> {
    for entry in gone {
        let file = kept.dir.join(format!("{}.txt", entry.hash));
        std::fs::remove_file(&file).map_err(|error| {
            Code::Disk.with(format!("couldn't delete {}: {error}", file.display()))
        })?;
    }
    kept.entries
        .retain(|entry| !gone.iter().any(|g| g.hash == entry.hash));
    Ok(())
}

/// What mutastic recorded of one corpus: for each entry, the mutants it caught.
type Caught = BTreeMap<String, BTreeSet<String>>;

/// mutastic's record, `PROPTASTIC_CORPUS_MATRIX`: a line an entry and mutant, tab-separated, the
/// key, the entry's hash, the mutant, then `caught`, `passed` or `discarded`. By key, each entry
/// measured and what it caught.
fn matrix(text: &str) -> BTreeMap<String, Caught> {
    let mut read: BTreeMap<String, Caught> = BTreeMap::new();
    for line in text.lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        let [key, hash, mutant, outcome, ..] = fields.as_slice() else {
            continue;
        };
        let caught = read
            .entry((*key).to_string())
            .or_default()
            .entry((*hash).to_string())
            .or_default();
        if *outcome == "caught" {
            caught.insert((*mutant).to_string());
        }
    }
    read
}

/// The cover (decision 173): each property's entries that mutastic measured and that the cover
/// doesn't need are dropped; one it never measured is kept, as nothing says what it catches. An
/// entry the record names that the corpus no longer has is left out of the search.
fn covered(
    held: &mut Held<'_>,
    environment: &Environment,
) -> Result<(Vec<String>, Covers), Failure> {
    let mut covers = Covers::new();
    let Some(file) = environment.get("PROPTASTIC_CORPUS_MATRIX") else {
        return Ok((
            vec![
                "no minimal cover: it needs a mutastic run that records which entry caught which \
                 mutant, with PROPTASTIC_CORPUS_MATRIX naming the file, then this prune with it set"
                    .to_string(),
            ],
            covers,
        ));
    };
    let path = environment.cwd.join(file);
    let text = std::fs::read_to_string(&path).map_err(|error| {
        Code::Disk.with(format!(
            "couldn't read PROPTASTIC_CORPUS_MATRIX, {file}: {error}. It names the file a \
             mutastic run records which entry caught which mutant in. To prune without the \
             cover:\n  unset PROPTASTIC_CORPUS_MATRIX"
        ))
    })?;
    let measured = matrix(&text);
    let mut said = Said::default();
    for (known, _, read) in &mut held.kept {
        let Some(caught) = measured.get(&known.1.key) else {
            continue;
        };
        let caught: Caught = caught
            .iter()
            .filter(|(hash, _)| read.entries.iter().any(|entry| &entry.hash == *hash))
            .map(|(hash, mutants)| (hash.clone(), mutants.clone()))
            .collect();
        let cover = cover::cover(&caught);
        let gone: Vec<Entry> = read
            .entries
            .iter()
            .filter(|entry| caught.contains_key(&entry.hash) && !cover.kept.contains(&entry.hash))
            .cloned()
            .collect();
        remove(read, &gone)?;
        said.dropped += gone.len();
        said.add(&known.1.key, &cover);
        covers.insert(read.dir.clone(), cover.kept);
    }
    Ok((said.lines(file), covers))
}

/// What the covers kept and dropped, and where one isn't the fewest or misses a mutant.
#[derive(Default)]
struct Said {
    kept: usize,
    dropped: usize,
    /// For each property whose cover isn't the fewest or misses a mutant, the line saying so.
    caveats: Vec<String>,
}

impl Said {
    fn add(&mut self, key: &str, cover: &Cover) {
        self.kept += cover.kept.len();
        let steps = thousands(cover::STEPS);
        if !cover.missed.is_empty() {
            let why = if cover.searched {
                format!("no {CAP} inputs catch every mutant any entry caught")
            } else {
                format!("the search for a cover stopped after {steps} steps")
            };
            let count = cover.missed.len();
            self.caveats.push(format!(
                "{key}: {why}, so the {CAP} kept, picked greedily, miss {} {}: {}",
                thousands(count as u64),
                if count == 1 { "mutant" } else { "mutants" },
                select::listed(cover.missed.iter().map(String::as_str))
            ));
        } else if !cover.searched {
            self.caveats.push(format!(
                "{key}: the search for the fewest stopped after {steps} steps, so its {} \
                 catch every mutant any entry caught but may not be the fewest",
                inputs(cover.kept.len())
            ));
        }
    }

    fn lines(self, file: &str) -> Vec<String> {
        let dropped = thousands(self.dropped as u64);
        let head = if self.caveats.is_empty() {
            format!(
                "the minimal cover from {file} keeps {} that {} every mutant any entry caught; \
                 {dropped} dropped",
                inputs(self.kept),
                if self.kept == 1 { "catches" } else { "catch" },
            )
        } else {
            format!(
                "the cover from {file} keeps {}; {dropped} dropped",
                inputs(self.kept)
            )
        };
        std::iter::once(head).chain(self.caveats).collect()
    }
}

/// Each property's cover, by its directory.
type Covers = BTreeMap<PathBuf, BTreeSet<String>>;

/// Each property held to [`CAP`] entries: the cover's, then the smallest, as the library orders
/// them.
fn capped(held: &mut Held<'_>, covers: &Covers) -> Result<String, Failure> {
    let mut dropped = 0;
    for (_, _, read) in &mut held.kept {
        if read.entries.len() <= CAP {
            continue;
        }
        if let Some(cover) = covers.get(&read.dir) {
            read.entries
                .sort_by_key(|entry| !cover.contains(&entry.hash));
        }
        let gone: Vec<Entry> = read.entries[CAP..].to_vec();
        remove(read, &gone)?;
        dropped += gone.len();
    }
    Ok(format!(
        "each property holds at most {CAP}; {} past it dropped",
        thousands(dropped as u64)
    ))
}

mod cover;

#[cfg(test)]
mod tests;
