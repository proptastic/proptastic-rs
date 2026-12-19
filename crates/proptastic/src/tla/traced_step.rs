//! What a failure TLC traces found says of the step the spec doesn't allow (decision 110), from one
//! more TLC run, made only for the failure that's shown: the states the spec allows from the state
//! before the step, by the step's action, and which of the config's invariants the code's state
//! keeps. It's the same message the graph gives.

use std::path::Path;
use std::time::Duration;

use super::invariants::Invariants;
use super::traced_spec::{TracedSpec, finished};
use super::value::{self, State, Value};

/// How long TLC has to say.
const LIMIT: Duration = Duration::from_secs(60);

/// What TLC said: the states the spec allows, none known when it couldn't say, and the invariants'
/// lines.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Said {
    pub allowed: Option<Vec<State>>,
    pub invariants: Vec<String>,
}

/// A step the spec doesn't allow, from `before` by `last` to `did`, judged by `spec` and the TLC at
/// `tlc`, `invariants` the config's.
pub(crate) struct Unallowed<'a> {
    pub spec: &'a TracedSpec,
    pub invariants: &'a Invariants,
    pub before: &'a State,
    pub last: &'a Value,
    pub did: &'a State,
}

impl Unallowed<'_> {
    /// `allowed …`, `did …` and `differs …`, from what the TLC at `tlc` says of the step, then which
    /// invariants the code's state keeps, each on a line of its own after a line break.
    pub(crate) fn detail(&self, tlc: &Path) -> String {
        let said = self.said(tlc);
        let lines = match &said.allowed {
            Some(allowed) => super::detail(allowed, std::slice::from_ref(self.before), self.did),
            None => format!("  did     {}", value::variables(self.did)),
        };
        let invariants: String = said
            .invariants
            .iter()
            .map(|line| format!("\n{line}"))
            .collect();
        format!("\n{lines}{invariants}")
    }

    /// What the TLC at `tlc` says of the step; with TLC failing, nothing allowed is known, and the
    /// invariants say why.
    pub(crate) fn said(&self, tlc: &Path) -> Said {
        let name = format!("{}Step", self.spec.name());
        let printed = self
            .module(&name)
            .and_then(|module| self.spec.run(tlc, &name, &module, LIMIT))
            .and_then(|printed| finished(&printed, "nothing of the step").map(|()| printed));
        let printed = match printed {
            Ok(printed) => printed,
            Err(why) => {
                return Said {
                    allowed: None,
                    invariants: vec![format!("  TLC said {why}")],
                };
            }
        };
        let invariants = if self.names() {
            match self.invariants.printed(&printed) {
                Ok(holds) => self.invariants.kept(&holds, self.did),
                Err(why) => vec![format!("  TLC said {why}")],
            }
        } else {
            Vec::new()
        };
        Said {
            allowed: Some(allowed(&printed)),
            invariants,
        }
    }

    /// Whether the invariants are said: the config names some, and it isn't a mutant's run.
    fn names(&self) -> bool {
        !self.invariants.names.is_empty() && !self.invariants.mutant
    }

    /// The module: two initial states, the one before the step, whose only step out is the step's
    /// action, printing each state it reaches, and the code's, printing each invariant.
    pub(crate) fn module(&self, name: &str) -> Result<String, String> {
        let spec = self.spec;
        let models = spec.config.model_values();
        let last = value::tla(self.last, &models)?;
        let printing: String = if self.names() {
            self.invariants
                .names
                .iter()
                .map(|invariant| format!("     /\\ PrintT(<<\"{invariant}\", {invariant}>>)\n"))
                .collect()
        } else {
            String::new()
        };
        let purpose = format!(
            "what spec {} allows of a step it doesn't, and the invariants of the code's state.",
            spec.name()
        );
        let reached: Vec<String> = spec
            .variables
            .iter()
            .map(|variable| format!("{variable} |-> {variable}'"))
            .collect();
        Ok(format!(
            "{}TracedInit ==\n  \\/ /\\ traced = \"before\" /\\ last = <<\"Init\">>\n{}  \\/ /\\ \
             traced = \"did\" /\\ last = {last}\n{}{printing}\nTracedNext ==\n  \\/ /\\ traced = \
             \"before\" /\\ traced' = \"allowed\" /\\ last' = {last} /\\ {}\n     /\\ \
             PrintT(<<\"proptastic allowed\", [{}]>>)\n  \\/ /\\ traced # \"before\" /\\ \
             UNCHANGED <<traced, last, {}>>\n====\n",
            spec.header(name, &purpose),
            self.assigned(self.before, &models)?,
            self.assigned(self.did, &models)?,
            spec.next,
            reached.join(", "),
            spec.variables.join(", ")
        ))
    }

    /// `     /\ x = 4`, a line for each of the spec's variables `state` gives.
    fn assigned(&self, state: &State, models: &[String]) -> Result<String, String> {
        let mut out = String::new();
        for variable in &self.spec.variables {
            if let Some(value) = state.get(variable) {
                out.push_str(&format!(
                    "     /\\ {variable} = {}\n",
                    value::tla(value, models)?
                ));
            }
        }
        Ok(out)
    }
}

/// Each state TLC printed the spec allows, `<<"proptastic allowed", [x |-> 4]>>`, each once. TLC
/// breaks a long value over lines, `<< "proptastic allowed",\n   [ x |-> 4, … ] >>`, so each is
/// read to the `>>` that closes it.
pub(crate) fn allowed(printed: &str) -> Vec<State> {
    let mut out: Vec<State> = Vec::new();
    let mut from = 0;
    while let Some(found) = printed[from..].find(ALLOWED) {
        let at = from + found;
        from = at + ALLOWED.len();
        let opened = printed[..at].trim_end().ends_with("<<");
        let inside = printed[from..].trim_start().strip_prefix(',');
        let (true, Some(inside)) = (opened, inside) else {
            continue;
        };
        let Some(end) = closing(inside) else {
            continue;
        };
        if let Ok(Value::Map(entries)) = value::read(inside[..end].trim()) {
            let state: State = entries.into_iter().collect();
            if !out.contains(&state) {
                out.push(state);
            }
        }
    }
    out
}

/// What marks a state TLC printed the spec allows.
const ALLOWED: &str = "\"proptastic allowed\"";

/// Where the `>>` that closes a tuple is in `text`, which starts inside it: past each tuple inside
/// it, each string, and the `>` of `:>` and `|->`.
fn closing(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let (mut depth, mut at, mut quoted) = (1_usize, 0, false);
    while at < bytes.len() {
        match (bytes[at], quoted) {
            (b'\\', true) => at += 1,
            (b'"', _) => quoted = !quoted,
            (b'<', false) if bytes.get(at + 1) == Some(&b'<') => {
                depth += 1;
                at += 1;
            }
            (b'>', false) if bytes.get(at + 1) == Some(&b'>') && !operator(bytes, at) => {
                depth -= 1;
                if depth == 0 {
                    return Some(at);
                }
                at += 1;
            }
            _ => {}
        }
        at += 1;
    }
    None
}

/// Whether the `>` at `at` ends `:>` or `|->`.
fn operator(bytes: &[u8], at: usize) -> bool {
    at > 0 && matches!(bytes[at - 1], b':' | b'-')
}

#[cfg(test)]
mod tests;
