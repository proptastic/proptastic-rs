//! What a spec's config and modules beside where its graph goes declare, as TLC would check it:
//! the config's constants as written, their values, the model values they name and its
//! invariants, and the modules' text without comments; and which version of the spec it is
//! (decision 37). Only what's declared is read, so it holds for any spec.

use std::path::{Path, PathBuf};

use crate::model::version;

/// The config's keywords, each starting a section that runs to the next.
const KEYWORDS: [&str; 18] = [
    "CONSTANTS",
    "CONSTANT",
    "INIT",
    "NEXT",
    "SPECIFICATION",
    "INVARIANTS",
    "INVARIANT",
    "PROPERTY",
    "PROPERTIES",
    "CONSTRAINTS",
    "CONSTRAINT",
    "ACTION_CONSTRAINTS",
    "ACTION_CONSTRAINT",
    "SYMMETRY",
    "VIEW",
    "ALIAS",
    "CHECK_DEADLOCK",
    "POSTCONDITION",
];

/// Spec `name`'s files beside where its graph goes: its config as written, and its module and each
/// it extends there, without comments. All empty when the config or the module isn't there.
#[derive(Debug, Clone, Default)]
pub(crate) struct Config {
    pub name: String,
    pub directory: PathBuf,
    pub config: String,
    pub sources: String,
}

impl Config {
    /// Spec `name`'s files in `directory`, whether or not its graph is there.
    pub(crate) fn beside(name: &str, directory: &Path) -> Self {
        let empty = Self {
            name: name.to_string(),
            directory: directory.to_path_buf(),
            ..Self::default()
        };
        let modules = modules(directory, name);
        let Ok(config) = std::fs::read_to_string(directory.join(format!("{name}.cfg"))) else {
            return empty;
        };
        if modules.is_empty() {
            return empty;
        }
        let sources = modules
            .iter()
            .map(|module| uncommented(&std::fs::read_to_string(module).unwrap_or_default()) + "\n")
            .collect();
        Self {
            config,
            sources,
            ..empty
        }
    }

    /// The config's constants as written, after `CONSTANTS`.
    pub(crate) fn constants(&self) -> String {
        self.section("CONSTANT")
    }

    /// The invariants the config names.
    pub(crate) fn invariants(&self) -> Vec<String> {
        words(&self.section("INVARIANT"))
    }

    /// Each constant the config sets, and its value as written, on one line: `Limit = 100`,
    /// `Orders = {A, B, C}`.
    pub(crate) fn values(&self) -> Vec<(String, String)> {
        assigned(&self.constants())
    }

    /// The model values the constants declare: names in their values that aren't constants.
    pub(crate) fn model_values(&self) -> Vec<String> {
        let assigned = self.values();
        let mut out: Vec<String> = Vec::new();
        for word in assigned.iter().flat_map(|(_, value)| words(value)) {
            let constant = assigned.iter().any(|(name, _)| *name == word);
            if !constant && word != "TRUE" && word != "FALSE" && !out.contains(&word) {
                out.push(word);
            }
        }
        out
    }

    /// The variables the modules declare, in the order they do: the names after each `VARIABLE`
    /// or `VARIABLES`, joined by commas.
    pub(crate) fn variables(&self) -> Vec<String> {
        let spans = word_spans(&self.sources);
        let mut out: Vec<String> = Vec::new();
        let declarations = spans
            .iter()
            .enumerate()
            .filter(|(_, (_, word))| *word == "VARIABLE" || *word == "VARIABLES");
        let names = declarations.flat_map(|(index, _)| listed(&self.sources, &spans[index..]));
        for name in names {
            if !out.iter().any(|known| known == name) {
                out.push(name.to_string());
            }
        }
        out
    }

    /// The config's lines that give its constants and model values to a module of proptastic's.
    pub(crate) fn constants_config(&self) -> String {
        let mut out = String::new();
        let constants = self.constants();
        if !constants.trim().is_empty() {
            out.push_str(&format!("CONSTANTS{constants}\n"));
        }
        let models = self.model_values();
        if !models.is_empty() {
            out.push_str("CONSTANTS\n");
            for model in models {
                out.push_str(&format!("    {model} = {model}\n"));
            }
        }
        out
    }

    /// The text of every section `keyword`, or its plural, starts, joined.
    fn section(&self, keyword: &str) -> String {
        let text = uncommented(&self.config);
        let starts = keywords(&text);
        let mut out = String::new();
        for (index, (at, found)) in starts.iter().enumerate() {
            if singular(found) != keyword {
                continue;
            }
            let end = starts.get(index + 1).map_or(text.len(), |(next, _)| *next);
            out.push_str(&text[at + found.len()..end]);
        }
        out
    }
}

/// The names a declaration lists, `a, b, c`, from the words `spans` of `text`, the first being
/// the declaration's keyword.
fn listed<'a>(text: &str, spans: &[(usize, &'a str)]) -> Vec<&'a str> {
    let mut out = Vec::new();
    for pair in spans.windows(2) {
        let ((at, before), (next, name)) = (pair[0], pair[1]);
        let between = text[at + before.len()..next].trim();
        if between != if out.is_empty() { "" } else { "," } {
            break;
        }
        out.push(name);
    }
    out
}

/// Each keyword in a config's `text`, where it starts, in order.
fn keywords(text: &str) -> Vec<(usize, &'static str)> {
    let mut out = Vec::new();
    for (at, word) in word_spans(text) {
        if let Some(keyword) = KEYWORDS.iter().find(|keyword| **keyword == word) {
            out.push((at, *keyword));
        }
    }
    out
}

/// `CONSTANTS` as `CONSTANT`: a config may say either.
fn singular(keyword: &str) -> &str {
    match keyword {
        "CONSTANTS" => "CONSTANT",
        "INVARIANTS" => "INVARIANT",
        "PROPERTIES" => "PROPERTY",
        "CONSTRAINTS" => "CONSTRAINT",
        "ACTION_CONSTRAINTS" => "ACTION_CONSTRAINT",
        other => other,
    }
}

/// Each word of `text`, a letter or `_` then letters, digits and `_`, with where it starts.
fn word_spans(text: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let mut start: Option<usize> = None;
    for (at, c) in text
        .char_indices()
        .chain(std::iter::once((text.len(), ' ')))
    {
        let inside = c.is_alphanumeric() || c == '_';
        match (start, inside) {
            (None, true) => start = Some(at),
            (Some(from), false) => {
                let word = &text[from..at];
                if word.starts_with(|c: char| c.is_alphabetic() || c == '_') {
                    out.push((from, word));
                }
                start = None;
            }
            _ => {}
        }
    }
    out
}

/// Each word of `text`.
pub(crate) fn words(text: &str) -> Vec<String> {
    word_spans(text)
        .into_iter()
        .map(|(_, word)| word.to_string())
        .collect()
}

/// `Limit = 100` or `Orders = {A, B, C}` in a config's constants: each name and its value, on one
/// line.
fn assigned(constants: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    let mut rest = constants;
    while let Some(equals) = rest.find('=') {
        let before = rest[..equals].trim_end();
        let name_start = before
            .rfind(|c: char| !(c.is_alphanumeric() || c == '_'))
            .map_or(0, |at| at + 1);
        let name = &before[name_start..];
        let after = rest[equals + 1..].trim_start();
        let (value, length) = match after.strip_prefix('{') {
            Some(inside) => match inside.find('}') {
                Some(close) => (&after[..close + 2], close + 2),
                None => (after, after.len()),
            },
            None => {
                let end = after
                    .find(|c: char| c.is_whitespace() || c == '{' || c == '}')
                    .unwrap_or(after.len());
                (&after[..end], end)
            }
        };
        let consumed = rest.len() - after.len() + length;
        if !name.is_empty() && !value.is_empty() {
            let value = value.split_whitespace().collect::<Vec<_>>().join(" ");
            out.retain(|(known, _)| known != name);
            out.push((name.to_string(), value));
        }
        rest = &rest[consumed.max(equals + 1)..];
    }
    out
}

/// `source` without its comments: each `(* … *)` a space, each `\* …` to the line's end nothing.
pub(crate) fn uncommented(source: &str) -> String {
    let mut out = String::new();
    let mut rest = source;
    loop {
        let block = rest.find("(*");
        let line = rest.find("\\*");
        let block_first = block.filter(|open| line.is_none_or(|line| *open < line));
        match (block_first, line) {
            (Some(open), _) => {
                out.push_str(&rest[..open]);
                out.push(' ');
                rest = rest[open + 2..]
                    .find("*)")
                    .map_or("", |close| &rest[open + 2 + close + 2..]);
            }
            (None, Some(start)) => {
                out.push_str(&rest[..start]);
                rest = rest[start..]
                    .find('\n')
                    .map_or("", |end| &rest[start + end..]);
            }
            (None, None) => {
                out.push_str(rest);
                return out;
            }
        }
    }
}

/// Spec `name`'s module in `directory` and, depth first, each module it extends that's there.
pub(crate) fn modules(directory: &Path, name: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();
    extended(directory, name, &mut found);
    found
}

fn extended(directory: &Path, name: &str, found: &mut Vec<PathBuf>) {
    let module = directory.join(format!("{name}.tla"));
    if found.contains(&module) {
        return;
    }
    let Ok(text) = std::fs::read_to_string(&module) else {
        return;
    };
    found.push(module);
    let extends = text
        .lines()
        .find_map(|line| line.strip_prefix("EXTENDS"))
        .filter(|rest| rest.starts_with(char::is_whitespace));
    for other in extends.map(words).unwrap_or_default() {
        extended(directory, &other, found);
    }
}

/// Spec `name`'s version (decision 37): a `\* version: X` comment line in `<name>.tla` in
/// `directory`, else `sha256:` over that module, the modules there it extends and `<name>.cfg`;
/// with no module there, `graph sha256:` over the graph at `graph`.
pub(crate) fn version(name: &str, directory: &Path, graph: &Path) -> String {
    let module = directory.join(format!("{name}.tla"));
    let Ok(text) = std::fs::read_to_string(&module) else {
        return format!("graph {}", version::hash(directory, &[graph.to_path_buf()]));
    };
    let given = text.lines().find_map(|line| {
        let rest = line.strip_prefix("\\* version: ")?.trim_end();
        (!rest.is_empty() && !rest.contains(char::is_whitespace)).then(|| rest.to_string())
    });
    if let Some(given) = given {
        return given;
    }
    let mut sources = modules(directory, name);
    let config = directory.join(format!("{name}.cfg"));
    if config.is_file() {
        sources.push(config);
    }
    version::hash(directory, &sources)
}

#[cfg(test)]
mod tests;
