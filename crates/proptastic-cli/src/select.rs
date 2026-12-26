//! Which properties a run runs: every one the manifests have, or those `--only` and `--at` name,
//! but those `--skip` does, each by its exact id in its host's form (decision 50). `--only` also takes its name from its
//! outermost class, module or suite, `NestedTest$Inner#keepsSize` or `tests::inner::keeps_size`, a
//! Rust test's path, its innermost one's alone, `Inner#keepsSize`, the method's or function's name
//! alone, or the name its framework shows (decision 180), when exactly one property has it, a C#
//! property's each with its spaces or with the `_` its id has for each; `--at`
//! takes the line its `forAll` is on. Where no property is called what `--only` or `--skip` gives,
//! a `*` in it is any run of characters, none too, and it chooses every property with an id or a
//! name it matches whole ([`matches`]): no other character is special, as names hold `.`, `(`, `$`
//! and `::` (decision 200). A name, a pattern or a line that matches nothing is an error with the one close name or the
//! lines that have one, never a run of nothing that passes.
//!
//! In a Rust workspace, whose manifest has each `for_all` by its path from the workspace's root,
//! `--at` reads a path that names a file as typed from where it was typed, so `src/lib.rs` in one
//! package isn't another's too, and its errors say `for_all`.

use std::path::Path;

use proptastic_files::manifest::Property;
use proptastic_hosts::{Module, quoted};
use tastic_output::similar;

use crate::failure::{Code, Failure};
use crate::line::Line;
use crate::names;

/// A property the manifests have, and the module whose manifest it's in.
pub type Known = (Module, Named);

/// A property as its manifest has it, with the name its test's framework shows, where the code
/// gives one (decision 180), which `proptastic-files` reads apart from the [`Property`]
/// (`manifest::read_display_names`) so that its fields stay those it had at 1.1.0.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Named {
    pub property: Property,
    pub display_name: Option<String>,
}

impl From<Property> for Named {
    /// `property`, whose code gives it no display name.
    fn from(property: Property) -> Self {
        Self {
            property,
            display_name: None,
        }
    }
}

impl std::ops::Deref for Named {
    type Target = Property;

    fn deref(&self) -> &Property {
        &self.property
    }
}

impl std::ops::DerefMut for Named {
    fn deref_mut(&mut self) -> &mut Property {
        &mut self.property
    }
}

/// The properties `line` chooses among `known`: those its `--only` and `--at` name, or every one,
/// but those its `--skip` names. `args` is the line as typed, to write it again.
pub fn selected<'a>(
    known: &'a [Known],
    line: &Line,
    args: &[String],
) -> Result<Vec<&'a Known>, Failure> {
    let chosen = chosen(known, &line.values("only"), &line.values("at"), args)?;
    unskipped(known, chosen, &line.values("skip"), args)
}

/// Whether `line` chooses among the properties at all, by `--only`, `--at` or `--skip`.
pub fn chooses(line: &Line) -> bool {
    ["only", "at", "skip"]
        .iter()
        .any(|option| !line.values(option).is_empty())
}

/// The properties `only` and `at` name among `known`, in the order they're named, each once, a
/// pattern's in the manifests' order; every one of `known` when neither names any.
pub fn chosen<'a>(
    known: &'a [Known],
    only: &[&str],
    at: &[&str],
    args: &[String],
) -> Result<Vec<&'a Known>, Failure> {
    if known.is_empty() || (only.is_empty() && at.is_empty()) {
        return chosen_in(known, only, at, args, None);
    }
    let mut chosen = Vec::new();
    for name in only {
        add(&mut chosen, named_or_matching(known, name, args)?);
    }
    for line in at {
        add(&mut chosen, at_line(known, line, args, None)?);
    }
    Ok(chosen)
}

/// Adds each of `found` that `chosen` hasn't yet.
fn add<'a>(chosen: &mut Vec<&'a Known>, found: Vec<&'a Known>) {
    for known in found {
        if !chosen.iter().any(|had| std::ptr::eq(*had, known)) {
            chosen.push(known);
        }
    }
}

/// `chosen` of `known`, without those `skip` names, which wins over what chose them: an error when
/// one of `skip` names nothing, or when nothing is left.
fn unskipped<'a>(
    known: &'a [Known],
    chosen: Vec<&'a Known>,
    skip: &[&str],
    args: &[String],
) -> Result<Vec<&'a Known>, Failure> {
    if skip.is_empty() {
        return Ok(chosen);
    }
    if known.is_empty() {
        return Err(none_registered(skip, &[], args));
    }
    let mut skipped = Vec::new();
    for name in skip {
        add(&mut skipped, named_or_matching(known, name, args)?);
    }
    let left: Vec<&Known> = chosen
        .iter()
        .copied()
        .filter(|known| !skipped.iter().any(|skip| std::ptr::eq(*skip, *known)))
        .collect();
    if left.is_empty() {
        return Err(all_skipped(&chosen, args));
    }
    Ok(left)
}

/// `--skip` leaves out every property `chosen`: which, by what, and the line again without it.
fn all_skipped(chosen: &[&Known], args: &[String]) -> Failure {
    let given: Vec<&str> = ["--only", "--at"]
        .into_iter()
        .filter(|option| args.iter().any(|arg| is_option(arg, option)))
        .collect();
    let chose = if given.is_empty() {
        "here".to_string()
    } else {
        format!("{} chose", given.join(" and "))
    };
    Code::UnknownProperty.with(format!(
        "--skip leaves out every property {chose}, so there's none left: {}. Without it:\n  \
         proptastic {}",
        listed(chosen.iter().map(|(_, p)| p.id.as_str())),
        without(args, &["--skip"])
    ))
}

/// A Rust workspace, as `--at` reads its paths: the manifest's are from `root`, and a person types
/// theirs from `cwd`.
#[derive(Debug, Clone, Copy)]
pub struct Rooted<'a> {
    pub root: &'a Path,
    pub cwd: &'a Path,
}

impl Rooted<'_> {
    /// The file `path` names as typed from `cwd`, as a path from `root` with `/` between its
    /// directories, when it's a file in the workspace.
    fn within(&self, path: &str) -> Option<String> {
        let file = std::fs::canonicalize(self.cwd.join(path)).ok()?;
        let root = std::fs::canonicalize(self.root).ok()?;
        let inside = file.strip_prefix(root).ok()?;
        let parts: Vec<String> = inside
            .components()
            .map(|part| part.as_os_str().to_string_lossy().into_owned())
            .collect();
        file.is_file().then(|| parts.join("/"))
    }
}

/// The properties `only` and `at` name among `known`, as `explain` takes them: `only` by name
/// alone, never a pattern, and in the Rust workspace `rooted` names, if any, `at`'s paths read
/// from where they were typed, and its errors in its words.
pub fn chosen_in<'a>(
    known: &'a [Known],
    only: &[&str],
    at: &[&str],
    args: &[String],
    rooted: Option<Rooted<'_>>,
) -> Result<Vec<&'a Known>, Failure> {
    if only.is_empty() && at.is_empty() {
        return Ok(known.iter().collect());
    }
    if known.is_empty() {
        return Err(none_registered(only, at, args));
    }
    let mut chosen: Vec<&Known> = Vec::new();
    for name in only {
        add(&mut chosen, named(known, name, args)?);
    }
    for line in at {
        add(&mut chosen, at_line(known, line, args, rooted)?);
    }
    Ok(chosen)
}

pub use crate::names::header;

/// The name a command proptastic offers gives `property`, one of `known`: its header's, when it
/// names that property alone, else its id, as a Rust test's header can be two packages'.
pub fn name_in(known: &[Known], property: &Property) -> String {
    let header = header(property);
    match named(known, &header, &[]).as_deref() {
        Ok([(_, one)]) if one.id == property.id => header,
        _ => property.id.clone(),
    }
}

/// The names `--only` and `explain` take for `property` besides its id (decision 180): from its
/// outermost class, module or suite, `NestedTest$Inner#keepsSize` or `tests::inner::keeps_size`,
/// its innermost one's alone, `Inner#keepsSize` or `inner::keeps_size`, its method's or
/// function's, and the name its framework shows, where the code gives one.
fn names(property: &Named) -> Vec<String> {
    let mut names = vec![
        header(property),
        names::innermost(property),
        property.method.clone(),
    ];
    names.extend(property.display_name.clone());
    names
}

/// The properties `name` names: by exact id, else by one of its [`names`].
fn named<'a>(known: &'a [Known], name: &str, args: &[String]) -> Result<Vec<&'a Known>, Failure> {
    let exact: Vec<&Known> = known.iter().filter(|(_, p)| p.id == name).collect();
    if !exact.is_empty() {
        return Ok(exact);
    }
    let called = called(known, name);
    match called.as_slice() {
        [] => Err(unknown(known, name, args)),
        [one] => Ok(vec![*one]),
        several => Err(several_called(several, name, args)),
    }
}

/// The properties one of whose [`names`] is `name`; where none is, the C# properties whose id or
/// one of whose names is `name` once both are spelled as the id spells a name
/// ([`names::spelled_as_id`]), so an F# test written with spaces is named by its id typed as the
/// test is written, `Codec.Tests.HeaderTests#any bytes read as a header or none`, and by its
/// header typed as the id is, `HeaderTests#any_bytes_read_as_a_header_or_none`.
fn called<'a>(known: &'a [Known], name: &str) -> Vec<&'a Known> {
    let exact: Vec<&Known> = known
        .iter()
        .filter(|(_, p)| names(p).iter().any(|each| each == name))
        .collect();
    if !exact.is_empty() {
        return exact;
    }
    known
        .iter()
        .filter(|(_, p)| spelled_alike(p, name))
        .collect()
}

/// Whether `name` is `property`'s id or one of its [`names`] once each is spelled as a C# id
/// spells a name: never for another edition's property.
fn spelled_alike(property: &Named, name: &str) -> bool {
    let Some(typed) = names::spelled_as_id(property, name) else {
        return false;
    };
    std::iter::once(property.id.clone())
        .chain(names(property))
        .any(|each| names::spelled_as_id(property, &each).is_some_and(|spelled| spelled == typed))
}

/// The properties `typed` names, or, when no property is called that and it has a `*`, those it
/// matches: a display name may have a `*` of its own, so the exact name is tried first.
fn named_or_matching<'a>(
    known: &'a [Known],
    typed: &str,
    args: &[String],
) -> Result<Vec<&'a Known>, Failure> {
    let exact = known.iter().any(|(_, p)| p.id == typed) || !called(known, typed).is_empty();
    if exact || !typed.contains('*') {
        return named(known, typed, args);
    }
    let matching = matching(known, typed);
    if matching.is_empty() {
        return Err(unmatched(known, typed, args));
    }
    Ok(matching)
}

/// The properties `pattern` matches, by id or by one of their [`names`].
fn matching<'a>(known: &'a [Known], pattern: &str) -> Vec<&'a Known> {
    known
        .iter()
        .filter(|(_, p)| {
            matches(pattern, &p.id) || names(p).iter().any(|name| matches(pattern, name))
        })
        .collect()
}

/// Whether `pattern` is the whole of `name`, each `*` in it any run of characters, none too, and
/// every other character itself.
fn matches(pattern: &str, name: &str) -> bool {
    let Some((start, rest)) = pattern.split_once('*') else {
        return pattern == name;
    };
    let Some(mut left) = name.strip_prefix(start) else {
        return false;
    };
    let (middle, end) = rest.rsplit_once('*').unwrap_or(("", rest));
    for part in middle.split('*') {
        let Some(at) = left.find(part) else {
            return false;
        };
        left = &left[at + part.len()..];
    }
    left.ends_with(end)
}

/// `pattern` matches no property: the line again with a `*` at each end, when that matches some, as
/// a pattern is a whole name's; else the ids.
fn unmatched(known: &[Known], pattern: &str, args: &[String]) -> Failure {
    let wider = format!("*{}*", pattern.trim_matches('*'));
    let wide = matching(known, &wider).len();
    match again(args, pattern, &wider).filter(|_| wide > 0) {
        Some(line) => Code::UnknownProperty.with(format!(
            "no property matches {pattern}, which has to match a whole name. {wider} matches \
             {wide}:\n{line}"
        )),
        None => Code::UnknownProperty.with(format!(
            "no property matches {pattern}. The properties proptastic knows here: {}.",
            listed(known.iter().map(|(_, p)| p.id.as_str()))
        )),
    }
}

/// No property is called `name`: the one close name, as typed in the line again; else the ids.
fn unknown(known: &[Known], name: &str, args: &[String]) -> Failure {
    let names: Vec<String> = known
        .iter()
        .flat_map(|(_, p)| std::iter::once(p.id.clone()).chain(names(p)))
        .collect();
    let close = similar::closest(name, names.iter().map(String::as_str));
    let said = format!("there's no property {name}.");
    match close.and_then(|close| again(args, name, close).map(|line| (close, line))) {
        Some((close, line)) => {
            Code::UnknownProperty.with(format!("{said} There's one called {close}.\n{line}"))
        }
        None => Code::UnknownProperty.with(format!(
            "{said} The properties proptastic knows here: {}.",
            listed(known.iter().map(|(_, p)| p.id.as_str()))
        )),
    }
}

/// `name` is more than one property's: each, and the line again with the first's id.
fn several_called(several: &[&Known], name: &str, args: &[String]) -> Failure {
    let ids: Vec<&str> = several.iter().map(|(_, p)| p.id.as_str()).collect();
    let said = format!(
        "{name} is the name of {} properties: {}. Name one by its id",
        ids.len(),
        listed(ids.iter().copied())
    );
    match ids.first().and_then(|first| again(args, name, first)) {
        Some(line) => Code::UnknownProperty.with(format!("{said}:\n{line}")),
        None => Code::UnknownProperty.with(format!("{said}.")),
    }
}

/// The properties whose `forAll` is on the line `typed`, `PATH:LINE`: a path ending in the one
/// the manifest has, `src/test/java/com/example/SortTest.java` for `com/example/SortTest.java`;
/// in a Rust workspace, a file's path from its root first.
fn at_line<'a>(
    known: &'a [Known],
    typed: &str,
    args: &[String],
    rooted: Option<Rooted<'_>>,
) -> Result<Vec<&'a Known>, Failure> {
    let (path, line) = place(typed);
    let path = rooted
        .and_then(|rooted| rooted.within(&path))
        .unwrap_or(path);
    let in_file: Vec<&Known> = known
        .iter()
        .filter(|(_, p)| p.at.as_ref().is_some_and(|at| same_file(&path, &at.path)))
        .collect();
    let on_line: Vec<&Known> = in_file
        .iter()
        .copied()
        .filter(|(_, p)| p.at.as_ref().is_some_and(|at| at.line == line))
        .collect();
    if on_line.is_empty() {
        let call = if rooted.is_some() {
            "for_all"
        } else if path.ends_with(".cs") {
            "ForAll"
        } else {
            "forAll"
        };
        return Err(no_property_at(known, &in_file, typed, args, call));
    }
    Ok(on_line)
}

/// No `forAll` on `line` of `path`: the lines of that file that have one, and the line again with
/// the nearest; or, when the file has none, the files that do. `call` is the edition's word for
/// `forAll`: Rust's `for_all`, C#'s `ForAll`.
fn no_property_at(
    known: &[Known],
    in_file: &[&Known],
    typed: &str,
    args: &[String],
    call: &str,
) -> Failure {
    let (path, line) = place(typed);
    let mut lines: Vec<u32> = in_file
        .iter()
        .filter_map(|(_, p)| p.at.as_ref().map(|at| at.line))
        .collect();
    lines.sort_unstable();
    lines.dedup();
    let Some(nearest) = lines.iter().copied().min_by_key(|had| had.abs_diff(line)) else {
        let mut files: Vec<&str> = known
            .iter()
            .filter_map(|(_, p)| p.at.as_ref().map(|at| at.path.as_str()))
            .collect();
        files.sort_unstable();
        files.dedup();
        let had = if files.is_empty() {
            format!("No property here says where its {call} is.")
        } else {
            format!("The files with one: {}.", listed(files.into_iter()))
        };
        return Code::NoPropertyAt.with(format!("no property's {call} is in {path}. {had}"));
    };
    let said = format!("no property's {call} is on line {line} of {path}.");
    let there = match lines.as_slice() {
        [one] => format!("There's one on line {one}"),
        many => format!(
            "There are {call} calls on lines {}",
            listed(
                many.iter()
                    .map(u32::to_string)
                    .collect::<Vec<_>>()
                    .iter()
                    .map(String::as_str)
            )
        ),
    };
    let instead = format!(
        "{}:{nearest}",
        typed.rsplit_once(':').map_or(typed, |(p, _)| p)
    );
    match again(args, typed, &instead) {
        Some(again) => Code::NoPropertyAt.with(format!("{said} {there}:\n{again}")),
        None => Code::NoPropertyAt.with(format!("{said} {there}.")),
    }
}

/// Whether `typed` and the manifest's `path` are one file: one ends with the other, on a
/// directory's boundary, as `src/test/java/com/example/SortTest.java` and `SortTest.java` both
/// name `com/example/SortTest.java`.
fn same_file(typed: &str, path: &str) -> bool {
    let within = |long: &str, short: &str| long == short || long.ends_with(&format!("/{short}"));
    within(typed, path) || within(path, typed)
}

/// `PATH:LINE`'s path, with `/` between its directories, and its line.
fn place(typed: &str) -> (String, u32) {
    let (path, line) = typed.rsplit_once(':').unwrap_or((typed, ""));
    (path.replace('\\', "/"), line.parse().unwrap_or(0))
}

/// `--only`, `--at` or `--skip` before any manifest: proptastic learns the properties on a first
/// run.
fn none_registered(only: &[&str], at: &[&str], args: &[String]) -> Failure {
    let named = only.first().or(at.first()).copied().unwrap_or_default();
    Code::UnknownProperty.with(format!(
        "there's no property {named} yet: proptastic learns which tests are properties on a \
         first run, which runs every test. To run them all, and register them:\n  proptastic {}",
        without(args, &["--only", "--at", "--skip"])
    ))
}

/// The line `args` again, without `options`, each of which takes a value: `--only=X` or `--only X`.
fn without(args: &[String], options: &[&str]) -> String {
    let mut words: Vec<String> = Vec::new();
    let mut value = false;
    for arg in args {
        let option = options.iter().any(|option| is_option(arg, option));
        if !value && !option {
            words.push(word(arg));
        }
        value = option && !arg.contains('=');
    }
    words.join(" ")
}

/// Whether `arg` is `option`, alone or with its value after an `=`.
fn is_option(arg: &str, option: &str) -> bool {
    arg.strip_prefix(option)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('='))
}

/// The line `args` again, the word `typed` given as `instead`, either a word of its own or after
/// an option's `=`; each word quoted for a shell where it needs it. `None` when it isn't there.
fn again(args: &[String], typed: &str, instead: &str) -> Option<String> {
    let at = args.iter().position(|arg| {
        arg == typed || arg.split_once('=').is_some_and(|(_, value)| value == typed)
    })?;
    let words: Vec<String> = args
        .iter()
        .enumerate()
        .map(|(index, arg)| match arg.split_once('=') {
            _ if index != at => word(arg),
            Some((option, _)) if arg != typed => format!("{option}={}", quoted(instead)),
            _ => quoted(instead),
        })
        .collect();
    Some(format!("  proptastic {}", words.join(" ")))
}

/// `arg` as a shell reads it as typed: an option's value quoted after its `=`, `--only='A#b()'`,
/// as a failure's rerun line has it; else the word.
fn word(arg: &str) -> String {
    match arg.split_once('=') {
        Some((option, value)) if option.starts_with("--") => format!("{option}={}", quoted(value)),
        _ => quoted(arg),
    }
}

/// `a`, `a and b`, `a, b and c`; past ten, the first ten and how many more.
pub fn listed<'a>(items: impl Iterator<Item = &'a str>) -> String {
    let items: Vec<&str> = items.collect();
    let (shown, more) = if items.len() > 10 {
        (&items[..10], items.len() - 10)
    } else {
        (&items[..], 0)
    };
    let mut text = match shown.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => shown.join(""),
    };
    if more > 0 {
        text = format!("{}, and {more} more", shown.join(", "));
    }
    text
}

#[cfg(test)]
mod tests;
