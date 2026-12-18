//! Host rounds: the search when no worker can run, as Java's `search` binding (E21) has it. The
//! build runs the properties in rounds, as `run` runs them: each round about a minute, its
//! `PROPTASTIC_SEED` the next of worker 0's stream ([`super::seeds`]), `PROPTASTIC_TRIES` past any
//! round's reach, each property's `PROPTASTIC_BUDGET` its share of the round, and
//! `PROPTASTIC_CORPUS_RECORD=true`. With `--tries` and no `--for` it's one round of that many
//! tries, untimed, so the count decides. After each
//! round it reads the events the round wrote: a counterexample ends the search. It isn't
//! coverage-guided, and says so on its first line, and why.

use std::io::Write as _;
use std::time::{Duration, Instant, SystemTime};

use crate::select::Named;
use proptastic_files::events::{self, Event};
use proptastic_files::time;
use proptastic_hosts::process::{self, Output, Variable};
use proptastic_hosts::{Host, Module};

use super::live::{Live, Now};
use super::seeds::Stream;
use super::{Asked, Plan, Searched};
use crate::failure::{Code, Failure};
use crate::names;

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
        let _ = writeln!(std::io::stderr(), "fuzz: {note}{}", plan.seed_said());
    }
    let mut searched = Searched {
        notes: vec![note],
        ..Searched::default()
    };
    let mut live = Live::new(plan.live, plan.budget).with_tab(plan.tab);
    let began = Instant::now();
    let mut seeds = Stream::of(plan.seed, 0);
    while let Some(round) = next_round(plan, began.elapsed(), Duration::from_secs(1)) {
        let searching = match round {
            Some(round) => format!("a round of {}", super::live::elapsed(round)),
            None => "a round".to_string(),
        };
        live.show(&Now {
            tries: searched.tries,
            searching,
            ..Now::default()
        });
        let seed = seeds.next_seed();
        let over = one_round(plan, host, asked, (round, seed), &mut searched)?;
        if over || tastic_terminal::stopping() || counted_once(plan) {
            break;
        }
    }
    live.clear();
    searched.elapsed = began.elapsed();
    Ok(searched)
}

/// Whether the search is one round, `--tries` without `--for`: rounds after it go on only while
/// `--for` lasts.
pub(super) fn counted_once(plan: &Plan<'_>) -> bool {
    plan.tries.is_some() && plan.budget.is_none()
}

/// The next round's time, `elapsed` into the search: what's left of `--for`, a slice of it round
/// after round, or none under `--tries` alone; `None` when the time is up, less than `least` or
/// none left.
pub(super) fn next_round(
    plan: &Plan<'_>,
    elapsed: Duration,
    least: Duration,
) -> Option<Option<Duration>> {
    let Some(budget) = plan.budget else {
        return Some(plan.tries.is_none().then_some(super::SLICE));
    };
    let left = budget.saturating_sub(elapsed);
    if left.is_zero() || left < least {
        return None;
    }
    Some(Some(left.min(super::SLICE)))
}

/// One round of `round`'s time, if it has one, from `seed`: whether the search is over, by a
/// counterexample, a failure before it, or a build that failed.
fn one_round(
    plan: &Plan<'_>,
    host: &dyn Host,
    asked: &Asked<'_>,
    (round, seed): (Option<Duration>, u64),
    searched: &mut Searched,
) -> Result<bool, Failure> {
    let pairs: Vec<_> = plan
        .chosen
        .iter()
        .map(|(module, property)| (module, &property.property))
        .collect();
    let invocation = host.only(&pairs, &[], &[]);
    searched.ran = invocation.shown(&asked.environment.cwd);
    let began = SystemTime::now();
    let start = time::Instant::from_system(began)
        .ok_or_else(|| Code::Other.with("this computer's clock is before 1970."))?;
    let share = round.map(|round| round / u32::try_from(plan.chosen.len().max(1)).unwrap_or(1));
    let round_variables = variables(plan.tries, share, seed);
    let ran = process::run(&invocation, &round_variables, Output::Kept)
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
        let replay = Replay {
            began,
            start,
            variables: unarmed(round_variables),
        };
        if !crash_found(plan, host, asked, &replay, searched) {
            searched.host_failed = Some(("the build failed in a round".to_string(), ran.tail));
        }
        return Ok(true);
    }
    Ok(false)
}

/// When a round's process ended with no property heard: when it began, by the clock and as the
/// events stamp it, and the variables a crash's replay runs with.
struct Replay {
    began: SystemTime,
    start: time::Instant,
    variables: Vec<Variable>,
}

/// Whether a try of a chosen property crashed the round's process (S10, S18), as a trap ends a
/// Swift test's, and the library reported it as the search's find once the tests it crashed were
/// run again with `replay`'s variables: it sees the crash its running file marked, replays the try
/// in child processes, shrinks it there and saves it. Says so in `searched`'s notes.
fn crash_found(
    plan: &Plan<'_>,
    host: &dyn Host,
    asked: &Asked<'_>,
    replay: &Replay,
    searched: &mut Searched,
) -> bool {
    let places = host.crashed(replay.began);
    let crashed: Vec<_> = plan
        .chosen
        .iter()
        .filter(|(_, property)| place(property).is_some_and(|at| places.contains(&at)))
        .map(|(module, property)| (module, &property.property))
        .collect();
    if crashed.is_empty() {
        return false;
    }
    let invocation = host.only(&crashed, &[], &[]);
    let shown = invocation.shown(&asked.environment.cwd);
    let ran = process::run(&invocation, &replay.variables, Output::Kept);
    ran.is_ok() && reported(plan, replay.start, &shown, searched)
}

/// Whether a chosen property of `plan` reported a failure since `start`, as the library does once
/// it has replayed a crash, run by `shown`: noted in `searched`.
fn reported(plan: &Plan<'_>, start: time::Instant, shown: &str, searched: &mut Searched) -> bool {
    for (module, property) in &plan.chosen {
        if heard(module, property, start, searched) == Heard::Over {
            searched
                .notes
                .push(crash_said(&names::shown(property), shown));
            return true;
        }
    }
    false
}

/// Where `property` is, as a running file names it: `path:line`.
fn place(property: &Named) -> Option<String> {
    let at = property.property.at.as_ref()?;
    Some(format!("{}:{}", at.path, at.line))
}

/// What fuzz says of a try of `name` that crashed a round's process, replayed by `shown`.
fn crash_said(name: &str, shown: &str) -> String {
    format!(
        "{name} crashed its test's process in a round of the search, so proptastic ran {shown} \
         once more, and the library replayed the crash in child processes."
    )
}

/// A round's `variables` for a crash's replay: the tries and budget the library's own, so the
/// test runs its property's tries, the crash first, as `run` would, and ends.
fn unarmed(variables: Vec<Variable>) -> Vec<Variable> {
    variables
        .into_iter()
        .map(|variable| match variable {
            Variable::Set(name, _)
                if matches!(name.as_str(), "PROPTASTIC_TRIES" | "PROPTASTIC_BUDGET") =>
            {
                Variable::Removed(name)
            }
            kept => kept,
        })
        .collect()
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
    property: &Named,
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
            searched.before = Some((names::shown(property), said));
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

/// A round's variables: its `seed`, the tries, each property's budget when it has one, and the
/// corpus recorded.
pub(super) fn variables(tries: Option<u64>, share: Option<Duration>, seed: u64) -> Vec<Variable> {
    let set = |name: &str, value: String| Variable::Set(name.to_string(), value);
    let tries = tries.map_or_else(|| UNLIMITED.to_string(), |tries| tries.to_string());
    let budget = match share {
        Some(share) => set(
            "PROPTASTIC_BUDGET",
            format!("{}ms", share.as_millis().max(100)),
        ),
        None => Variable::Removed("PROPTASTIC_BUDGET".to_string()),
    };
    vec![
        set("PROPTASTIC_COMMANDS", "proptastic".to_string()),
        Variable::Removed("PROPTASTIC_EVENTS".to_string()),
        set("PROPTASTIC_SEED", format!("{seed:#x}")),
        set("PROPTASTIC_TRIES", tries),
        budget,
        set("PROPTASTIC_CORPUS_RECORD", "true".to_string()),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptastic_files::manifest::{Profile, Property, Seeded};
    use std::path::PathBuf;

    fn property() -> Named {
        Named::from(Property {
            id: "bank::transfers keeps".into(),
            class: "bank::transfers".into(),
            method: "keeps".into(),
            signature: "keeps".into(),
            key: "bank::transfers keeps".into(),
            domains: String::new(),
            seed: "0x1".into(),
            seeded: Seeded::Random,
            tries: 100,
            budget: None,
            profile: Profile::Local,
            at: None,
            task: None,
        })
    }

    /// A failure's event, started at `started`, with `fields` added.
    fn failed(started: &str, fields: &str) -> String {
        format!(
            r#"{{"schema":"proptastic.events/v1","edition":"rust","reason":"property-failed","property":"keeps","run":"0123456789abcdef","started":"{started}","shrunk":true,"flaky":false,"counterexample":{{"text":"x = 1","values":[]}},"assertion":"no","rendered":"keeps failed"{fields}}}"#
        )
    }

    const HOUR: Duration = Duration::from_secs(3_600);

    fn plan(budget: Option<Duration>, tries: Option<u64>) -> Plan<'static> {
        Plan {
            chosen: Vec::new(),
            budget,
            tries,
            workers: 1,
            seed: 0x5eed,
            cover: String::new(),
            live: crate::fuzz::live::Style::None,
            tab: false,
        }
    }

    #[test]
    fn a_rounds_time_is_whats_left_a_slice_of_it_or_none_under_tries_alone() {
        let second = Duration::from_secs(1);
        let slice = Some(Some(crate::fuzz::SLICE));
        assert_eq!(next_round(&plan(None, None), second, second), slice);
        assert_eq!(next_round(&plan(None, Some(5)), second, second), Some(None));
        let hour = Some(HOUR);
        assert_eq!(next_round(&plan(hour, None), second, second), slice);
        assert_eq!(next_round(&plan(hour, Some(5)), second, second), slice);
        assert!(counted_once(&plan(None, Some(5))));
        assert!(!counted_once(&plan(hour, Some(5))));
        assert!(!counted_once(&plan(None, None)));
        let one_left = Duration::from_secs(3_599);
        let last = Some(Some(second));
        assert_eq!(next_round(&plan(hour, None), one_left, second), last);
        let late = Duration::from_millis(3_599_500);
        assert_eq!(next_round(&plan(hour, None), late, second), None);
        let half = Some(Some(Duration::from_millis(500)));
        assert_eq!(next_round(&plan(hour, None), late, Duration::ZERO), half);
        assert_eq!(next_round(&plan(hour, None), HOUR, Duration::ZERO), None);
    }

    #[test]
    fn a_rounds_variables_carry_its_seed_and_a_budget_only_when_timed() {
        let timed = variables(None, Some(Duration::from_secs(2)), 0x5eed);
        let set = |variables: &[Variable], name: &str| {
            variables.iter().find_map(|variable| match variable {
                Variable::Set(set, value) if set == name => Some(value.clone()),
                _ => None,
            })
        };
        assert_eq!(set(&timed, "PROPTASTIC_SEED").as_deref(), Some("0x5eed"));
        assert_eq!(set(&timed, "PROPTASTIC_BUDGET").as_deref(), Some("2000ms"));
        assert_eq!(set(&timed, "PROPTASTIC_TRIES").as_deref(), Some(UNLIMITED));
        let counted = variables(Some(50), None, 1);
        assert_eq!(set(&counted, "PROPTASTIC_TRIES").as_deref(), Some("50"));
        assert!(counted.contains(&Variable::Removed("PROPTASTIC_BUDGET".to_string())));
    }

    #[test]
    fn a_property_is_placed_by_its_path_and_line_when_the_manifest_has_them() {
        let mut placed = property();
        assert_eq!(place(&placed), None);
        placed.property.at = Some(proptastic_files::manifest::At {
            path: "LedgerTests/Days.swift".into(),
            line: 11,
        });
        assert_eq!(place(&placed).as_deref(), Some("LedgerTests/Days.swift:11"));
    }

    #[test]
    fn a_crash_replay_runs_the_librarys_tries_and_says_what_it_ran() {
        let replayed = unarmed(variables(Some(50), Some(Duration::from_secs(2)), 0x5eed));
        let removed = |name: &str| Variable::Removed(name.to_string());
        assert!(replayed.contains(&removed("PROPTASTIC_TRIES")));
        assert!(replayed.contains(&removed("PROPTASTIC_BUDGET")));
        let seed = Variable::Set("PROPTASTIC_SEED".to_string(), "0x5eed".to_string());
        assert!(replayed.contains(&seed));
        assert_eq!(
            crash_said("namesEveryDay()", "swift test"),
            "namesEveryDay() crashed its test's process in a round of the search, so proptastic \
             ran swift test once more, and the library replayed the crash in child processes."
        );
    }

    #[test]
    fn what_a_round_left_of_a_property_is_counted_and_ends_the_search_on_a_failure() {
        let dir = std::env::temp_dir().join(format!("proptastic-heard-{}", std::process::id()));
        let module = Module {
            dir: dir.clone(),
            files: dir.clone(),
            path: String::new(),
        };
        let property = property();
        let file: PathBuf = events::file(&dir, &property.id);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let start = time::Instant::parse("2026-01-01T00:00:00.000Z").unwrap();
        let heard_of = |event: &str| {
            std::fs::write(&file, event).unwrap();
            let mut searched = Searched::default();
            let heard = heard(&module, &property, start, &mut searched);
            (heard, searched)
        };
        let late = "2999-01-01T00:00:00.000Z";
        let (silent, _) = heard_of(&failed("2025-01-01T00:00:00.000Z", r#","tries":3"#));
        assert_eq!(silent, Heard::Silent);
        let (over, searched) = heard_of(&failed(late, r#","tries":3,"id":"c0123abcd""#));
        assert_eq!(over, Heard::Over);
        assert_eq!(searched.tries, 3);
        assert_eq!(
            searched.found,
            Some((property.id.clone(), Some("c0123abcd".to_string())))
        );
        for before in [r#","tries":3,"example":1"#, r#","tries":0"#] {
            let (over, searched) = heard_of(&failed(late, before));
            assert_eq!(over, Heard::Over);
            assert_eq!(searched.found, None);
            assert_eq!(
                searched.before,
                Some(("keeps".to_string(), "no".to_string()))
            );
        }
        std::fs::remove_dir_all(dir).ok();
    }
}
