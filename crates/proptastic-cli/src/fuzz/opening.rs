//! fuzz's second line, after the one that says which search it runs: how many of the properties
//! it searches, and what ends each one's search, `fuzz: searching 6 of 214 properties, 5m each`.
//! A pattern or a `--skip` chooses properties nobody listed, so the count is how a person sees
//! that it chose what they meant.
//!
//! Each worker has the whole of `--for` for the properties dealt to it, so with more than one the
//! shares can differ, `15m to 30m each`. The host's rounds spend some of `--for` on the build, so
//! there it's `up to 5m each`. A share is what a property starts with: one that ends early leaves
//! its time to the others.

use std::time::Duration;

use super::{Plan, live};
use crate::summary::thousands;

/// Which search it is, as its shares go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Search {
    /// Coverage-guided, by this many workers.
    Guided(usize),
    /// In rounds, each property in every one.
    Rounds,
}

/// The line that says `plan` searches `count` properties, by `search`.
pub(super) fn searching(plan: &Plan<'_>, count: usize, search: Search) -> String {
    let ends = match (plan.budget, plan.tries) {
        (Some(budget), tries) => timed(budget, tries, count, search),
        (None, Some(tries)) => each(&tries_said(tries), count),
        (None, None) => until_stopped(count, search),
    };
    format!("fuzz: searching {}, {ends}", chosen(count, plan.known))
}

/// `6 of 214 properties`, `all 214 properties`, or `1 property` where there's no other.
fn chosen(count: usize, known: usize) -> String {
    let all = thousands(known as u64);
    match (count, known) {
        (1, 1) => "1 property".to_string(),
        _ if count == known => format!("all {all} properties"),
        _ => format!("{} of {all} properties", thousands(count as u64)),
    }
}

/// What ends each of `count` searches under `--for`, `budget`, and `--tries` where it's given.
fn timed(budget: Duration, tries: Option<u64>, count: usize, search: Search) -> String {
    let time = shares(budget, count, search);
    let tries = tries.map(tries_said);
    match (search, tries) {
        (Search::Guided(_), None) if count == 1 => format!("for {time}"),
        (Search::Guided(_), None) => each(&time, count),
        (Search::Guided(_), Some(tries)) => {
            let either = each(&format!("{tries} or {time}"), count);
            format!("{either}, whichever ends first")
        }
        (Search::Rounds, tries) => {
            let time = each(&format!("up to {time}"), count);
            tries.map_or(time.clone(), |tries| format!("{time}, {tries} a round"))
        }
    }
}

/// The time each of `count` properties has of `budget`: `5m`, or `15m to 30m` where some workers
/// have one more property than others.
fn shares(budget: Duration, count: usize, search: Search) -> String {
    let count = count.max(1);
    let (most, fewest) = match search {
        Search::Guided(workers) => {
            let workers = workers.clamp(1, count);
            (count.div_ceil(workers), count / workers)
        }
        Search::Rounds => (count, count),
    };
    let share = |among: usize| time(budget / u32::try_from(among).unwrap_or(u32::MAX));
    let (least, longest) = (share(most), share(fewest));
    if least == longest {
        least
    } else {
        format!("{least} to {longest}")
    }
}

/// With neither `--for` nor `--tries`: until the first find, `in turn` where they take turns.
fn until_stopped(count: usize, search: Search) -> String {
    let turns = match search {
        Search::Guided(workers) => count > workers,
        Search::Rounds => count > 1,
    };
    let turns = if turns { "in turn, " } else { "" };
    format!("{turns}until the first counterexample or Ctrl-C")
}

/// `limit`, and `each` where there's more than one property.
fn each(limit: &str, count: usize) -> String {
    if count == 1 {
        limit.to_string()
    } else {
        format!("{limit} each")
    }
}

fn tries_said(tries: u64) -> String {
    let noun = if tries == 1 { "try" } else { "tries" };
    format!("{} {noun}", thousands(tries))
}

/// A share as a person says it, `5m`, `5s` or `2.5s`, and no less than the tenth of a second a
/// search is given at least.
fn time(share: Duration) -> String {
    live::elapsed(share.max(Duration::from_millis(100))).replace(".0s", "s")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan(minutes: Option<u64>, tries: Option<u64>) -> Plan<'static> {
        Plan {
            chosen: Vec::new(),
            known: 214,
            budget: minutes.map(|minutes| Duration::from_secs(minutes * 60)),
            tries,
            workers: 1,
            seed: 0x5eed,
            cover: String::new(),
            records: true,
            before: Default::default(),
            live: live::Style::None,
            tab: false,
        }
    }

    const ONE: Search = Search::Guided(1);

    #[test]
    fn a_search_says_how_many_of_the_properties_it_searches() {
        let said = |count| searching(&plan(None, Some(5)), count, ONE);
        assert_eq!(said(6), "fuzz: searching 6 of 214 properties, 5 tries each");
        assert_eq!(said(1), "fuzz: searching 1 of 214 properties, 5 tries");
        assert_eq!(
            said(214),
            "fuzz: searching all 214 properties, 5 tries each"
        );
        assert_eq!(chosen(1, 1), "1 property");
        assert_eq!(chosen(1_000, 2_140), "1,000 of 2,140 properties");
    }

    #[test]
    fn the_time_each_has_is_its_share_of_its_workers() {
        let said = |count, search| {
            let line = searching(&plan(Some(30), None), count, search);
            line.split_once("properties, ").unwrap().1.to_string()
        };
        assert_eq!(said(6, ONE), "5m each");
        assert_eq!(said(1, ONE), "for 30m");
        assert_eq!(said(6, Search::Guided(3)), "15m each");
        // Four workers have two, two, one and one of the six.
        assert_eq!(said(6, Search::Guided(4)), "15m to 30m each");
        assert_eq!(said(6, Search::Guided(6)), "30m each");
        // Rounds run every property, however many workers were asked for, and build them too.
        assert_eq!(said(6, Search::Rounds), "up to 5m each");
        assert_eq!(said(1, Search::Rounds), "up to 30m");
    }

    #[test]
    fn tries_beside_a_time_end_a_search_or_a_round() {
        let said = |count, search| {
            let line = searching(&plan(Some(30), Some(10_000)), count, search);
            line.split_once("properties, ").unwrap().1.to_string()
        };
        assert_eq!(
            said(6, ONE),
            "10,000 tries or 5m each, whichever ends first"
        );
        assert_eq!(said(1, ONE), "10,000 tries or 30m, whichever ends first");
        assert_eq!(
            said(6, Search::Rounds),
            "up to 5m each, 10,000 tries a round"
        );
        assert_eq!(tries_said(1), "1 try");
    }

    #[test]
    fn without_an_end_they_take_turns_until_the_first_find() {
        let said = |count, search| {
            let line = searching(&plan(None, None), count, search);
            line.split_once("properties, ").unwrap().1.to_string()
        };
        let until = "until the first counterexample or Ctrl-C";
        assert_eq!(said(6, ONE), format!("in turn, {until}"));
        assert_eq!(said(6, Search::Rounds), format!("in turn, {until}"));
        assert_eq!(said(1, ONE), until);
        assert_eq!(said(1, Search::Rounds), until);
        assert_eq!(said(6, Search::Guided(6)), until);
    }

    #[test]
    fn a_share_is_said_as_a_person_says_it() {
        assert_eq!(time(Duration::from_secs(5)), "5s");
        assert_eq!(time(Duration::from_millis(2_500)), "2.5s");
        assert_eq!(time(Duration::from_secs(20)), "20s");
        assert_eq!(time(Duration::from_secs(90)), "1m30s");
        assert_eq!(time(Duration::from_millis(4)), "0.1s");
    }
}
