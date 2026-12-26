//! `run`'s summary, in mutastic's shape: each property that passed, a line each; a card for each
//! that failed, with proptastic's own report as the library printed it; the `Next:` line, the
//! command that runs the first failure again; then the facts, aligned on their names. It's made
//! from the events the run wrote alone, never from the build's output.

use std::collections::BTreeMap;

use proptastic_files::events::{Failed, Inconclusive, Passed};
use tastic_output::{glyphs, paint};

use crate::overridden::Overridden;

/// What a run found, from the events it wrote: each property by the manifest's id.
#[derive(Debug, Default)]
pub struct Report {
    pub passed: Vec<(String, Passed)>,
    pub failed: Vec<(String, Failed)>,
    /// Those that failed though no input broke their check, so with no counterexample (decision
    /// 218).
    pub inconclusive: Vec<(String, Inconclusive)>,
    /// The properties chosen that wrote no event.
    pub missing: Vec<String>,
    /// Those of them whose test binary the build didn't make, which a warning names, so they're
    /// not said to be gone or renamed (decision 125).
    pub unmade: Vec<String>,
    /// Those of them that started and ended before their tries did, so they're not said to be
    /// gone or renamed either.
    pub ended: Vec<String>,
    /// Whether the build failed and no property did, so a property that didn't run may be there
    /// all the same.
    pub build_failed: bool,
    /// On a first run, how many properties the manifests have now.
    pub registered: Option<usize>,
    /// The build's command, as the person would type it.
    pub ran: String,
    /// What the person should know of the run beyond its properties: what the build didn't run.
    pub warnings: Vec<String>,
    /// The settings asked for that the build, or a chain, beat.
    pub overridden: Vec<Overridden>,
    /// The project's directory, its edition (`java`, `rust`), the host's name (`gradle`, `maven`,
    /// `cargo`) and the properties chosen, for `run-started`.
    pub project: String,
    pub edition: &'static str,
    pub host: String,
    pub chosen: Vec<String>,
    /// Whether `--only`, `--at` or `--skip` chose the properties, so the build's filter selected
    /// each by its id, where a bare run runs every one the manifests have.
    pub named: bool,
    /// How long the run took.
    pub duration_ms: u64,
    /// The run's events, each line as the library wrote it.
    pub lines: Vec<String>,
    /// The properties a later run registered, by the manifest's ids: added since the manifest
    /// was written, in a class run whole as its source changed.
    pub added: Vec<String>,
    /// When the CLI started the build, as the events write a moment.
    pub started: String,
    /// Each property's event this run, as the library wrote it, by the manifest's id.
    pub events: std::collections::BTreeMap<String, String>,
    /// The reports asked for, proptastic's directory of the project they go in by default, and
    /// the files written, as typed from where the CLI runs (decision 76).
    pub asked_reports: Vec<crate::reports::Asked>,
    pub files: std::path::PathBuf,
    pub reports: Vec<String>,
    /// What `fuzz` searched, for the report's `fuzz`; `None` on `run`.
    pub fuzz: Option<serde_json::Value>,
    /// The host `--host` chose, which each command that runs a property again names, so it runs
    /// on that host and not the one the build files would choose.
    pub typed_host: Option<String>,
}

impl Report {
    /// How many properties failed, with a counterexample or without.
    pub fn failures(&self) -> usize {
        self.failed.len() + self.inconclusive.len()
    }

    /// What each failure printed, one after another, for a token none of them holds.
    pub fn printed(&self) -> String {
        let failed = self.failed.iter().map(|(_, failed)| &failed.rendered);
        let inconclusive = self.inconclusive.iter().map(|(_, ended)| &ended.rendered);
        failed.chain(inconclusive).map(String::as_str).collect()
    }

    /// The properties chosen that wrote no event though their test binary was made, and never
    /// started: gone, or renamed.
    pub fn gone(&self) -> Vec<String> {
        self.missing
            .iter()
            .filter(|id| !self.unmade.contains(id) && !self.ended.contains(id))
            .cloned()
            .collect()
    }

    /// The command that runs the one property `id`: `proptastic run --only='<id>'`, with the
    /// host `--host` chose.
    pub fn only(&self, id: &str) -> String {
        format!(
            "{CLI_RUN}{} --only={}",
            self.host_option(),
            proptastic_hosts::quoted(id)
        )
    }

    /// ` --host=<host>`, where `--host` chose it; else nothing.
    fn host_option(&self) -> String {
        self.typed_host
            .as_deref()
            .map(|host| format!(" --host={host}"))
            .unwrap_or_default()
    }

    /// Each failure's rerun line, where `--host` chose the host, given it, so the line runs as
    /// printed: the library writes the CLI's line without it, as it can't tell which host ran
    /// it. It's given in the failure, in its rendered report and in its event's line as the
    /// library wrote it, which the agent and jsonl formats and the reports print. Another
    /// command's line, a plugin's or cargo's, is left as it is.
    pub fn hosted(&mut self) {
        let option = self.host_option();
        if option.is_empty() {
            return;
        }
        let failed = self
            .failed
            .iter_mut()
            .map(|(id, failed)| (id, &mut failed.rerun, &mut failed.rendered));
        let inconclusive = self
            .inconclusive
            .iter_mut()
            .map(|(id, ended)| (id, &mut ended.rerun, &mut ended.rendered));
        for (id, rerun, rendered) in failed.chain(inconclusive) {
            let Some(was) = rerun.clone() else {
                continue;
            };
            let Some(rest) = was
                .strip_prefix(CLI_RUN)
                .filter(|rest| rest.starts_with(' '))
            else {
                continue;
            };
            let now = format!("{CLI_RUN}{option}{rest}");
            *rendered = rendered.replace(&was, &now);
            *rerun = Some(now.clone());
            let Some(line) = self.events.get_mut(id) else {
                continue;
            };
            let edited = line.replace(&in_json(&was), &in_json(&now));
            for kept in self.lines.iter_mut().filter(|kept| **kept == *line) {
                kept.clone_from(&edited);
            }
            *line = edited;
        }
    }
}

/// `text` as a JSON string has it, escaped, without its quotes.
fn in_json(text: &str) -> String {
    let quoted = serde_json::Value::from(text).to_string();
    quoted[1..quoted.len() - 1].to_string()
}

/// How the CLI's rerun line begins, as the library writes it under `PROPTASTIC_COMMANDS`.
const CLI_RUN: &str = "proptastic run";

/// How the summary is written: in colour or not, concise, without a line for each pass, and with
/// what `Classify` counted, as `--statistics` asks.
#[derive(Debug, Clone, Copy, Default)]
pub struct Style {
    pub color: bool,
    pub concise: bool,
    pub statistics: bool,
}

/// How wide a section's rule is drawn, its name included.
const RULE: usize = 72;

/// The summary of `report`, as `style` says.
pub fn render(report: &Report, style: Style) -> String {
    let mut out = String::new();
    if !style.concise && !report.passed.is_empty() {
        out.push_str(&passes(report, style));
        out.push('\n');
    }
    if style.statistics {
        out.push_str(&classified(report));
    }
    if report.failures() > 0 {
        let name = " Failed ";
        let rule = glyphs::RULE.repeat(RULE - name.chars().count());
        out.push_str(&format!("{name}{rule}\n\n"));
        for (id, failed) in &report.failed {
            out.push_str(&card(report, id, failed, style));
            out.push('\n');
        }
        for (_, ended) in &report.inconclusive {
            out.push_str(&ended_card(ended, style));
            out.push('\n');
        }
        let failed = report.failed.first().map(|(id, it)| (id, &it.rerun));
        let ended = report.inconclusive.first().map(|(id, it)| (id, &it.rerun));
        let next = failed
            .or(ended)
            .map(|(id, line)| line.clone().unwrap_or_else(|| report.only(id)));
        if let Some(next) = next {
            out.push_str(&format!(
                " {} {next}\n\n",
                paint::paint(style.color, paint::BLUE, "Next:")
            ));
        }
    }
    out.push_str(&facts(report, style));
    for overridden in &report.overridden {
        out.push_str(&format!("\n ! {}\n", overridden.said()));
    }
    for warning in &report.warnings {
        out.push_str(&format!("\n ! {warning}\n"));
    }
    for incomplete in crate::incomplete::said(report) {
        out.push_str(&format!("\n ! {incomplete}\n"));
    }
    if !report.ended.is_empty() {
        out.push_str(&format!("\n ! {}\n", ended(&report.ended)));
    }
    if let Some(unrun) = unrun(report) {
        out.push_str(&format!("\n ! {unrun}\n"));
    }
    if !report.added.is_empty() {
        out.push_str(&format!("\n{}\n", added(&report.added)));
    }
    if let Some(count) = report.registered.filter(|count| *count > 0) {
        let noun = if count == 1 { "property" } else { "properties" };
        out.push_str(&format!(
            "\nregistered {} {noun}; later runs run only those\n",
            thousands(count as u64)
        ));
    }
    out
}

/// What's said of the properties chosen that never started, where there's anything to say: a build
/// that failed may not have reached them, and where nothing ran at all its own words say so.
fn unrun(report: &Report) -> Option<String> {
    let gone = report.gone();
    if gone.is_empty() {
        return None;
    }
    if !report.build_failed {
        return Some(missing(&gone, report.named));
    }
    let any_ran = !report.passed.is_empty() || !report.ended.is_empty();
    any_ran.then(|| {
        let listed = crate::select::listed(gone.iter().map(String::as_str));
        format!("didn't run, as the build failed: {listed}.")
    })
}

/// A line for each pass: its name, its tries, the seed and the labels it couldn't tell.
fn passes(report: &Report, style: Style) -> String {
    let width = report
        .passed
        .iter()
        .map(|(_, passed)| passed.stamp.property.chars().count())
        .max()
        .unwrap_or(0);
    let mut out = String::new();
    for (_, passed) in &report.passed {
        let name = &passed.stamp.property;
        let pad = " ".repeat(width - name.chars().count());
        let mut said = vec![count(passed.tries, "try", "tries")];
        if passed.discarded > 0 {
            said.push(format!("{} discarded", thousands(passed.discarded)));
        }
        said.push(format!("seed {}", passed.seed));
        said.extend(crate::incomplete::on_the_pass(passed));
        out.push_str(&format!(
            " {} {name}{pad}  {}\n",
            paint::paint(style.color, paint::GREEN, glyphs::PASS),
            said.join(" · ")
        ));
    }
    out
}

/// What `Classify` counted for each property, from its event, pass or fail: a section, as the
/// test's own output, where the library prints it, is hidden on a pass by most hosts. Nothing
/// where no property counted anything.
fn classified(report: &Report) -> String {
    let counted: Vec<(&str, &BTreeMap<String, u64>, u64)> = report
        .passed
        .iter()
        .map(|(_, passed)| {
            (
                passed.stamp.property.as_str(),
                &passed.statistics,
                passed.tries,
            )
        })
        .chain(report.failed.iter().filter_map(|(_, failed)| {
            let statistics = failed.statistics.as_ref()?;
            Some((
                failed.stamp.property.as_str(),
                statistics,
                failed.tries.unwrap_or(0),
            ))
        }))
        .filter(|(_, statistics, _)| !statistics.is_empty())
        .collect();
    if counted.is_empty() {
        return String::new();
    }
    let width = counted
        .iter()
        .map(|(name, _, _)| name.chars().count())
        .max()
        .unwrap_or(0);
    let name = " Classified ";
    let mut out = format!(
        "{name}{}\n\n",
        glyphs::RULE.repeat(RULE - name.chars().count())
    );
    for (property, statistics, tries) in counted {
        let pad = " ".repeat(width - property.chars().count());
        let cases: Vec<String> = statistics
            .iter()
            .map(|(label, count)| {
                format!(
                    "{label} {} ({})",
                    thousands(*count),
                    crate::explain::share(*count, tries)
                )
            })
            .collect();
        out.push_str(&format!("  {property}{pad}  {}\n", cases.join(" · ")));
    }
    out.push('\n');
    out
}

/// A failure's card: what failed and how, the check's own message, then proptastic's report.
fn card(report: &Report, id: &str, failed: &Failed, style: Style) -> String {
    let what = match (&failed.id, failed.example) {
        (_, Some(example)) => format!("example {example} failed"),
        (Some(counterexample), None) => {
            format!(
                "counterexample {}",
                paint::paint(style.color, paint::CYAN, counterexample)
            )
        }
        (None, None) => "failed".to_string(),
    };
    let flaky = if failed.flaky {
        " · flaky: it passed when run again"
    } else {
        ""
    };
    let mut out = format!(
        "  {} {}  {what}{flaky}\n",
        paint::paint(style.color, paint::RED, glyphs::FAIL),
        paint::paint(style.color, paint::BOLD, &failed.stamp.property)
    );
    if let Some(assertion) = failed.assertion.as_deref().filter(|said| !said.is_empty()) {
        out.push_str(&indented(assertion));
        out.push('\n');
    }
    if !failed.rendered.is_empty() {
        out.push_str(&indented(&failed.rendered));
    } else {
        out.push_str(&format!("    rerun: {}\n", rerun(report, id, failed)));
    }
    out
}

/// How a property failed when no input broke its check.
pub const NO_COUNTEREXAMPLE: &str = "failed with no counterexample";

/// The rerun line of a failure with no counterexample, where its message doesn't have it already.
pub(crate) fn rerun_unsaid(ended: &Inconclusive) -> Option<&str> {
    let line = ended.rerun.as_deref()?;
    (!ended.rendered.contains(line)).then_some(line)
}

/// The card of a failure with no counterexample: what failed, its whole message, and its rerun line
/// where the message has none, as one that gave up doesn't.
fn ended_card(ended: &Inconclusive, style: Style) -> String {
    let rerun =
        rerun_unsaid(ended).map_or_else(String::new, |line| format!("\n    rerun: {line}\n"));
    format!(
        "  {} {}  {NO_COUNTEREXAMPLE}\n{}{rerun}",
        paint::paint(style.color, paint::RED, glyphs::FAIL),
        paint::paint(style.color, paint::BOLD, &ended.stamp.property),
        indented(&ended.rendered)
    )
}

/// The command that runs `failed` again: its own `rerun:` line, which the library writes in the
/// CLI's words; else by its id alone, as a chain that fixes its seed has none.
fn rerun(report: &Report, id: &str, failed: &Failed) -> String {
    failed.rerun.clone().unwrap_or_else(|| report.only(id))
}

/// The facts, their names aligned on the right: the properties counted, and the build's command.
fn facts(report: &Report, style: Style) -> String {
    let mut counts = Vec::new();
    if !report.passed.is_empty() {
        let glyph = paint::paint(style.color, paint::GREEN, glyphs::PASS);
        counts.push(format!(
            "{glyph} {} passed",
            thousands(report.passed.len() as u64)
        ));
    }
    if report.failures() > 0 {
        let glyph = paint::paint(style.color, paint::RED, glyphs::FAIL);
        counts.push(format!(
            "{glyph} {} failed",
            thousands(report.failures() as u64)
        ));
    }
    let total = report.passed.len() + report.failures();
    let properties = if counts.is_empty() {
        "none ran".to_string()
    } else {
        format!("{} ({})", counts.join(" · "), thousands(total as u64))
    };
    let mut facts = vec![("Properties", properties), ("Ran", report.ran.clone())];
    if !report.reports.is_empty() {
        facts.push(("Reports", report.reports.join(" · ")));
    }
    let width = facts.iter().map(|(name, _)| name.len()).max().unwrap_or(0);
    facts
        .iter()
        .map(|(name, value)| format!(" {name:>width$}  {value}\n"))
        .collect()
}

/// The properties that started and wrote no event: their own failure, which only the build's
/// output has, says why.
pub fn ended(ids: &[String]) -> String {
    let it = if ids.len() == 1 { "it" } else { "each" };
    format!(
        "{} gave no result: {it} started, but failed a health check, gave up or was stopped \
         before its tries were done. The build's output says which.",
        crate::select::listed(ids.iter().map(String::as_str)),
    )
}

/// The properties chosen that wrote no event, though the build passed. When `--only` or `--at`
/// named them, `named`, the test runner's filter selected no test for them though the manifest
/// has them, so the filter is the first suspect; else they're gone, or renamed.
pub fn missing(ids: &[String], named: bool) -> String {
    let listed = crate::select::listed(ids.iter().map(String::as_str));
    let one = ids.len() == 1;
    let it = if one { "it" } else { "them" };
    if named {
        return format!(
            "didn't run: {listed}. The test runner selected no test for {it}, though the manifest \
             has {it}, {}",
            unselected(one)
        );
    }
    format!(
        "didn't run: {listed}. The manifest has {it}, but the build ran no test by {}: if {} gone \
         or renamed, delete the manifest, properties.json, and run again to register the \
         properties afresh.",
        if one { "that name" } else { "those names" },
        if one { "it's" } else { "they're" },
    )
}

/// What's said of the properties `--only` or `--at` named, `one` or more, that the test runner
/// selected no test for, though the manifest has them: the filter proptastic made from their
/// ids is the first suspect, and deleting the manifest the advice only if they're gone or renamed.
pub fn unselected(one: bool) -> String {
    let (its, filter, ids, names, tests, gone) = if one {
        ("its", "filter", "id", "names", "test", "it's")
    } else {
        ("their", "filters", "ids", "name", "tests", "they're")
    };
    format!(
        "so the {filter} proptastic made from {its} {ids} {names} {its} {tests} otherwise than \
         the runner does. If {gone} gone or renamed instead, delete the manifest, \
         properties.json, and run again to register the properties afresh."
    )
}

/// The properties chosen, each an id and its test binary's, that didn't run as the build made no
/// binary by that name, and the binaries it made, `built` (decision 125).
pub fn unmade(properties: &[(String, String)], built: &[String]) -> String {
    let mut binaries: Vec<&str> = Vec::new();
    for (_, binary) in properties {
        if !binaries.contains(&binary.as_str()) {
            binaries.push(binary);
        }
    }
    let ids = crate::select::listed(properties.iter().map(|(id, _)| id.as_str()));
    let its = if properties.len() == 1 {
        "its"
    } else {
        "their"
    };
    let (binary, names) = if binaries.len() == 1 {
        ("binary", "that name")
    } else {
        ("binaries", "those names")
    };
    let named = crate::select::listed(binaries.into_iter());
    let made = if built.is_empty() {
        "and the build made no test binary".to_string()
    } else {
        format!(
            "and the build made none by {names}, only {}",
            crate::select::listed(built.iter().map(String::as_str))
        )
    };
    format!("{ids} didn't run: the manifest names {its} test {binary} {named}, {made}.")
}

/// The properties a later run registered: `registered 1 new property: SortTest#sorts()`.
pub fn added(ids: &[String]) -> String {
    let noun = if ids.len() == 1 {
        "property"
    } else {
        "properties"
    };
    format!(
        "registered {} new {noun}: {}",
        thousands(ids.len() as u64),
        ids.join(", ")
    )
}

/// `n` and its noun, `1 try`, `100 tries`.
pub(crate) fn count(n: u64, one: &str, many: &str) -> String {
    format!("{} {}", thousands(n), if n == 1 { one } else { many })
}

/// `n` with its thousands separated, `1,000`, as every count in output is (decision 72).
pub fn thousands(n: impl Into<u64>) -> String {
    grouped(&n.into().to_string())
}

/// `digits` with its thousands separated: a number too long for a `u64` among them.
pub(crate) fn grouped(digits: &str) -> String {
    let mut out = String::new();
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// `text`, each line set in by four spaces.
fn indented(text: &str) -> String {
    text.lines()
        .map(|line| {
            if line.is_empty() {
                "\n".to_string()
            } else {
                format!("    {line}\n")
            }
        })
        .collect()
}

#[cfg(test)]
mod tests;
