//! What a failure says after the check's own message (decisions 13 to 15, 19 to 21, 30, 35): a
//! header, then the facts with their keys right-aligned on the colon, as mutastic aligns its
//! summary, Java's `Report`.
//!
//! ```text
//! sort_keeps_size failed after 2 tries (seed 0x1ba2e4772f7cf8cc)
//!   shrunk counterexample: [0, 0]
//!                  pin it: .example(vec![0_i32, 0_i32])
//!               failed at: tests/sort.rs:19:9
//!                   saved: target/proptastic/events/sort_keeps_size-1a2b3c4d.json
//! ```
//!
//! The facts, in order: the counterexample, `shrunk` when shrinking made it smaller; `fails for
//! any`, the draws that fail whatever their value (decision 60); the pin line,
//! or the seed's when the input has no source form; `failed at`, where the check panicked; `rerun`,
//! the command that runs the test again from its seed ([`crate::rerun`]), after `replay`, the one that
//! runs the input alone, where a pin or seed can't bring it back (decision 226); and `saved`, the event
//! the CLI reads (R6). A pinned example's failure has no pin line. The
//! counterexample's key is always the longest, so its line keeps the two-space indent mutastic
//! reads. When a value spans lines, or the counterexample or the pin line passes the width, every
//! fact stacks, its key on a line and its value four spaces in below, and a value still too wide
//! breaks as rustfmt breaks a call. A closure's parameters can't be named at run time, so a draw
//! is named only by its `.named(…)` label or by `#[proptastic::property]`, which reads the
//! closure's pattern as it's compiled (E8, decision 141): `amount = 100, note = ""`, each value
//! in the pin line after a block comment naming it. A draw with no name is shown bare, as Java
//! shows one when javac kept no names.

use std::fmt::Debug;
use std::marker::PhantomData;
use std::path::Path;

use proptastic_files::events::Drawn;

use crate::attempt::Place;
use crate::explain::Apart;
use crate::form::Form;
use crate::found::Found;
use crate::run::counted;
use crate::source_form::{SourceForm, whole, written};
use crate::steps::Trace;
use crate::{Domain, Source, Writes};

/// The width a line may reach unless `COLUMNS` says otherwise.
pub(crate) const WIDTH_BY_DEFAULT: usize = 100;

/// The narrowest width `COLUMNS` can set.
pub(crate) const NARROWEST: usize = 40;

/// The facts that are for copying, whose length alone never stacks the block.
const COPIED: [&str; 4] = ["failed at", "replay", "rerun", "saved"];

/// The fact naming the draws that fail whatever their value (decision 60).
const FAILS_FOR_ANY: &str = "fails for any";

/// The fact naming the tz database a region zone's rules came from (decision 91).
const TZDB: &str = "tzdb";

/// What a flaky failure warns, on its `!` lines.
pub(crate) const FLAKY: &str = "flaky: the same input passed and failed, so the result depends on more than \
                     the input:\ntime, shared state, threads or iteration order. A pinned example \
                     will be flaky too.";

/// One fact: its key, its value, and a note shown after it as a comment, or empty. The note is for
/// reading, not pasting, so only the value decides whether the block stacks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Fact {
    pub key: &'static str,
    pub value: String,
    pub note: String,
}

impl Fact {
    pub(crate) fn new(key: &'static str, value: String) -> Self {
        Self {
            key,
            value,
            note: String::new(),
        }
    }
}

/// What the run can show of a value it checked: any [`SourceForm`], and a stateful test's run of
/// steps, which isn't one, so that `for_all(steps)` has a `.check()` of its own.
pub(crate) trait Shows {
    /// The value as a failure shows it, drawn from `several` draws when its domain is a tuple.
    fn showing(&self, several: bool) -> Shown;
}

impl<T: SourceForm> Shows for T {
    fn showing(&self, several: bool) -> Shown {
        Shown::of(self, several)
    }
}

/// A property's domain as its run sees it: what it draws, and how a failure shows what it drew,
/// by the values' own [`Shows`] or as the domain writes them ([`Through`]).
pub(crate) trait Showing<T>: Domain<T> {
    /// `value`, drawn from this domain, as a failure shows it.
    fn showing(&self, value: &T) -> Shown;
}

/// The run shows a value by its own [`Shows`]: a [`SourceForm`], or a run of steps.
pub(crate) struct ByValue;

/// The run shows a value as its domain writes it ([`Writes`], decision 127).
pub(crate) struct ByDomain;

/// The run shows three values as their domain writes each, a law's `a`, `b` and `c`, pinned as
/// one three-value example, `.example_abc(a, b, c)` (decision 172).
pub(crate) struct ByLaws;

/// A property's `domain`, drawing as it does, its values shown as `H` says: [`ByValue`] or
/// [`ByDomain`].
pub(crate) struct Through<'d, D, H> {
    domain: &'d D,
    how: PhantomData<H>,
}

impl<'d, D, H> Through<'d, D, H> {
    pub(crate) fn new(domain: &'d D) -> Self {
        Self {
            domain,
            how: PhantomData,
        }
    }
}

impl<T, D: Domain<T>, H> Domain<T> for Through<'_, D, H> {
    fn draw(&self, source: &mut Source) -> T {
        self.domain.draw(source)
    }

    fn weight(&self) -> u64 {
        self.domain.weight()
    }

    fn plain_choices(&self, value: &T) -> Option<Vec<u64>> {
        self.domain.plain_choices(value)
    }

    fn several(&self) -> bool {
        self.domain.several()
    }

    fn draws(&self) -> usize {
        self.domain.draws()
    }

    fn draw_apart(&self, apart: &mut Apart) -> T {
        self.domain.draw_apart(apart)
    }

    fn draw_for_check(&self, source: &mut Source) -> T {
        self.domain.draw_for_check(source)
    }
}

/// How the run shows a value `D` drew: [`ByValue`] or [`ByDomain`].
pub(crate) trait How<T, D> {
    /// `value`, drawn from `domain`, as a failure shows it.
    fn shown(domain: &D, value: &T) -> Shown;
}

impl<T: Shows, D: Domain<T>> How<T, D> for ByValue {
    fn shown(domain: &D, value: &T) -> Shown {
        value.showing(domain.several())
    }
}

impl<T: Debug, D: Writes<T>> How<T, D> for ByDomain {
    fn shown(domain: &D, value: &T) -> Shown {
        Shown::written(domain, value)
    }
}

impl<T: Debug, D: Writes<T>> How<T, D> for ByLaws {
    fn shown(domain: &D, value: &T) -> Shown {
        Shown {
            spread: true,
            ..Shown::written(domain, value)
        }
    }
}

impl<T, D: Domain<T>, H: How<T, D>> Showing<T> for Through<'_, D, H> {
    fn showing(&self, value: &T) -> Shown {
        H::shown(self.domain, value)
    }
}

/// The input as a failure shows it: each draw for people, the whole as source, the types in it
/// whose source doesn't name their fields, and the draws that fail whatever their value; or a
/// stateful test's steps, with what their pin notes.
pub(crate) struct Shown {
    draws: Vec<Form>,
    /// Each draw as an event lists it, every whole number in decimal, as it is (decision 188).
    raw: Vec<String>,
    /// Each draw's type, where the value says it: what one draw said by another must share.
    kinds: Vec<&'static str>,
    /// Each draw as the explain phase says it, where that isn't its value: its parts that didn't
    /// matter left out (decision 192), or said by an earlier draw (decision 193).
    general: Vec<Option<Form>>,
    source: Option<Form>,
    unnamed: Vec<String>,
    fails_for_any: Vec<String>,
    /// Each draw's name, none where it has none: empty unless [`named`](Self::named) named them.
    names: Vec<Option<String>>,
    /// Whether these are the values drawn, which draws' names can name: not a stateful test's
    /// steps, nor an input shown only as its choices.
    drawn: bool,
    /// Whether these are a stateful test's steps.
    steps: bool,
    /// What the pin line notes after it, if anything.
    pin_note: Option<String>,
    /// Whether the pin takes the draws as values of their own, `.example_abc(a, b, c)`,
    /// not as one tuple: a law's three (decision 172).
    spread: bool,
}

impl Shown {
    /// `value`, drawn from `several` draws when its domain is a tuple of them.
    pub(crate) fn of<T: SourceForm>(value: &T, several: bool) -> Self {
        let draws = if several {
            value.draws()
        } else {
            vec![value as &dyn SourceForm]
        };
        let shown = || draws.iter().map(|draw| draw.shown()).collect::<Vec<Form>>();
        let mut unnamed = Vec::new();
        value.unnamed(&mut unnamed);
        Self {
            kinds: draws.iter().map(|draw| draw.kind()).collect(),
            general: Vec::new(),
            raw: raw(shown),
            draws: shown(),
            source: value.pinned(),
            unnamed,
            fails_for_any: Vec::new(),
            names: Vec::new(),
            drawn: true,
            steps: false,
            pin_note: None,
            spread: false,
        }
    }

    /// `value` as `domain` writes it, its draws one after another when the domain is a tuple of
    /// them; its source is asked only while a pin line is written.
    pub(crate) fn written<T>(domain: &impl Writes<T>, value: &T) -> Self {
        let shown = || {
            if domain.several() {
                domain.each_shown(value)
            } else {
                vec![domain.shown(value)]
            }
        };
        let mut unnamed = Vec::new();
        domain.unnamed(value, &mut unnamed);
        Self {
            kinds: Vec::new(),
            general: Vec::new(),
            raw: raw(shown),
            draws: shown(),
            source: written::is_writing()
                .then(|| domain.source(value))
                .flatten(),
            unnamed,
            fails_for_any: Vec::new(),
            names: Vec::new(),
            drawn: true,
            steps: false,
            pin_note: None,
            spread: false,
        }
    }

    /// An input that couldn't be drawn again from its `choices`: shown as them, with no source.
    pub(crate) fn undrawn(choices: &str) -> Self {
        Self::described(format!("choices {choices}"))
    }

    /// An input shown as `text` alone, with no source.
    pub(crate) fn described(text: String) -> Self {
        Self {
            kinds: Vec::new(),
            general: Vec::new(),
            raw: vec![text.clone()],
            draws: vec![Form::text(text)],
            source: None,
            unnamed: Vec::new(),
            fails_for_any: Vec::new(),
            names: Vec::new(),
            drawn: false,
            steps: false,
            pin_note: None,
            spread: false,
        }
    }

    /// A stateful test's steps as its run took them: numbered, a line each, and pinned as the
    /// run that replays them (decision 32).
    pub(crate) fn steps(trace: &Trace) -> Self {
        Self::stepped(|| trace.text(), trace.source(), trace.note())
    }

    /// Steps shown as `text` writes them, pinned as `source` with `note` after the pin: one
    /// thread's, or the interleaving of several ([`crate::threads`]). The event's value is `text`
    /// written again with every whole number in decimal, as it is (decision 188).
    pub(crate) fn stepped(
        text: impl Fn() -> String,
        source: Option<Form>,
        note: Option<String>,
    ) -> Self {
        Self {
            raw: vec![whole::raw(&text)],
            source,
            steps: true,
            pin_note: note,
            ..Self::described(text())
        }
    }

    /// This, its draws named by `names`, one for each, where they're the values drawn and
    /// there's a name for each: never a stateful test's steps, whose names are their own
    /// (decision 105).
    pub(crate) fn named(self, names: &[Option<String>]) -> Self {
        if !self.drawn || names.len() != self.draws.len() {
            return self;
        }
        Self {
            names: names.to_vec(),
            ..self
        }
    }

    /// The name of the draw at `place`, if it has one.
    fn name(&self, place: usize) -> Option<&str> {
        self.names.get(place)?.as_deref()
    }

    /// This, naming the draws that fail whatever their value (decision 60).
    pub(crate) fn explained(self, fails_for_any: Vec<String>) -> Self {
        Self {
            fails_for_any,
            ..self
        }
    }

    /// This, each draw said as `general` says it where it says one: its parts that didn't matter
    /// left out (decision 192), or by an earlier draw (decision 193).
    pub(crate) fn generalised(self, general: Vec<Option<Form>>) -> Self {
        Self { general, ..self }
    }

    /// Each draw as the counterexample shows it, before the explain phase.
    pub(crate) fn forms(&self) -> &[Form] {
        &self.draws
    }

    /// Each draw as an event lists it, every whole number in decimal.
    pub(crate) fn raws(&self) -> &[String] {
        &self.raw
    }

    /// Each draw's type, where the value says it; empty where it doesn't.
    pub(crate) fn kinds(&self) -> &[&'static str] {
        &self.kinds
    }

    /// The draw at `place` as the counterexample shows it: as the explain phase says it, else its
    /// value.
    fn said(&self, place: usize) -> &Form {
        match self.general.get(place) {
            Some(Some(general)) => general,
            _ => &self.draws[place],
        }
    }

    /// The draws that fail whatever their value, by name: `value 2 of 3`, `the value`.
    pub(crate) fn fails_for_any(&self) -> &[String] {
        &self.fails_for_any
    }

    /// The draws one after another, `[0, 0], 7`, broken over lines when they pass `width`: then
    /// each draw takes a line of its own.
    pub(crate) fn text(&self, width: usize) -> String {
        let parts: Vec<String> = (0..self.draws.len())
            .map(|place| (place, self.said(place)))
            .map(|(place, draw)| match self.name(place) {
                Some(name) => Form::field(format!("{name} = "), draw.clone()).render(0, 0, width),
                None => draw.render(0, 0, width),
            })
            .collect();
        let flat = parts.join(", ");
        if flat.chars().count() <= width && !flat.contains('\n') {
            flat
        } else {
            parts.join(",\n")
        }
    }

    /// The pin line, `.example(vec![0_i32, 0_i32])`, broken over lines when it passes `width`;
    /// none when the input has no source form.
    pub(crate) fn pin(&self, width: usize) -> Option<String> {
        let source = self.commented(self.source.clone()?);
        let pin = if self.spread {
            source.reopened(".example_abc(")
        } else {
            Form::call(".example(", vec![source], ")")
        };
        Some(pin.render(0, 0, width))
    }

    /// `source`, each of several draws' values after a block comment naming it, `/* amount */
    /// 100_u32`, so a reader needn't count places; a draw with no name has none. One draw's
    /// value has none, as Java's has none (decision 31).
    fn commented(&self, source: Form) -> Form {
        if self.draws.len() < 2 {
            return source;
        }
        source.commented(|place| self.name(place).map(|name| format!("/* {name} */ ")))
    }

    /// Each draw as the event lists it, with its name where it has one (E8).
    /// Each number in decimal, as it is, `4294967295` where the counterexample says `u32::MAX`, for
    /// a program to read (decision 188).
    pub(crate) fn values(&self) -> Vec<Drawn> {
        self.raw
            .iter()
            .enumerate()
            .map(|(place, text)| Drawn {
                name: self.name(place).map(String::from),
                text: text.clone(),
            })
            .collect()
    }

    /// The comment naming the fields of each type whose source doesn't, `Point(i64, i64)`.
    fn note(&self) -> String {
        self.unnamed.join(", ")
    }
}

/// Each of the draws `shown` gives on one line, every whole number in decimal, as it is
/// (decision 188): shown again, as a map's keys are flattened as they're shown.
fn raw(shown: impl FnOnce() -> Vec<Form>) -> Vec<String> {
    whole::raw(|| shown().iter().map(Form::flat).collect())
}

/// A failure's report: its header, what it says under it, its `!` warnings, the check's own
/// message, which goes first, and what `classify` counted, which goes last.
pub(crate) struct Report<'a> {
    pub header: String,
    pub said: Said<'a>,
    pub warnings: Vec<String>,
    pub message: &'a str,
    /// The `classify` table after a blank line, or nothing when no try was labelled.
    pub statistics: String,
}

impl Report<'_> {
    /// The block under the check's message, `saved` naming the event's file when it was written,
    /// then the statistics.
    pub(crate) fn block(&self, saved: Option<&Path>, width: usize) -> String {
        let facts = self.said.facts(saved, width);
        let warnings: Vec<&str> = self.warnings.iter().map(String::as_str).collect();
        let block = block(&self.header, &facts, &warnings, width);
        format!("{block}{}", self.statistics)
    }
}

/// What a failure says under its header.
pub(crate) struct Said<'a> {
    pub shown: &'a Shown,
    /// Whether shrinking made the input smaller.
    pub shrunk: bool,
    /// The seed the pin line falls back to when the input has no source form; none for a pinned
    /// example, which has no pin line.
    pub seed: Option<u64>,
    /// Whether it's a replay token's input, which no seed drew, so only its own source pins it.
    pub replayed: bool,
    pub at: Option<&'a Place>,
    /// The rerun line, where the test's command is known and the chain doesn't fix the seed.
    pub rerun: Option<String>,
    /// The line that runs the input alone, from its replay token, where it's printed.
    pub replay: Option<String>,
    /// The tz database's version, when the input drew a value in a region zone (decision 91).
    pub tzdb: Option<&'static str>,
}

impl Said<'_> {
    /// The facts, `saved` naming the event's file when it was written, each value broken to fit
    /// four spaces in from `width`, as it is when the facts stack. A value that doesn't stack them
    /// is far narrower than that, so it stays flat.
    pub(crate) fn facts(&self, saved: Option<&Path>, width: usize) -> Vec<Fact> {
        let width = width - 4;
        let key = match (self.shown.steps, self.shrunk) {
            (false, true) => "shrunk counterexample",
            (false, false) => "counterexample",
            (true, true) => "shrunk steps",
            (true, false) => "steps",
        };
        let mut facts = vec![Fact {
            note: self.shown.note(),
            ..Fact::new(key, self.shown.text(width))
        }];
        if !self.shown.fails_for_any.is_empty() {
            facts.push(Fact::new(
                FAILS_FOR_ANY,
                self.shown.fails_for_any.join(", "),
            ));
        }
        if let Some(tzdb) = self.tzdb {
            facts.push(Fact::new(TZDB, tzdb.to_string()));
        }
        facts.extend(self.pin(width));
        if let Some(at) = self.at {
            facts.push(Fact::new("failed at", at.to_string()));
        }
        if let Some(replay) = &self.replay {
            facts.push(Fact::new("replay", replay.clone()));
        }
        if let Some(rerun) = &self.rerun {
            facts.push(Fact::new("rerun", rerun.clone()));
        }
        if let Some(saved) = saved {
            facts.push(Fact::new("saved", saved.display().to_string()));
        }
        facts
    }

    /// The pin line's fact: the pin, noting where typed pins come from for steps named by their
    /// names; or the seed when there's no source form. None for a pinned example, nor where neither
    /// a seed nor a source gives the input.
    fn pin(&self, width: usize) -> Option<Fact> {
        if self.seed.is_none() && !self.replayed {
            return None;
        }
        let Some(pin) = self.shown.pin(width) else {
            let seed = self.seed?;
            let pin = format!(".seed({seed:#x})  // no source form for this input");
            return Some(Fact::new("pin it", pin));
        };
        Some(Fact {
            note: self.shown.pin_note.clone().unwrap_or_default(),
            ..Fact::new("pin it", pin)
        })
    }
}

/// The width a line may reach before the block stacks: `COLUMNS`, at least 40, else 100.
pub(crate) fn width(columns: Option<&str>) -> usize {
    columns
        .and_then(|columns| columns.trim().parse::<usize>().ok())
        .map_or(WIDTH_BY_DEFAULT, |columns| columns.max(NARROWEST))
}

/// The header of a failure on an input the run found: after how many tries, from which seed; or
/// that it failed once and then passed; or that it was the counterexample the last run saved, or a
/// replay token's, which no seed drew.
pub(crate) fn header(name: &str, found: &Found) -> String {
    let seed = found.seed;
    if found.replayed {
        format!("{name} failed on the replayed input")
    } else if found.flaky && found.saved {
        format!(
            "{name} failed on its saved counterexample, then passed when it ran again (seed \
             {seed:#x})"
        )
    } else if found.flaky {
        format!(
            "{name} failed on try {}, then passed when that input ran again (seed {seed:#x})",
            crate::run::grouped(found.tries)
        )
    } else if found.saved {
        format!("{name} failed on its saved counterexample (seed {seed:#x})")
    } else if found.searched {
        let tries = counted(found.tries, "try", "tries");
        format!("{name} failed after {tries} of a search (seed {seed:#x})")
    } else {
        let tries = counted(found.tries, "try", "tries");
        format!("{name} failed after {tries} (seed {seed:#x})")
    }
}

/// The `!` lines a failure ends with: a flaky input, and a counterexample saved under another tz
/// database than the one it's replayed under (decision 91); then `unnamed`, the line saying how to
/// name a draw with no name, if there is one (decision 187).
pub(crate) fn warnings(found: &Found, unnamed: Option<String>) -> Vec<String> {
    let mut warnings = Vec::new();
    if found.flaky {
        warnings.push(FLAKY.to_string());
    }
    let saved = found.saved_under.as_deref();
    if let Some((saved, now)) = saved.zip(tzdb()).filter(|(saved, now)| saved != now) {
        warnings.push(if found.replayed {
            other_tzdb_of_token(saved, now)
        } else {
            other_tzdb(saved, now)
        });
    }
    warnings.extend(unnamed);
    warnings
}

/// The warning when a counterexample saved under the tz database `saved` fails again under `now`:
/// a zone's rules, and so the value its choices draw, may differ.
fn other_tzdb(saved: &str, now: &str) -> String {
    format!(
        "saved under tzdb {saved}, replayed under {now}: a zone's rules may have changed, and with \
         them the value its choices draw"
    )
}

/// [`other_tzdb`], for the input of a replay token made under the tz database `made`.
pub(crate) fn other_tzdb_of_token(made: &str, now: &str) -> String {
    format!(
        "the token was made under tzdb {made} and replayed under {now}: a zone's rules may have \
         changed, and with them the value its choices draw"
    )
}

/// The version of the tz database a region zone's rules come from: the `zones` feature's bundled
/// copy, and none without it, where no region zone is drawn.
#[cfg(feature = "zones")]
pub(crate) fn tzdb() -> Option<&'static str> {
    Some(crate::zones::tzdb())
}

/// The version of the tz database a region zone's rules come from: none without the `zones`
/// feature, where no region zone is drawn.
#[cfg(not(feature = "zones"))]
pub(crate) fn tzdb() -> Option<&'static str> {
    None
}

/// Whether every fact goes key on one line, value below: when a value spans lines, or a line other
/// than one for copying would pass the width.
fn stacks(facts: &[Fact], width: usize) -> bool {
    let key = longest_key(facts);
    facts.iter().any(|fact| {
        fact.value.contains('\n')
            || (!COPIED.contains(&fact.key) && 2 + key + 2 + fact.value.chars().count() > width)
    })
}

fn longest_key(facts: &[Fact]) -> usize {
    facts.iter().map(|fact| fact.key.len()).max().unwrap_or(0)
}

/// The header, the facts, then any `!` warnings, which take no part in the alignment.
pub(crate) fn block(header: &str, facts: &[Fact], warnings: &[&str], width: usize) -> String {
    let key = longest_key(facts);
    let stacked = stacks(facts, width);
    let mut out = header.to_string();
    for fact in facts {
        out.push('\n');
        if stacked {
            out.push_str(&format!("  {}:", fact.key));
            for line in fact.value.lines() {
                out.push_str(&format!("\n    {line}"));
            }
            if !fact.note.is_empty() {
                out.push_str(&format!("\n    // {}", fact.note));
            }
        } else {
            let pad = " ".repeat(key - fact.key.len());
            out.push_str(&format!("  {pad}{}: {}", fact.key, fact.value));
            if !fact.note.is_empty() {
                out.push_str(&format!("  // {}", fact.note));
            }
        }
    }
    for warning in warnings {
        out.push_str(&format!("\n  ! {}", warning.replace('\n', "\n    ")));
    }
    out
}

#[cfg(test)]
mod tests;
