//! Host rounds: the search when no worker can run, as Java's `search` binding (E21) has it. The
//! build runs the properties in rounds, as `run` runs them: each round about a minute, a fresh
//! `PROPTASTIC_SEED`, `PROPTASTIC_TRIES` past any round's reach (or `--tries`), each property's
//! `PROPTASTIC_BUDGET` its share of the round, and `PROPTASTIC_CORPUS_RECORD=true`. After each
//! round it reads the events the round wrote: a counterexample ends the search. It isn't
//! coverage-guided, and says so on its first line, and why.

use std::io::Write as _;
use std::time::{Duration, Instant, SystemTime};

use proptastic_files::events::{self, Event};
use proptastic_files::manifest::Property;
use proptastic_files::time;
use proptastic_hosts::process::{self, Output, Variable};
use proptastic_hosts::{Host, Module};

use super::live::{Live, Now};
use super::{Asked, Plan, Searched};
use crate::failure::{Code, Failure};
use crate::select;

/// The tries a round asks for when `--tries` doesn't: past any round's reach.
const UNLIMITED: &str = "1000000000";

/// Searches `plan`'s properties by rounds of the build `host`, having said `why` it isn't
/// coverage-guided.
pub fn search(
    plan: &Plan<'_>,
    host: &dyn Host,
    asked: &Asked<'_>,
    why: &str,
) -> Result<Searched, Failure> {
    let note = format!("host rounds{}{why}", super::NOT_GUIDED);
    if !matches!(asked.said.format, "agent" | "jsonl") {
        let _ = writeln!(std::io::stderr(), "fuzz: {note}");
    }
    let mut searched = Searched {
        notes: vec![note],
        ..Searched::default()
    };
    let mut live = Live::new(plan.live, plan.budget).with_tab(plan.tab);
    let began = Instant::now();
    loop {
        let left = plan.budget.map_or(super::SLICE, |budget| {
            budget.saturating_sub(began.elapsed())
        });
        if left < Duration::from_secs(1) {
            break;
        }
        let round = left.min(super::SLICE);
        live.show(&Now {
            tries: searched.tries,
            searching: format!("a round of {}", super::live::elapsed(round)),
            ..Now::default()
        });
        if one_round(plan, host, asked, round, &mut searched)? || tastic_terminal::stopping() {
            break;
        }
    }
    live.clear();
    searched.elapsed = began.elapsed();
    Ok(searched)
}

/// One round of `round`: whether the search is over, by a counterexample, a failure before it, or
/// a build that failed.
fn one_round(
    plan: &Plan<'_>,
    host: &dyn Host,
    asked: &Asked<'_>,
    round: Duration,
    searched: &mut Searched,
) -> Result<bool, Failure> {
    let pairs: Vec<_> = plan
        .chosen
        .iter()
        .map(|(module, property)| (module, property))
        .collect();
    let invocation = host.only(&pairs, &[], &[]);
    searched.ran = invocation.shown(&asked.environment.cwd);
    let start = time::Instant::from_system(SystemTime::now())
        .ok_or_else(|| Code::Other.with("this computer's clock is before 1970."))?;
    let share = round / u32::try_from(plan.chosen.len().max(1)).unwrap_or(1);
    let ran = process::run(&invocation, &variables(plan.tries, share), Output::Kept)
        .map_err(|error| Code::Other.with(format!("couldn't run {}: {error}", searched.ran)))?;
    let mut any = false;
    for (module, property) in &plan.chosen {
        match heard(module, property, start, searched) {
            Heard::Passed => any = true,
            Heard::Over => return Ok(true),
            Heard::Silent => {}
        }
    }
    if !any && !ran.passed() && !tastic_terminal::stopping() {
        searched.host_failed = Some(("the build failed in a round".to_string(), ran.tail));
        return Ok(true);
    }
    Ok(false)
}

/// What a round left of one property.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Heard {
    /// It passed: the search goes on.
    Passed,
    /// It failed: on a counterexample the search found, or before the search began.
    Over,
    /// It wrote no event since the round began.
    Silent,
}

/// What `property`, of `module`, said since `start`, its tries counted in `searched`, and what it
/// found or failed on before the search there.
pub(super) fn heard(
    module: &Module,
    property: &Property,
    start: time::Instant,
    searched: &mut Searched,
) -> Heard {
    let event = events::read(&module.files, &property.id)
        .ok()
        .flatten()
        .filter(|event| event.started_since(start));
    match event {
        Some(Event::Passed(passed)) => {
            searched.tries += passed.tries;
            Heard::Passed
        }
        Some(Event::Failed(failed)) if failed.example.is_some() || failed.tries == Some(0) => {
            let said = failed.assertion.clone().unwrap_or_default();
            searched.before = Some((select::header(property), said));
            Heard::Over
        }
        Some(Event::Failed(failed)) => {
            searched.tries += failed.tries.unwrap_or(0);
            searched.found = Some((property.id.clone(), failed.id.clone()));
            Heard::Over
        }
        _ => Heard::Silent,
    }
}

/// A round's variables: a fresh seed, the tries, each property's budget, and the corpus recorded.
pub(super) fn variables(tries: Option<u64>, share: Duration) -> Vec<Variable> {
    let set = |name: &str, value: String| Variable::Set(name.to_string(), value);
    let tries = tries.map_or_else(|| UNLIMITED.to_string(), |tries| tries.to_string());
    vec![
        set("PROPTASTIC_COMMANDS", "proptastic".to_string()),
        Variable::Removed("PROPTASTIC_EVENTS".to_string()),
        set("PROPTASTIC_SEED", format!("{:#x}", super::guided::seed())),
        set("PROPTASTIC_TRIES", tries),
        set(
            "PROPTASTIC_BUDGET",
            format!("{}ms", share.as_millis().max(100)),
        ),
        set("PROPTASTIC_CORPUS_RECORD", "true".to_string()),
    ]
}
