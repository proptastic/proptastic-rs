//! What a search over every state has found: each state, by its place, the order it was first told
//! in, and where each way on from it leads.
//!
//! A search of millions of ways keeps four bytes for each. States mostly go on alike, so their
//! ways' choices are kept once, as a tree: each step drawn stands after the one that raised to it,
//! and a state keeps the last step taken from it, which says all those before.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use proptastic_files::choices::Choice;

use crate::steps::LONGEST;

/// Where a way whose draw was discarded leads.
pub(super) const NOWHERE: u32 = u32::MAX >> 1;

/// Set on where a way leads when the run that took it went on from there.
const WENT_ON: u32 = 1 << 31;

/// How long a run may go on for: well under the 10 seconds after which one that waits is stuck.
const LONG: Duration = Duration::from_secs(1);

/// A state's ways on.
#[derive(Default)]
struct Ways {
    /// Where each way taken so far leads, in the order `.exhaustively()` runs a draw's values.
    to: Vec<u32>,
    /// The step the last way took, by its place in the tree; 0 before any.
    last: u32,
    /// Whether a run that went on failed on the next way, left for a run straight to it.
    left: bool,
}

/// A step in the tree: its choices, the step before it that raised to it, and the first found
/// after it, 0 for none.
struct Step {
    choices: Box<[Choice]>,
    before: u32,
    after: u32,
}

/// The run being made: where it is, once it's reached the state it was sent to.
struct Walk {
    /// The state it's sent to, and how many steps lead there.
    sent: u32,
    lead: usize,
    /// Whether it may go on from there past the way it was sent to take.
    goes_on: bool,
    began: Option<Instant>,
    steps: usize,
    at: Option<u32>,
    /// Where the last way it took is from.
    from: Option<u32>,
    /// How many choices its steps so far drew.
    drew: usize,
    ways: u32,
}

/// How a run that was followed went.
pub(super) struct Walked {
    /// Whether it reached the state it was sent to.
    pub arrived: bool,
    /// How many ways it took.
    pub ways: u32,
}

/// A way on from a state: the state, and which of its ways.
pub(super) type Way = (u32, usize);

pub(crate) struct Graph {
    states: Vec<Ways>,
    steps: Vec<Step>,
    /// The steps after a step but the first found.
    forks: HashMap<(u32, Box<[Choice]>), u32>,
    /// The runs made to visit, each way a run took counted as one, and the most there may be.
    runs: usize,
    most: usize,
    walk: Option<Walk>,
}

impl Graph {
    /// Nothing found but the state at the start, which `most` runs may go on from.
    pub(crate) fn new(most: usize) -> Self {
        let first = Step {
            choices: Box::default(),
            before: 0,
            after: 0,
        };
        Self {
            states: vec![Ways::default()],
            steps: vec![first],
            forks: HashMap::new(),
            runs: 0,
            most,
            walk: None,
        }
    }

    pub(super) fn len(&self) -> usize {
        self.states.len()
    }

    pub(super) fn runs(&self) -> usize {
        self.runs
    }

    /// Counts a run that took no way.
    pub(super) fn ran(&mut self) {
        self.runs += 1;
    }

    /// Whether as many runs were made as there may be.
    pub(super) fn spent(&self) -> bool {
        self.runs >= self.most
    }

    /// Where each way taken from `state` leads.
    pub(super) fn to(&self, state: u32) -> impl Iterator<Item = u32> + '_ {
        let ways = &self.states[state as usize].to;
        ways.iter().map(|to| to & !WENT_ON)
    }

    /// Where a way leads, if it was taken.
    pub(super) fn leads(&self, (state, way): Way) -> Option<u32> {
        let to = self.states[state as usize].to.get(way);
        to.map(|to| to & !WENT_ON)
    }

    /// The step each way taken from `state` took, in order.
    pub(super) fn steps(&self, state: u32) -> Vec<u32> {
        let mut at = self.states[state as usize].last;
        let mut steps = Vec::new();
        while at != 0 {
            steps.push(at);
            at = self.steps[at as usize].before;
        }
        steps.reverse();
        steps
    }

    /// The step a way took, if it was taken.
    pub(super) fn step(&self, (state, way): Way) -> Option<u32> {
        let ways = &self.states[state as usize];
        let past = ways.to.len().checked_sub(way + 1)?;
        Some((0..past).fold(ways.last, |at, _| self.steps[at as usize].before))
    }

    pub(super) fn choices(&self, step: u32) -> &[Choice] {
        &self.steps[step as usize].choices
    }

    /// Whether `state` has a way on that's yet to be taken.
    pub(super) fn goes_on(&self, state: u32) -> bool {
        let ways = &self.states[state as usize];
        let last = self.choices(ways.last);
        ways.to.is_empty() || last.iter().any(|choice| choice.value < choice.bound)
    }

    /// Adds the choices to ask `state`'s next way for to `asked`: its last way's, raised as
    /// [`next`](crate::exhaustive::next) raises them.
    pub(super) fn ask(&self, state: u32, asked: &mut Vec<Choice>) {
        let last = self.choices(self.states[state as usize].last);
        let raised = last.iter().rposition(|choice| choice.value < choice.bound);
        if let Some(at) = raised {
            asked.extend_from_slice(&last[..=at]);
            if let Some(raised) = asked.last_mut() {
                raised.value += 1;
            }
        }
    }

    /// The next way on from `state`, drawn as `step`, leads to `to`.
    pub(super) fn took(&mut self, state: u32, step: &[Choice], to: u32) {
        self.runs += 1;
        if to != NOWHERE && to as usize >= self.states.len() {
            self.states.resize_with(to as usize + 1, Ways::default);
        }
        let last = self.after(self.states[state as usize].last, step);
        let ways = &mut self.states[state as usize];
        ways.to.push(to);
        ways.last = last;
        ways.left = false;
    }

    /// The step drawn as `choices` after the step `before`, added to the tree if it's new.
    fn after(&mut self, before: u32, choices: &[Choice]) -> u32 {
        let first = self.steps[before as usize].after;
        if first != 0 && *self.steps[first as usize].choices == *choices {
            return first;
        }
        let new = u32::try_from(self.steps.len()).unwrap_or(u32::MAX);
        if first == 0 {
            self.steps[before as usize].after = new;
        } else {
            let found = *self.forks.entry((before, choices.into())).or_insert(new);
            if found != new {
                return found;
            }
        }
        self.steps.push(Step {
            choices: choices.into(),
            before,
            after: 0,
        });
        new
    }

    /// The next run is sent to `state`, `lead` steps in, and `goes_on` past the way it takes from
    /// there, or stops where it says.
    pub(super) fn follow(&mut self, state: u32, lead: usize, goes_on: bool) {
        self.walk = Some(Walk {
            sent: state,
            lead,
            goes_on,
            began: goes_on.then(Instant::now),
            steps: 0,
            at: (lead == 0).then_some(state),
            from: None,
            drew: 0,
            ways: 0,
        });
    }

    /// The run drew one step more, of `drawn`'s choices the last from `from`, past the flag that
    /// says it follows, and is at the state `place` gives, told whether the run could end
    /// there: the state it goes on from, if it does. Not once it `marked` a label, as it's then a run
    /// to count by itself.
    pub(super) fn stepped(
        &mut self,
        (drawn, from): (&[Choice], usize),
        marked: impl FnOnce() -> bool,
        place: impl FnOnce(bool) -> u32,
    ) -> Option<u32> {
        let walk = self.walk.as_mut()?;
        walk.steps += 1;
        walk.drew = drawn.len();
        if walk.steps <= walk.lead {
            if walk.steps == walk.lead {
                walk.at = Some(place(false)).filter(|at| *at == walk.sent);
            }
            return None;
        }
        let from_state = walk.at.filter(|_| walk.goes_on)?;
        let to = place(true);
        (walk.at, walk.from) = (Some(to), Some(from_state));
        walk.ways += 1;
        let long = walk.began.is_some_and(|began| took_long(began.elapsed()));
        let stops = marked() || long || walk.steps == LONGEST;
        self.took(from_state, &drawn[from..], to);
        if stops || self.spent() || self.states[to as usize].left || !self.goes_on(to) {
            if let Some(walk) = &mut self.walk {
                walk.goes_on = false;
            }
            return None;
        }
        if let Some(last) = self.states[from_state as usize].to.last_mut() {
            *last |= WENT_ON;
        }
        Some(to)
    }

    /// The run that was followed, if one was, ended: its last draw discarded, all it had drawn
    /// `discarded`, or not.
    pub(super) fn ended(&mut self, discarded: Option<&[Choice]>) -> Option<Walked> {
        let mut walk = self.walk.take()?;
        if let (true, Some(at), Some(step)) = (walk.goes_on, walk.at, discarded) {
            let step = step.get(walk.drew + 1..).unwrap_or_default();
            self.took(at, step, NOWHERE);
            walk.ways += 1;
        }
        Some(walk.ended())
    }

    /// The run that was followed, if one was, failed: where it took a way first, the one it failed
    /// on is left for a run straight to it, which takes the fewest steps.
    pub(super) fn failed(&mut self) -> Option<Walked> {
        let walk = self.walk.take()?;
        if let (Some(at), Some(from)) = (walk.at, walk.from) {
            self.states[at as usize].left = true;
            if let Some(last) = self.states[from as usize].to.last_mut() {
                *last &= !WENT_ON;
            }
        }
        Some(walk.ended())
    }

    /// The ways the run that took `way` took before it, from the state it was sent to: `order`
    /// says which states runs were sent to, in turn. None for a way not taken.
    pub(super) fn before(
        &self,
        mut order: impl Iterator<Item = u32>,
        way: Way,
    ) -> Option<(u32, Vec<Way>)> {
        let mut taken = vec![0_usize; self.states.len()];
        order.find_map(|sent| Some((sent, self.sent(sent, &mut taken, way)?)))
    }

    /// The ways the run that took `way` took before it, if it was sent to `state`.
    fn sent(&self, state: u32, taken: &mut [usize], way: Way) -> Option<Vec<Way>> {
        while taken[state as usize] < self.states[state as usize].to.len() {
            let (run, found) = self.again(state, taken, way);
            if found {
                return Some(run);
            }
        }
        None
    }

    /// The ways of the next run sent to `state`, each state's first `taken` having been taken
    /// before it: all of them, or those before `way` once it's found.
    fn again(&self, state: u32, taken: &mut [usize], way: Way) -> (Vec<Way>, bool) {
        let (mut at, mut run) = (state, Vec::new());
        loop {
            let next = (at, taken[at as usize]);
            if next == way {
                return (run, true);
            }
            let to = self.states[at as usize].to.get(next.1);
            let to = to.copied().unwrap_or_default();
            taken[at as usize] += 1;
            run.push(next);
            if to & WENT_ON == 0 {
                return (run, false);
            }
            at = to & !WENT_ON;
        }
    }
}

/// Whether a run that has gone on for `walked` has for as long as it may.
fn took_long(walked: Duration) -> bool {
    walked > LONG
}

impl Walk {
    fn ended(&self) -> Walked {
        Walked {
            arrived: self.at.is_some(),
            ways: self.ways,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(value: u64) -> Vec<Choice> {
        vec![Choice { value, bound: 2 }]
    }

    /// A graph of a run sent to the start, which took its first way to state 1, and whether it goes
    /// on from there, `long` where it had gone on for longer than it may.
    fn walked(most: usize, marked: bool, long: bool) -> (Graph, bool) {
        let mut graph = Graph::new(most);
        graph.follow(0, 0, true);
        if long {
            let walk = graph.walk.as_mut().unwrap();
            walk.began = Instant::now().checked_sub(LONG * 2);
        }
        let on = graph.stepped((&step(0), 0), || marked, |_| 1);
        (graph, on == Some(1))
    }

    #[test]
    fn a_walk_goes_on_until_it_marks_a_label_or_takes_too_long_or_the_runs_are_spent() {
        assert!(walked(9, false, false).1);
        assert!(!walked(9, true, false).1);
        assert!(!walked(9, false, true).1);
        assert!(!walked(1, false, false).1);
    }

    #[test]
    fn a_walk_takes_as_many_steps_as_a_run_may() {
        let mut graph = Graph::new(99);
        graph.follow(0, 0, true);
        let mut on = || graph.stepped((&step(0), 0), || false, |_| 1);
        assert_eq!(on(), Some(1));
        let mut on = |way| graph.stepped((&step(way), 0), || false, |_| way as u32 + 2);
        assert!((1..LONGEST as u64 - 1).all(|way| on(way).is_some()));
        assert_eq!(on(LONGEST as u64), None);
    }

    #[test]
    fn a_walk_goes_on_for_a_second() {
        assert!(!took_long(LONG));
        assert!(took_long(LONG + Duration::from_nanos(1)));
    }

    /// Where a graph's run sent to state 1, `lead` steps in, says it arrived, having been at each
    /// state of `passing` in turn.
    fn arrived(lead: usize, passing: &[u32]) -> bool {
        let mut graph = Graph::new(9);
        graph.took(0, &step(0), 1);
        graph.follow(1, lead, true);
        for state in passing {
            graph.stepped((&step(0), 0), || false, |_| *state);
        }
        graph.ended(None).unwrap().arrived
    }

    #[test]
    fn a_run_arrives_where_its_lead_ends_at_the_state_it_was_sent_to() {
        assert!(arrived(2, &[0, 1]));
        assert!(!arrived(2, &[1, 0]));
        // It ended before its lead did.
        assert!(!arrived(2, &[1]));
        assert!(!arrived(2, &[]));
    }

    #[test]
    fn a_walk_stops_at_a_state_left_for_a_shorter_run() {
        let (mut graph, _) = walked(9, false, false);
        graph.failed().unwrap();
        graph.follow(0, 0, true);
        let on = graph.stepped((&step(1), 0), || false, |_| 1);
        assert_eq!(on, None);
        assert_eq!(graph.ended(None).unwrap().ways, 1);
        // Taken by a run straight to it, it's as any other.
        graph.took(1, &step(0), 0);
        graph.follow(0, 0, true);
        assert_eq!(graph.stepped((&step(2), 0), || false, |_| 1), Some(1));
    }

    #[test]
    fn a_step_that_draws_nothing_is_a_way_too() {
        let mut graph = Graph::new(9);
        graph.took(0, &[], 0);
        assert_eq!(graph.steps(0).len(), 1);
        assert!(!graph.goes_on(0));
    }

    #[test]
    fn states_that_go_on_alike_share_their_steps() {
        let mut graph = Graph::new(99);
        for state in 0..3 {
            for value in 0..3 {
                graph.took(state, &step(value), state + 1);
            }
        }
        assert_eq!(graph.steps.len(), 1 + 3);
        // The first step after another is found without the map.
        assert!(graph.forks.is_empty());
        graph.took(3, &step(1), 4);
        graph.took(4, &step(1), 0);
        assert_eq!(graph.steps.len(), 1 + 3 + 1);
        assert_eq!(graph.forks.len(), 1);
        let taken = |way| graph.step((1, way)).map(|step| graph.choices(step));
        assert_eq!(taken(1), Some(&*step(1)));
        assert_eq!(taken(3), None);
        assert_eq!(graph.steps(1).len(), 3);
        assert!(!graph.goes_on(1) && graph.goes_on(3));
    }

    #[test]
    fn the_run_that_took_a_way_is_the_one_sent_and_the_ways_before_it() {
        let (mut graph, _) = walked(9, false, false);
        graph.stepped((&step(0), 0), || false, |_| 0);
        graph.stepped((&step(1), 0), || false, |_| 1);
        let walked = graph.failed().unwrap();
        assert_eq!((walked.arrived, walked.ways), (true, 3));
        // The way it failed on is taken by a run straight to it.
        graph.took(0, &step(2), 1);
        graph.took(1, &step(1), 1);
        let before = |way| graph.before([0, 1].into_iter(), way);
        assert_eq!(before((0, 1)), Some((0, vec![(0, 0), (1, 0)])));
        assert_eq!(before((0, 2)), Some((0, vec![])));
        assert_eq!(before((1, 1)), Some((1, vec![])));
        assert_eq!(before((1, 2)), None);
    }
}
