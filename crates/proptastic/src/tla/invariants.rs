//! The invariants a spec's config names, checked on a state the code reached that the spec doesn't
//! allow, so a failure says which it keeps and which it breaks (decision 34): `keeps   invariants
//! Within, Accounted`, or `breaks  invariant Within: position <= Limit, with position = 110,
//! Limit = 100`. TLC evaluates them, run on a module that extends the spec, its only initial state
//! the code's, with the config's constants and model values as the spec was checked. Only what the
//! config declares is used, so it holds for any spec.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::Duration;

use super::config::{self, Config};
use super::tlc::{self, Job};
use super::value::{self, State};

/// The most a shown definition takes; a longer one shows only the values it names.
const SHOWN: usize = 60;

/// How long TLC has to say.
const LIMIT: Duration = Duration::from_secs(60);

/// A spec's invariants, and how to check them: TLC's jar, none when `PROPTASTIC_TLC` isn't set,
/// and whether it's a mutant's run, which nobody reads.
pub(crate) struct Invariants {
    pub config: Config,
    pub names: Vec<String>,
    pub tlc: Option<PathBuf>,
    /// The `java` that runs TLC: `JAVA_HOME`'s, else the `PATH`'s.
    pub java: PathBuf,
    pub mutant: bool,
}

impl Invariants {
    /// The invariants `config` names, checked by the TLC at `tlc`.
    pub(crate) fn of(config: Config, tlc: Option<PathBuf>, mutant: bool) -> Self {
        Self {
            names: config.invariants(),
            config,
            tlc,
            java: tlc::java(std::env::var("JAVA_HOME").ok().as_deref()),
            mutant,
        }
    }

    /// The lines saying which invariants `state` keeps and breaks, given every variable the spec's
    /// graph has and the step's `last` as TLA+; none when the config names none, or in a mutant's
    /// run.
    pub(crate) fn said(
        &self,
        state: &State,
        variables: &BTreeSet<String>,
        last: &str,
    ) -> Vec<String> {
        if self.names.is_empty() || self.mutant {
            return Vec::new();
        }
        match self.initial(state, variables, last) {
            Ok(initial) => self.evaluated(&initial, state),
            Err(why) => self.unchecked(&why),
        }
    }

    /// Each variable TLC's initial state sets, and its value in TLA+: the state's, and the step's
    /// `last` when the spec declares it; or why TLC can't be given the state.
    pub(crate) fn initial(
        &self,
        state: &State,
        variables: &BTreeSet<String>,
        last: &str,
    ) -> Result<Vec<(String, String)>, String> {
        let declares_last = self.config.variables().iter().any(|name| name == "last");
        let models = self.config.model_values();
        let mut initial = Vec::new();
        let mut missing = Vec::new();
        for variable in variables {
            if variable == "last" && !declares_last {
                continue;
            }
            match state.get(variable) {
                Some(value) => initial.push((variable.clone(), value::tla(value, &models)?)),
                None if variable == "last" => initial.push((variable.clone(), last.to_string())),
                None => missing.push(variable.as_str()),
            }
        }
        if missing.is_empty() {
            Ok(initial)
        } else {
            Err(format!(
                "the steps don't name {}, which TLC needs",
                missing.join(", ")
            ))
        }
    }

    /// What TLC says of each invariant in the state `initial` writes, or why it couldn't say.
    fn evaluated(&self, initial: &[(String, String)], state: &State) -> Vec<String> {
        let Some(tlc) = &self.tlc else {
            return self.unchecked("set PROPTASTIC_TLC to TLC's tla2tools.jar");
        };
        let name = &self.config.name;
        let module = format!("{name}Holds");
        let job = Job {
            module: module.clone(),
            modules: vec![(module.clone(), self.module(&module, initial))],
            config: self.config.constants_config() + "INIT HoldsInit\nNEXT HoldsNext\n",
        };
        let printed = tlc::run(&self.java, tlc, &self.config.directory, &job, LIMIT)
            .and_then(|output| self.printed(&output));
        match printed {
            Ok(holds) => self.kept(&holds, state),
            Err(why) => self.unchecked(&format!("TLC said {why}")),
        }
    }

    /// `  invariants Within, Accounted not checked: <why>`.
    fn unchecked(&self, why: &str) -> Vec<String> {
        vec![format!(
            "  invariants {} not checked: {why}",
            self.names.join(", ")
        )]
    }

    /// `breaks  invariant Within: …` for each broken, then `keeps   invariants …`.
    pub(crate) fn kept(&self, holds: &[(String, bool)], state: &State) -> Vec<String> {
        let mut out = Vec::new();
        let mut kept = Vec::new();
        for invariant in &self.names {
            let held = holds.iter().any(|(name, held)| name == invariant && *held);
            if held {
                kept.push(invariant.as_str());
            } else {
                out.push(format!(
                    "  breaks  invariant {invariant}{}",
                    self.explained(invariant, state)
                ));
            }
        }
        if !kept.is_empty() {
            let plural = if kept.len() == 1 {
                "invariant"
            } else {
                "invariants"
            };
            out.push(format!("  keeps   {plural} {}", kept.join(", ")));
        }
        out
    }

    /// `: position <= Limit, with position = 110, Limit = 100`: the invariant's definition, if
    /// it's short, and the value of each variable and constant it names.
    fn explained(&self, invariant: &str, state: &State) -> String {
        let Some(body) = definition(&self.config.sources, invariant) else {
            return String::new();
        };
        let values = self.config.values();
        let mut named: Vec<(String, String)> = Vec::new();
        for word in config::words(&unquoted(&body)) {
            if named.iter().any(|(known, _)| *known == word) {
                continue;
            }
            if let Some(value) = state.get(&word) {
                named.push((word, value.plainly()));
            } else if let Some((_, value)) = values.iter().find(|(name, _)| *name == word) {
                named.push((word, value.clone()));
            }
        }
        let mut parts = Vec::new();
        if body.chars().count() <= SHOWN {
            parts.push(body);
        }
        if !named.is_empty() {
            let each: Vec<String> = named
                .iter()
                .map(|(name, value)| format!("{name} = {value}"))
                .collect();
            parts.push(format!("with {}", each.join(", ")));
        }
        if parts.is_empty() {
            String::new()
        } else {
            format!(": {}", parts.join(", "))
        }
    }

    /// The module: the spec extended, its initial state the code's, printing each invariant.
    fn module(&self, module: &str, initial: &[(String, String)]) -> String {
        let name = &self.config.name;
        let models = self.config.model_values();
        let mut out = format!(
            "---- MODULE {module} ----\n\\* Written by proptastic: spec {name}'s invariants, on \
             the state the code reached.\nEXTENDS {name}, TLC\n\n"
        );
        if !models.is_empty() {
            out.push_str(&format!("CONSTANTS {}\n\n", models.join(", ")));
        }
        out.push_str("HoldsInit ==\n");
        for (variable, value) in initial {
            out.push_str(&format!("  /\\ {variable} = {value}\n"));
        }
        for invariant in &self.names {
            out.push_str(&format!("  /\\ PrintT(<<\"{invariant}\", {invariant}>>)\n"));
        }
        let variables: Vec<&str> = initial.iter().map(|(name, _)| name.as_str()).collect();
        out.push_str(&format!(
            "\nHoldsNext == UNCHANGED <<{}>>\n====\n",
            variables.join(", ")
        ));
        out
    }

    /// Each invariant's value, as TLC printed it, `<<"Within", TRUE>>`; refused with TLC's error
    /// when one is missing.
    pub(crate) fn printed(&self, output: &str) -> Result<Vec<(String, bool)>, String> {
        let holds: Vec<(String, bool)> = output
            .lines()
            .filter_map(|line| {
                let inside = line.strip_prefix("<<\"")?.strip_suffix(">>")?;
                let (name, value) = inside.split_once("\", ")?;
                let named =
                    !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_');
                let held = match value {
                    "TRUE" => true,
                    "FALSE" => false,
                    _ => return None,
                };
                named.then(|| (name.to_string(), held))
            })
            .collect();
        let all = self
            .names
            .iter()
            .all(|invariant| holds.iter().any(|(name, _)| name == invariant));
        if all {
            Ok(holds)
        } else {
            Err(tlc::error(output, "nothing of them"))
        }
    }
}

/// `position <= Limit`: the body of `operator ==` in `sources`, on one line, its spaces
/// collapsed; it goes on over the lines after it that are indented or blank.
pub(crate) fn definition(sources: &str, operator: &str) -> Option<String> {
    let lines: Vec<&str> = sources.split('\n').collect();
    let (at, first) = lines.iter().enumerate().find_map(|(at, line)| {
        let rest = line.strip_prefix(operator)?.trim_start();
        Some((at, rest.strip_prefix("==")?))
    })?;
    let mut body = first.to_string();
    for line in lines[at + 1..]
        .iter()
        .take_while(|line| line.trim().is_empty() || line.starts_with(char::is_whitespace))
    {
        body.push_str(line);
    }
    Some(body.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// `text` with each string in double quotes taken out, its escapes inside it.
fn unquoted(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '"' {
            out.push(c);
            continue;
        }
        while let Some(inside) = chars.next() {
            match inside {
                '\\' => {
                    chars.next();
                }
                '"' => break,
                _ => {}
            }
        }
    }
    out
}

#[cfg(test)]
mod tests;
