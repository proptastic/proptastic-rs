//! Host rounds: the search when no worker can run, as Java's `search` binding (E21) has it. The
//! build runs the properties in rounds, as `run` runs them: each round about a minute, its
//! `PROPTASTIC_SEED` the next of worker 0's stream ([`super::seeds`]), `PROPTASTIC_TRIES` past any
//! round's reach, each property's `PROPTASTIC_BUDGET` its share of the round, and
//! `PROPTASTIC_CORPUS_RECORD=true`, unless the environment says whether to. With `--tries` and no
//! `--for` it's one round of that many tries, untimed, so the count decides; what a failure kept
//! from running, as Maven leaves out the modules that depend on one that failed, runs in another.
//! After each round it reads the events the round wrote: a property that failed is in no round after it, and
//! the others' shares grow. It isn't coverage-guided, and says so on its first line, and why.

use std::io::Write as _;
use std::path::Path;
use std::time::{Duration, Instant, SystemTime};

use crate::select::{Known, Named};
use proptastic_files::events::{self, Event};
use proptastic_files::manifest::Property;
use proptastic_files::time;
use proptastic_hosts::process::{self, Output, Variable};
use proptastic_hosts::{Host, Module};

use super::already::Already;
use super::live::{Live, Now};
use super::opening::{self, Search};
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
        let searching = opening::searching(plan, plan.chosen.len(), Search::Rounds);
        let _ = writeln!(std::io::stderr(), "{searching}");
    }
    let mut searched = Searched {
        notes: vec![note],
        ..Searched::default()
    };
    let mut live = Live::new(plan.live, plan.budget).with_tab(plan.tab);
    let began = Instant::now();
    let mut seeds = Stream::of(plan.seed, 0);
    let mut left = plan.chosen.clone();
    let here = asked.environment.cwd.as_path();
    while !left.is_empty()
        && let Some(round) = next_round(plan, began.elapsed(), Duration::from_secs(1))
    {
        let searching = match round {
            Some(round) => format!("a round of {}", super::live::elapsed(round)),
            None => "a round".to_string(),
        };
        live.show(&Now {
            tries: searched.tries,
            searching,
            ..Now::default()
        });
        let round = Round {
            began: SystemTime::now(),
            time: round,
            seed: seeds.next_seed(),
        };
        let over = one_round(plan, (host, here), round, &mut left, &mut searched)?;
        if over || tastic_terminal::stopping() {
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

/// A round: when it began, its time, if it has one, and its seed.
#[derive(Debug, Clone, Copy)]
struct Round {
    began: SystemTime,
    time: Option<Duration>,
    seed: u64,
}

/// One `round` of the properties `left`, its command said as run from `here`, which leaves in it those to search in the next: whether
/// the search is over, by a find where the others don't go on past one, a build that failed by
/// itself, or, under `--tries` alone, each having been searched.
fn one_round(
    plan: &Plan<'_>,
    (host, here): (&dyn Host, &Path),
    round: Round,
    left: &mut Vec<&Known>,
    searched: &mut Searched,
) -> Result<bool, Failure> {
    let invocation = host.only(&pairs(left), &[], &[]);
    searched.ran = invocation.shown(here);
    let start = time::Instant::from_system(round.began)
        .ok_or_else(|| Code::Other.with("this computer's clock is before 1970."))?;
    let share = round
        .time
        .map(|time| time / u32::try_from(left.len().max(1)).unwrap_or(1));
    let round_variables = variables(plan, share, round.seed);
    let ran = process::run(&invocation, &round_variables, Output::Kept)
        .map_err(|error| Code::Other.with(format!("couldn't run {}: {error}", searched.ran)))?;
    let mut went = Went::default();
    went.hear(plan, left, start, searched);
    // A crash ends the process, so the tests after it said nothing.
    if !ran.passed() && !tastic_terminal::stopping() {
        let replay = Replay {
            began: round.began,
            start,
            variables: unarmed(round_variables),
        };
        let crashed = crash_found(plan, (host, here), &replay, &went.silent, searched);
        if crashed.is_empty() && went.passed.is_empty() && went.failed == 0 {
            searched.host_failed = Some(("the build failed in a round".to_string(), ran.tail));
            return Ok(true);
        }
        went.failed += crashed.len();
        went.silent.retain(|known| !crashed.contains(&known.1.id));
    }
    if plan.ends_with(searched) {
        return Ok(true);
    }
    if counted_once(plan) {
        // Those a failure kept from running are searched in a round of their own.
        *left = went.silent;
        return Ok(went.failed == 0);
    }
    *left = went.passed.into_iter().chain(went.silent).collect();
    Ok(false)
}

/// The properties `known`, as a host runs only them.
fn pairs<'a>(known: &[&'a Known]) -> Vec<(&'a Module, &'a Property)> {
    known
        .iter()
        .map(|(module, property)| (module, &property.property))
        .collect()
}

/// How a round went for each of its properties: those that passed, how many failed, and those
/// that said nothing.
#[derive(Default)]
struct Went<'a> {
    passed: Vec<&'a Known>,
    failed: usize,
    silent: Vec<&'a Known>,
}

impl<'a> Went<'a> {
    /// Adds what each of `ran` said since `start`.
    fn hear(
        &mut self,
        plan: &Plan<'_>,
        ran: &[&'a Known],
        start: time::Instant,
        searched: &mut Searched,
    ) {
        for known in ran {
            match heard(plan, (&known.0, &known.1), start, searched) {
                Heard::Passed => self.passed.push(known),
                Heard::Failed => self.failed += 1,
                Heard::Silent => self.silent.push(known),
            }
        }
    }
}

/// When a round's process ended with a property not heard: when it began, by the clock and as the
/// events stamp it, and the variables a crash's replay runs with.
struct Replay {
    began: SystemTime,
    start: time::Instant,
    variables: Vec<Variable>,
}

/// The `silent` properties a try of which crashed the round's process (S10, S18), as a trap ends a
/// Swift test's, and that the library reported as failures once the tests it crashed were run
/// again with `replay`'s variables: it sees the crash its running file marked, replays the try in
/// child processes, shrinks it there and saves it. Says so of each find in `searched`'s notes.
fn crash_found(
    plan: &Plan<'_>,
    (host, here): (&dyn Host, &Path),
    replay: &Replay,
    silent: &[&Known],
    searched: &mut Searched,
) -> Vec<String> {
    let places = host.crashed(replay.began);
    let crashed: Vec<&Known> = silent
        .iter()
        .copied()
        .filter(|(_, property)| place(property).is_some_and(|at| places.contains(&at)))
        .collect();
    if crashed.is_empty() {
        return Vec::new();
    }
    let invocation = host.only(&pairs(&crashed), &[], &[]);
    let shown = invocation.shown(here);
    if process::run(&invocation, &replay.variables, Output::Kept).is_err() {
        return Vec::new();
    }
    crashed
        .into_iter()
        .filter(|known| reported(plan, known, replay.start, &shown, searched))
        .map(|(_, property)| property.id.clone())
        .collect()
}

/// Whether `known` reported a failure since `start`, as the library does once it has replayed a
/// crash, run by `shown`: noted in `searched` when it's a find.
fn reported(
    plan: &Plan<'_>,
    known: &Known,
    start: time::Instant,
    shown: &str,
    searched: &mut Searched,
) -> bool {
    let finds = searched.found.len();
    let failed = heard(plan, (&known.0, &known.1), start, searched) == Heard::Failed;
    if searched.found.len() > finds {
        searched
            .notes
            .push(crash_said(&names::shown(&known.1), shown));
    }
    failed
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
    /// It passed: its search goes on.
    Passed,
    /// It failed, on a counterexample the search found or on one it already had: its search ends.
    Failed,
    /// It wrote no event since the round began.
    Silent,
}

/// What `property`, of `module`, said since `start`, its tries counted in `searched`, and what it
/// found there, or already failed on.
pub(super) fn heard(
    plan: &Plan<'_>,
    (module, property): (&Module, &Named),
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
        Some(Event::Failed(failed)) => {
            searched.tries += failed.tries.unwrap_or(0);
            if plan.before.had(&property.id, &failed) {
                searched.already.push(Already {
                    id: property.id.clone(),
                    name: names::shown(property),
                    said: failed.assertion.unwrap_or_default(),
                });
            } else {
                searched.found.push((property.id.clone(), failed.id));
            }
            Heard::Failed
        }
        _ => Heard::Silent,
    }
}

/// A round of `plan`'s variables: its `seed`, the tries, each property's budget when it has one,
/// and the corpus recorded, unless the environment says whether to.
pub(super) fn variables(plan: &Plan<'_>, share: Option<Duration>, seed: u64) -> Vec<Variable> {
    let set = |name: &str, value: String| Variable::Set(name.to_string(), value);
    let tries = plan
        .tries
        .map_or_else(|| UNLIMITED.to_string(), |tries| tries.to_string());
    let budget = match share {
        Some(share) => set(
            "PROPTASTIC_BUDGET",
            format!("{}ms", share.as_millis().max(100)),
        ),
        None => Variable::Removed("PROPTASTIC_BUDGET".to_string()),
    };
    let mut variables = vec![
        set("PROPTASTIC_COMMANDS", "proptastic".to_string()),
        Variable::Removed("PROPTASTIC_EVENTS".to_string()),
        set("PROPTASTIC_SEED", format!("{seed:#x}")),
        set("PROPTASTIC_TRIES", tries),
        budget,
    ];
    if plan.records {
        variables.push(recorded());
    }
    variables
}

/// The variable that has the library add what fails to its property's corpus.
pub(super) fn recorded() -> Variable {
    Variable::Set("PROPTASTIC_CORPUS_RECORD".to_string(), "true".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptastic_files::manifest::{Profile, Seeded};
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
            known: 0,
            budget,
            tries,
            workers: 1,
            seed: 0x5eed,
            cover: String::new(),
            records: true,
            before: Default::default(),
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
        let timed = variables(&plan(None, None), Some(Duration::from_secs(2)), 0x5eed);
        let set = |variables: &[Variable], name: &str| {
            variables.iter().find_map(|variable| match variable {
                Variable::Set(set, value) if set == name => Some(value.clone()),
                _ => None,
            })
        };
        assert_eq!(set(&timed, "PROPTASTIC_SEED").as_deref(), Some("0x5eed"));
        assert_eq!(set(&timed, "PROPTASTIC_BUDGET").as_deref(), Some("2000ms"));
        assert_eq!(set(&timed, "PROPTASTIC_TRIES").as_deref(), Some(UNLIMITED));
        assert!(timed.contains(&recorded()));
        let counted = Plan {
            records: false,
            ..plan(None, Some(50))
        };
        let counted = variables(&counted, None, 1);
        assert_eq!(set(&counted, "PROPTASTIC_CORPUS_RECORD"), None);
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
        let replayed = unarmed(variables(
            &plan(None, Some(50)),
            Some(Duration::from_secs(2)),
            0x5eed,
        ));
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
        let known = (module, property());
        let id = &known.1.id;
        let file: PathBuf = events::file(&dir, id);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let start = time::Instant::parse("2026-01-01T00:00:00.000Z").unwrap();
        let heard_of = |event: &str| {
            std::fs::write(&file, event).unwrap();
            let mut searched = Searched::default();
            let heard = heard(
                &plan(None, None),
                (&known.0, &known.1),
                start,
                &mut searched,
            );
            (heard, searched)
        };
        let late = "2999-01-01T00:00:00.000Z";
        let (silent, _) = heard_of(&failed("2025-01-01T00:00:00.000Z", r#","tries":3"#));
        assert_eq!(silent, Heard::Silent);
        let (over, searched) = heard_of(&failed(late, r#","tries":3,"id":"c0123abcd""#));
        assert_eq!(over, Heard::Failed);
        assert_eq!(searched.tries, 3);
        assert_eq!(
            searched.found,
            [(id.clone(), Some("c0123abcd".to_string()))]
        );
        for before in [
            r#","tries":3,"example":1"#,
            r#","tries":0"#,
            r#","tries":3,"fromCorpus":true"#,
        ] {
            let (over, searched) = heard_of(&failed(late, before));
            assert_eq!(over, Heard::Failed);
            assert_eq!(searched.found, []);
            let already = Already {
                id: id.clone(),
                name: "keeps".to_string(),
                said: "no".to_string(),
            };
            assert_eq!(searched.already, [already]);
        }
        std::fs::remove_dir_all(dir).ok();
    }

    /// The tests that start a process: the end-to-end tier.
    #[cfg(unix)]
    mod e2e;
}
