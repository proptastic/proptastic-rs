//! Host rounds: the search when no worker can run, as Java's `search` binding (E21) has it. The
//! build runs the properties in rounds, as `run` runs them: each round about a minute, a fresh
//! `PROPTASTIC_SEED`, `PROPTASTIC_TRIES` past any round's reach (or `--tries`), each property's
//! `PROPTASTIC_BUDGET` its share of the round, and `PROPTASTIC_CORPUS_RECORD=true`. After each
//! round it reads the events the round wrote: a counterexample ends the search. It isn't
//! coverage-guided, and says so on its first line, and why.

use std::io::Write as _;
use std::time::{Duration, Instant, SystemTime};

use proptastic_files::events::{self, Event};
use proptastic_files::time;
use proptastic_hosts::Host;
use proptastic_hosts::process::{self, Output, Variable};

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
    let note = format!("host rounds, not coverage-guided: {why}");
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
    let ran = process::run(&invocation, &variables(plan, share), Output::Kept)
        .map_err(|error| Code::Other.with(format!("couldn't run {}: {error}", searched.ran)))?;
    let mut any = false;
    for (module, property) in &plan.chosen {
        let event = events::read(&module.files, &property.id)
            .ok()
            .flatten()
            .filter(|event| event.started_since(start));
        match event {
            Some(Event::Passed(passed)) => {
                any = true;
                searched.tries += passed.tries;
            }
            Some(Event::Failed(failed)) if failed.example.is_some() || failed.tries == Some(0) => {
                let said = failed.assertion.clone().unwrap_or_default();
                searched.before = Some((select::header(property), said));
                return Ok(true);
            }
            Some(Event::Failed(failed)) => {
                searched.tries += failed.tries.unwrap_or(0);
                searched.found = Some((property.id.clone(), failed.id.clone()));
                return Ok(true);
            }
            _ => {}
        }
    }
    if !any && !ran.passed() && !tastic_terminal::stopping() {
        searched.host_failed = Some(ran.tail);
        return Ok(true);
    }
    Ok(false)
}

/// A round's variables: a fresh seed, the tries, each property's budget, and the corpus recorded.
fn variables(plan: &Plan<'_>, share: Duration) -> Vec<Variable> {
    let set = |name: &str, value: String| Variable::Set(name.to_string(), value);
    let tries = plan
        .tries
        .map_or_else(|| UNLIMITED.to_string(), |tries| tries.to_string());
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
