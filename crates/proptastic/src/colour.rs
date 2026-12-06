//! Colour where a person reads a terminal, and nothing for anyone else (decision 22; the `colour`
//! binding, E5). proptastic writes its lines plain, then paints the shapes it knows: colour is only
//! ever added, so stripping it gives back the plain text byte for byte, and mutastic and an agent,
//! which read plain text, lose nothing. The palette and its roles are mutastic's, as Java's are:
//! red only on the word that says something failed, bold on the test's name and the input, cyan on
//! what to copy, dim on labels and comments, green on what passed, amber on a `!` warning.
//!
//! `PROPTASTIC_COLOR` chooses: `always`, `never`, or `auto`, the default. `auto` is plain when
//! `NO_COLOR` is set, `TERM` is `dumb`, or an agent (`PROPTASTIC_AGENT`) or a mutant's run
//! (`PROPTASTIC_MUTANT`) is reading; else `FORCE_COLOR` decides when it's set, colouring unless it
//! says `0` or `false`; else `CLICOLOR_FORCE` or `CARGO_TERM_COLOR=always`, as Rust tools expect,
//! colours; else it colours when the test's own stdout is a terminal. libtest captures a test's
//! output in the process, so the terminal is still seen and a failure replayed on it is coloured;
//! nextest pipes it, so it stays plain there (RS1).

use crate::settings::Color;

mod shapes;

/// What failed: only the word that says so.
const RED: &str = "1;31";

/// What passed.
const GREEN: &str = "32";

/// A warning.
const AMBER: &str = "33";

/// What to copy: the seed, the pin line, the rerun command.
const CYAN: &str = "36";

/// The test's name and the input.
const BOLD: &str = "1";

/// A label, or a comment.
const DIM: &str = "2";

/// Whether proptastic's lines are painted, as `choice`, `PROPTASTIC_COLOR`, says: for `auto`, as
/// the variables `variable` reads say, `reading` being whether an agent or mutastic reads the
/// output, and `terminal` whether the test's stdout is a terminal.
pub(crate) fn on(
    choice: Color,
    variable: &dyn Fn(&str) -> Option<String>,
    reading: bool,
    terminal: bool,
) -> bool {
    match choice {
        Color::Always => true,
        Color::Never => false,
        Color::Auto => auto(variable, reading, terminal),
    }
}

/// `auto`'s choice, as the module's notes say it's made.
fn auto(variable: &dyn Fn(&str) -> Option<String>, reading: bool, terminal: bool) -> bool {
    let set = |name: &str| variable(name).filter(|value| !value.is_empty());
    if reading || set("NO_COLOR").is_some() || set("TERM").as_deref() == Some("dumb") {
        return false;
    }
    if let Some(force) = set("FORCE_COLOR") {
        return force != "0" && !force.eq_ignore_ascii_case("false");
    }
    let clicolor = set("CLICOLOR_FORCE").is_some_and(|value| value != "0");
    clicolor || set("CARGO_TERM_COLOR").as_deref() == Some("always") || terminal
}

/// `text` painted when `colours`, else as it is.
pub(crate) fn painted_if(colours: bool, text: String) -> String {
    if colours { painted(&text) } else { text }
}

/// `text` with each shape proptastic prints painted; a line of no shape it knows, such as the
/// check's own message, as it is.
pub(crate) fn painted(text: &str) -> String {
    let mut painter = Painter::default();
    let lines: Vec<String> = text.split('\n').map(|line| painter.line(line)).collect();
    lines.join("\n")
}

/// `text` without its colour: what a reader without it sees.
#[cfg(test)]
pub(crate) fn stripped(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find("\u{1b}[") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let end = after.find('m').map_or(after.len(), |end| end + 1);
        rest = &after[end..];
    }
    out.push_str(rest);
    out
}

/// The painter's place in a block: the fact whose stacked value lines follow, or a `!` warning
/// whose lines go on four spaces in.
#[derive(Default)]
struct Painter {
    key: Option<&'static str>,
    warning: bool,
}

impl Painter {
    /// One line, painted as its shape and the lines before it say.
    fn line(&mut self, line: &str) -> String {
        if let Some((indent, key, value)) = shapes::fact(line) {
            *self = Self {
                key: Some(key),
                warning: false,
            };
            return format!(
                "{indent}{}{}",
                code(DIM, &format!("{key}:")),
                value_of(key, value)
            );
        }
        let continued = line.starts_with("    ");
        match self.key {
            Some(key) if continued => return value_of(key, line),
            _ => self.key = None,
        }
        if self.warning && continued {
            return indented(line, |text| code(AMBER, text));
        }
        self.warning = shapes::is_warning(line);
        if self.warning {
            return indented(line, |text| code(AMBER, text));
        }
        shapes::line(line)
    }
}

/// A fact's value, as its key says: what to copy cyan, steps as steps, anything else bold; a
/// comment after it dim.
fn value_of(key: &str, value: &str) -> String {
    if value.trim().is_empty() {
        return value.to_string();
    }
    match key {
        "pin it" | "rerun" | "saved" => outside_comment(value, CYAN),
        "shrunk steps" | "steps" => shapes::step(value),
        _ => outside_comment(value, BOLD),
    }
}

/// `value` in `sgr` after its indent and up to a `  // …` after it, which is dim; a line that is
/// only a comment, dim.
fn outside_comment(value: &str, sgr: &str) -> String {
    indented(value, |shown| {
        if shown.starts_with("// ") {
            return code(DIM, shown);
        }
        match shown.find("  // ") {
            Some(at) => format!("{}{}", code(sgr, &shown[..at]), code(DIM, &shown[at..])),
            None => code(sgr, shown),
        }
    })
}

/// `line`'s leading spaces, then the rest as `paint` paints it.
fn indented(line: &str, paint: impl Fn(&str) -> String) -> String {
    let shown = line.trim_start_matches(' ');
    let indent = &line[..line.len() - shown.len()];
    format!("{indent}{}", paint(shown))
}

/// `text` in `sgr`, then the colour reset; nothing to paint stays nothing.
fn code(sgr: &str, text: &str) -> String {
    if text.is_empty() {
        String::new()
    } else {
        format!("\u{1b}[{sgr}m{text}\u{1b}[0m")
    }
}

#[cfg(test)]
mod tests;
