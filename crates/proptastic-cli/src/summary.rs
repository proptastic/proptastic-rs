//! `run`'s summary, in mutastic's shape: each property that passed, a line each; a card for each
//! that failed, with proptastic's own report as the library printed it; the `Next:` line, the
//! command that runs the first failure again; then the facts, aligned on their names. It's made
//! from the events the run wrote alone, never from the build's output.

use proptastic_files::events::{Failed, Passed};
use tastic_output::{glyphs, paint};

/// What a run found, from the events it wrote: each property by the manifest's id.
#[derive(Debug, Default)]
pub struct Report {
    pub passed: Vec<(String, Passed)>,
    pub failed: Vec<(String, Failed)>,
    /// The properties chosen that wrote no event.
    pub missing: Vec<String>,
    /// On a first run, how many properties the manifests have now.
    pub registered: Option<usize>,
    /// The build's command, as the person would type it.
    pub ran: String,
    /// What the person should know of the run beyond its properties: what the build didn't run.
    pub warnings: Vec<String>,
}

/// How the summary is written: in colour or not, and concise, without a line for each pass.
#[derive(Debug, Clone, Copy, Default)]
pub struct Style {
    pub color: bool,
    pub concise: bool,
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
    if !report.failed.is_empty() {
        let name = " Failed ";
        let rule = glyphs::RULE.repeat(RULE - name.chars().count());
        out.push_str(&format!("{name}{rule}\n\n"));
        for (id, failed) in &report.failed {
            out.push_str(&card(id, failed, style));
            out.push('\n');
        }
        let next = report.failed.first().map(|(id, failed)| rerun(id, failed));
        if let Some(next) = next {
            out.push_str(&format!(
                " {} {next}\n\n",
                paint::paint(style.color, paint::BLUE, "Next:")
            ));
        }
    }
    out.push_str(&facts(report, style));
    for warning in &report.warnings {
        out.push_str(&format!("\n ! {warning}\n"));
    }
    if !report.missing.is_empty() {
        out.push_str(&format!("\n{}\n", missing(&report.missing)));
    }
    if let Some(count) = report.registered.filter(|count| *count > 0) {
        let noun = if count == 1 { "property" } else { "properties" };
        out.push_str(&format!(
            "\nregistered {count} {noun}; later runs run only those\n"
        ));
    }
    out
}

/// A line for each pass: its name, its tries and the seed.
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
            said.push(format!("{} discarded", passed.discarded));
        }
        said.push(format!("seed {}", passed.seed));
        out.push_str(&format!(
            " {} {name}{pad}  {}\n",
            paint::paint(style.color, paint::GREEN, glyphs::PASS),
            said.join(" · ")
        ));
    }
    out
}

/// A failure's card: what failed and how, the check's own message, then proptastic's report.
fn card(id: &str, failed: &Failed, style: Style) -> String {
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
        out.push_str(&format!("    rerun: {}\n", rerun(id, failed)));
    }
    out
}

/// The command that runs `failed` again: its own `rerun:` line, which the library writes in the
/// CLI's words; else by its id alone, as a chain that fixes its seed has none.
fn rerun(id: &str, failed: &Failed) -> String {
    failed
        .rerun
        .clone()
        .unwrap_or_else(|| format!("proptastic run --only={}", proptastic_hosts::quoted(id)))
}

/// The facts, their names aligned on the right: the properties counted, and the build's command.
fn facts(report: &Report, style: Style) -> String {
    let mut counts = Vec::new();
    if !report.passed.is_empty() {
        let glyph = paint::paint(style.color, paint::GREEN, glyphs::PASS);
        counts.push(format!("{glyph} {} passed", report.passed.len()));
    }
    if !report.failed.is_empty() {
        let glyph = paint::paint(style.color, paint::RED, glyphs::FAIL);
        counts.push(format!("{glyph} {} failed", report.failed.len()));
    }
    let total = report.passed.len() + report.failed.len();
    let properties = if counts.is_empty() {
        "none ran".to_string()
    } else {
        format!("{} ({total})", counts.join(" · "))
    };
    let facts = [("Properties", properties), ("Ran", report.ran.clone())];
    let width = facts.iter().map(|(name, _)| name.len()).max().unwrap_or(0);
    facts
        .iter()
        .map(|(name, value)| format!(" {name:>width$}  {value}\n"))
        .collect()
}

/// The properties chosen that wrote no event, though the build passed: gone, or renamed.
fn missing(ids: &[String]) -> String {
    let noun = if ids.len() == 1 {
        "property"
    } else {
        "properties"
    };
    format!(
        " ! {} {noun} in the manifest didn't run: {}. If one is gone or renamed, delete the \
         manifest, properties.json, and run again to register the properties afresh.",
        ids.len(),
        ids.join(", ")
    )
}

/// `n` and its noun, `1 try`, `100 tries`.
fn count(n: u64, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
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
