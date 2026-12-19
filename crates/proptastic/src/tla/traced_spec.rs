//! A spec with no graph beside it, whose steps TLC judges (decision 110), and the job that judges
//! some of a property's steps, each once: a module, `<Spec>Traced`, that extends the module
//! [`followed`] writes, holds the steps as data, and has TLC ask the spec of each whether it allows
//! it (Cirstea, Kuppe, Loillier, Merz and Rosset, "Validating Traces of Distributed Programs
//! Against TLA+ Specifications"). Every spec variable is given, so TLC searches nothing: each step
//! is an initial state, the state before it, and is judged by its one step out. TLC prints only the
//! steps it doesn't find the spec's own, so a big job prints little.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::config::Config;
use super::followed::{self, Written};
use super::tlc::{self, Job};
use super::traced::{TracedStep, TracedSteps, Verdict};
use super::value::{self, State};

/// As long as TLC may take to judge a job: one of 200,000 steps took 5 s in the spike.
const LIMIT: Duration = Duration::from_secs(600);

/// What TLC prints when it checked a module to the end.
const FINISHED: &str = "Model checking completed. No error has been found.";

/// A spec with no graph: its config, the module [`followed`] writes for it, its variables, the
/// operators that start and step it, and the `java` that runs TLC.
pub(crate) struct TracedSpec {
    pub config: Config,
    pub followed: Written,
    /// The spec's variables, `last` left out, in the order the modules declare them.
    pub variables: Vec<String>,
    /// The operators the followed module's config names: `FollowedInit` and `FollowedNext`.
    pub initial: String,
    pub next: String,
    pub java: PathBuf,
}

impl TracedSpec {
    /// Spec `name` in `directory`, followed by TLC traces when `<name>.tla` and `<name>.cfg` are
    /// there; none when either isn't, or why it can't be followed.
    pub(crate) fn beside(name: &str, directory: &Path) -> Result<Option<Self>, String> {
        let module = directory.join(format!("{name}.tla"));
        let (Ok(spec), Ok(config)) = (
            std::fs::read_to_string(&module),
            std::fs::read_to_string(directory.join(format!("{name}.cfg"))),
        ) else {
            return Ok(None);
        };
        let refused =
            |why: String| format!("proptastic: {} can't be followed: {why}", module.display());
        let followed = followed::of(&spec, &config).map_err(refused)?;
        let initial = followed::configured(&followed.config, "INIT").map_err(refused)?;
        let next = followed::configured(&followed.config, "NEXT").map_err(refused)?;
        let config = Config::beside(name, directory);
        let variables = config
            .variables()
            .into_iter()
            .filter(|variable| variable != "last")
            .collect();
        Ok(Some(Self {
            config,
            followed,
            variables,
            initial,
            next,
            java: tlc::java(std::env::var("JAVA_HOME").ok().as_deref()),
        }))
    }

    /// The spec's name.
    pub(crate) fn name(&self) -> &str {
        &self.config.name
    }

    /// What TLC, the jar `tlc`, says of each of `judged`, which `steps` holds; or why it couldn't
    /// say.
    pub(crate) fn verdicts_of(
        &self,
        tlc: &Path,
        steps: &TracedSteps,
        judged: &[TracedStep],
    ) -> Result<HashMap<TracedStep, Verdict>, String> {
        let name = format!("{}Traced", self.name());
        let printed = self
            .module(&name, steps, judged)
            .and_then(|module| self.run(tlc, &name, &module, LIMIT))
            .and_then(|printed| finished(&printed, "it printed no verdict").map(|()| printed));
        match printed {
            Ok(printed) => Ok(verdicts(&printed, judged)),
            Err(why) => Err(format!(
                "proptastic: TLC couldn't judge spec {}'s steps: {why}",
                self.name()
            )),
        }
    }

    /// What TLC printed checking the module `name`, `text`, beside the followed module, at the
    /// config's constants, given `limit`.
    pub(crate) fn run(
        &self,
        tlc: &Path,
        name: &str,
        text: &str,
        limit: Duration,
    ) -> Result<String, String> {
        let job = Job {
            module: name.to_string(),
            modules: vec![
                (self.followed.name.clone(), self.followed.module.clone()),
                (name.to_string(), text.to_string()),
            ],
            config: self.config.constants_config() + "INIT TracedInit\nNEXT TracedNext\n",
        };
        tlc::run(&self.java, tlc, &self.config.directory, &job, limit)
    }

    /// The header of a module proptastic writes, `name`, saying what it's `for`: its name, what
    /// it extends, and its model values and variable.
    pub(crate) fn header(&self, name: &str, purpose: &str) -> String {
        let models = self.config.model_values();
        let constants = if models.is_empty() {
            String::new()
        } else {
            format!("CONSTANTS {}\n\n", models.join(", "))
        };
        format!(
            "---- MODULE {name} ----\n\\* Written by proptastic: {purpose}\nEXTENDS {}, \
             TLC\n\n{constants}VARIABLE traced\n\n",
            self.followed.name
        )
    }

    /// `[position |-> 80, status |-> (A :> "new")]`: a state, every spec variable given.
    pub(crate) fn record(&self, state: &State) -> Result<String, String> {
        let models = self.config.model_values();
        let mut fields = Vec::new();
        for variable in &self.variables {
            if let Some(value) = state.get(variable) {
                fields.push(format!("{variable} |-> {}", value::tla(value, &models)?));
            }
        }
        Ok(format!("[{}]", fields.join(", ")))
    }

    /// The module: the job's states, lasts and steps as data, numbered from 1 in the order the
    /// steps use them, and the init and next that judge each step.
    pub(crate) fn module(
        &self,
        name: &str,
        steps: &TracedSteps,
        judged: &[TracedStep],
    ) -> Result<String, String> {
        let models = self.config.model_values();
        let mut states = Numbered::default();
        let mut lasts = Numbered::default();
        let mut rows = Vec::new();
        for step in judged {
            let before = states.of(step.before);
            let (last, after) = if step.first() {
                (0, 0)
            } else {
                (lasts.of(step.last), states.of(step.after))
            };
            rows.push(format!("<<{before}, {last}, {after}>>"));
        }
        let records: Result<Vec<String>, String> = states
            .items
            .iter()
            .map(|id| self.record(steps.state_of(*id)))
            .collect();
        let written: Result<Vec<String>, String> = lasts
            .items
            .iter()
            .map(|id| value::tla(steps.last_of(*id), &models))
            .collect();
        let purpose = format!(
            "steps a property's runs took, each judged by spec {}.",
            self.name()
        );
        Ok(format!(
            "{}TracedStates == <<\n  {}\n>>\n\nTracedLasts == <<{}>>\n\nTracedSteps == \
             <<{}>>\n\n{}{}====\n",
            self.header(name, &purpose),
            records?.join(",\n  "),
            written?.join(", "),
            rows.join(", "),
            self.verdict(),
            self.judging()
        ))
    }

    /// A step's verdict: the spec's step if the spec reaches the state after by the step's action,
    /// unchanged if it changed nothing where the spec has no such step, else not allowed. A run's
    /// first state is judged by the spec's init. TLC prints each verdict but the spec's step. TLA+
    /// defines an operator before it's used, so these come first.
    fn verdict(&self) -> String {
        let primed: Vec<String> = self
            .variables
            .iter()
            .map(|variable| format!("{variable}' = after.{variable}"))
            .collect();
        let (next, initial) = (&self.next, &self.initial);
        format!(
            "TracedVerdict(step) ==\n  LET after == TracedStates[step[3]]\n      done == \
             TracedLasts[step[2]]\n  IN IF ENABLED (last' = done /\\ {} /\\ {next}) THEN \
             \"taken\"\n     ELSE IF TracedStates[step[1]] = after /\\ ~ENABLED (last' = done /\\ \
             {next})\n          THEN \"unchanged\"\n     ELSE \"not\"\n\nTracedJudged ==\n  LET \
             step == TracedSteps[traced]\n      verdict == IF step[2] = 0 THEN IF {initial} THEN \
             \"taken\" ELSE \"not\"\n                 ELSE TracedVerdict(step)\n  IN verdict = \
             \"taken\" \\/ PrintT(<<\"proptastic\", traced, verdict>>)\n\n",
            primed.join(" /\\ ")
        )
    }

    /// Each step an initial state, the state before it, and the step out of it that judges it.
    fn judging(&self) -> String {
        let initial: Vec<String> = self
            .variables
            .iter()
            .map(|variable| format!("{variable} = TracedStates[TracedSteps[traced][1]].{variable}"))
            .collect();
        format!(
            "TracedInit == /\\ traced \\in DOMAIN TracedSteps\n              /\\ last = \
             <<\"Init\">>\n              /\\ {}\n\nTracedNext == UNCHANGED <<traced, last, {}>> \
             /\\ TracedJudged\n\n",
            initial.join("\n              /\\ "),
            self.variables.join(", ")
        )
    }
}

/// Whether TLC finished, having printed what it was asked: refused with TLC's error, or
/// `otherwise`, when it didn't.
pub(crate) fn finished(printed: &str, otherwise: &str) -> Result<(), String> {
    if printed.contains(FINISHED) {
        Ok(())
    } else {
        Err(tlc::error(printed, otherwise))
    }
}

/// Each of `judged`'s verdict: the spec's own step, unless TLC printed otherwise, `<<"proptastic",
/// 12, "not">>` of the 12th.
pub(crate) fn verdicts(printed: &str, judged: &[TracedStep]) -> HashMap<TracedStep, Verdict> {
    let mut out: HashMap<TracedStep, Verdict> =
        judged.iter().map(|step| (*step, Verdict::Taken)).collect();
    for line in printed.lines() {
        let Some(said) = line
            .strip_prefix("<<\"proptastic\", ")
            .and_then(|rest| rest.strip_suffix("\">>"))
        else {
            continue;
        };
        let Some((place, verdict)) = said.split_once(", \"") else {
            continue;
        };
        let verdict = match verdict {
            "not" => Verdict::NotAllowed,
            "unchanged" => Verdict::Unchanged,
            _ => continue,
        };
        let step = place
            .parse::<usize>()
            .ok()
            .and_then(|place| judged.get(place.checked_sub(1)?));
        if let Some(step) = step {
            out.insert(*step, verdict);
        }
    }
    out
}

/// Ids numbered from 1 in the order first asked for.
#[derive(Default)]
struct Numbered {
    numbers: HashMap<usize, usize>,
    items: Vec<usize>,
}

impl Numbered {
    /// The number of `id`, given it the first time it's asked for.
    fn of(&mut self, id: usize) -> usize {
        if let Some(number) = self.numbers.get(&id) {
            return *number;
        }
        self.items.push(id);
        self.numbers.insert(id, self.items.len());
        self.items.len()
    }
}

#[cfg(test)]
mod tests;
