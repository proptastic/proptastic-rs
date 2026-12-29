//! Every state a small stateful model reaches, for `.in_every_state(…)` (decision 223): from each
//! state's shortest run, every way to take one step more, breadth first, each run taken from the
//! start. A run that ends in a state not seen before is that state's shortest. States are told
//! apart by what the test's function gives, so once they've all been visited, each further run
//! that reached a state goes one step on too: it must go on as the first did, or what the function
//! gives leaves something out.
//!
//! Past [`MOST`] runs, a run walks on: having taken the way it was sent to take, it takes the next
//! one not yet taken from wherever that led, and so on, so a way costs about a step, not a run
//! from the start (decision 225). What's visited, in which order, is the same: a state's shortest
//! run is still the first way to it, breadth first, and a failure on a walk is left for the
//! shortest run to meet.

use std::cell::{LazyCell, RefCell};
use std::collections::HashMap;
use std::fmt::Debug;
use std::hash::Hash;
use std::rc::Rc;

use proptastic_files::choices::{Choice, Choices};

use crate::Source;
use crate::attempt::{Failure, Outcome};
use crate::exhaustive::{MOST, next};
use crate::run::{counted, grouped};
use crate::statistics;
use crate::steps::{LONGEST, Taken};

mod graph;
mod stopped;

use graph::{Graph, NOWHERE, Walked, Way};
pub(crate) use stopped::Stopped;

/// What a stateful test's play tells of the state its steps ended at.
pub(crate) trait Ends<S> {
    fn ended(&self, state: &S, taken: Vec<Taken>);

    /// A run that's followed took one step more, drawn from the choice `from` on, and is at
    /// `state`: has `source` draw another where it goes on.
    fn stepped(&self, state: &S, source: &mut Source, from: usize);

    /// The states told.
    fn places(self: Rc<Self>) -> Rc<dyn Places>;
}

/// The states runs ended at, each by its place: 0 for the first told, and so on.
pub(crate) trait Places {
    /// Forgets every state.
    fn forget(&self);

    /// The place of the state the last run ended at, a new one for a state not seen before; none
    /// when it didn't end, as one whose draw was discarded, or once it's been asked.
    fn place(&self) -> Option<usize>;

    /// The state at `place`, as a failure shows it.
    fn text(&self, place: usize) -> String;

    /// The steps the last run took, as a failure shows them.
    fn taken(&self) -> Vec<String>;

    /// What the runs have found, which a run that walks on adds to.
    fn graph(&self) -> &RefCell<Graph>;
}

/// The states runs end at, told apart by the key `of` gives.
pub(crate) struct Keys<S, K> {
    of: Box<dyn Fn(&S) -> K>,
    last: RefCell<Option<K>>,
    taken: RefCell<Vec<Taken>>,
    places: RefCell<HashMap<K, usize>>,
    graph: RefCell<Graph>,
}

impl<S, K> Keys<S, K> {
    pub(crate) fn new(of: impl Fn(&S) -> K + 'static) -> Rc<Self> {
        Rc::new(Self {
            of: Box::new(of),
            last: RefCell::default(),
            taken: RefCell::default(),
            places: RefCell::default(),
            graph: RefCell::new(Graph::new(0)),
        })
    }
}

impl<S: 'static, K: Eq + Hash + Debug + 'static> Ends<S> for Keys<S, K> {
    fn ended(&self, state: &S, taken: Vec<Taken>) {
        *self.last.borrow_mut() = Some((self.of)(state));
        *self.taken.borrow_mut() = taken;
    }

    fn stepped(&self, state: &S, source: &mut Source, from: usize) {
        let place = |ends: bool| {
            // On its way to where it's sent, the run hasn't ended here, so marks nothing.
            let key = if ends {
                (self.of)(state)
            } else {
                statistics::unmarked(|| (self.of)(state))
            };
            let mut places = self.places.borrow_mut();
            let next = places.len();
            *places.entry(key).or_insert(next) as u32
        };
        let mut graph = self.graph.borrow_mut();
        if let Some(state) = graph.stepped((source.so_far(), from), statistics::marked, place) {
            source.goes_on(|asked| graph.ask(state, asked));
        }
    }

    fn places(self: Rc<Self>) -> Rc<dyn Places> {
        self
    }
}

impl<S, K: Eq + Hash + Debug> Places for Keys<S, K> {
    fn forget(&self) {
        self.places.borrow_mut().clear();
    }

    fn place(&self) -> Option<usize> {
        let key = self.last.borrow_mut().take()?;
        let mut places = self.places.borrow_mut();
        let next = places.len();
        Some(*places.entry(key).or_insert(next))
    }

    fn text(&self, place: usize) -> String {
        let places = self.places.borrow();
        let found = places.iter().find(|(_, at)| **at == place);
        found.map_or_else(String::new, |(key, _)| crate::source_form::said(key))
    }

    fn taken(&self) -> Vec<String> {
        let taken = self.taken.borrow();
        taken.iter().map(|step| step.said().shown.flat()).collect()
    }

    fn graph(&self) -> &RefCell<Graph> {
        &self.graph
    }
}

/// A run to a state: the choices up to where its steps end, and how many steps those are.
#[derive(Debug, Clone, Default)]
struct Reaching {
    choices: Vec<Choice>,
    steps: usize,
}

/// How a state is first reached: `step` from the state at the place before, in the fewest steps.
struct First {
    state: u32,
    before: usize,
    way: usize,
    step: u32,
    steps: usize,
}

/// A way a run takes, and the step it takes it with, by its place in the graph's tree.
type Leg = (Way, u32);

/// One step more being taken after another run to a state, `path` the ways it takes to get there:
/// the next step's choices to raise, and the ways counted so far.
struct Onward {
    state: u32,
    path: Vec<Leg>,
    from: Reaching,
    step: Vec<Choice>,
    ways: usize,
}

/// Where a search is.
enum At {
    /// No step taken: the state at the start, which a second run must reach again.
    Start {
        again: bool,
    },
    /// Each way on from the shortest run to the state at a place of the order.
    Visiting(usize),
    /// Each way on from another run to a state, of `others` in the order they're compared.
    Comparing {
        onward: Onward,
        other: usize,
    },
    /// The ways of a run that didn't reach the state they led to before, each run to, in turn.
    Retracing(Retrace),
    /// The two runs that went on differently, the first taken again to be shown, then the other.
    Showing(Unlike),
    /// The run a walk failed on, which no shorter run did, again: how the property ends.
    Breaking,
    Done,
}

/// A run being retraced: its ways, how many are run to next, and where the search goes on if each
/// leads where it did.
struct Retrace {
    path: Vec<Leg>,
    ways: usize,
    then: Box<At>,
}

/// A run to a state, and the step it goes on from there with, none where it can't take it.
type Going = (Reaching, Option<Vec<Choice>>);

/// A way on, the step a state's first run takes by it, and the one another run to it takes: none
/// where it has no such step.
type Differs = (Way, Option<Vec<Choice>>, Option<Vec<Choice>>);

/// Two runs to one state that go on from it differently, run again to be shown: each with the step
/// they differ at; what's left to run; and what ran.
struct Unlike {
    state: u32,
    runs: [Going; 2],
    /// The run that did go on as the first of the two is said to, and where it led, where that
    /// one, the state's shortest, may not.
    longer: Option<(Reaching, Option<u32>)>,
    left: Vec<Vec<Choice>>,
    shown: Vec<(Vec<String>, Option<usize>)>,
}

impl Unlike {
    fn new(state: u32, runs: [Going; 2], longer: Option<(Reaching, Option<u32>)>) -> Self {
        let mut left: Vec<Vec<Choice>> = runs.iter().flat_map(going).collect();
        left.reverse();
        Self {
            state,
            runs,
            longer,
            left,
            shown: Vec::new(),
        }
    }

    /// Where the first run, shown, went on another way than it's said to, has the longer one that
    /// did take its place.
    fn lengthened(&mut self, drawn: &Choices) {
        if self.shown.len() < 2 {
            return;
        }
        let Some((longer, to)) = self.longer.take() else {
            return;
        };
        let (from, step) = &mut self.runs[0];
        let asked = from.then(step.as_deref().unwrap_or_default());
        let values = |choices: &[Choice]| choices.iter().map(|c| c.value).collect::<Vec<_>>();
        let ended = self.shown.iter().map(|(_, to)| *to);
        let went = ended.eq([Some(self.state as usize), to.map(|to| to as usize)])
            && values(drawn.choices()).starts_with(&values(&asked));
        if !went {
            *from = longer;
            self.shown.clear();
            self.left.extend(going(&self.runs[0]).into_iter().rev());
        }
    }
}

/// The runs that show how one goes on: to where it does, then with the step it takes.
fn going((from, step): &Going) -> Vec<Vec<Choice>> {
    let with = step.as_ref().map(|step| from.then(step));
    std::iter::once(from.choices.clone()).chain(with).collect()
}

/// A state not yet in the order.
const UNPLACED: usize = usize::MAX;

/// A search over every state.
pub(crate) struct Search {
    places: Rc<dyn Places>,
    most: usize,
    at: At,
    /// The states in the order the fewest steps reach them, and where each is in it.
    order: Vec<First>,
    placed: Vec<usize>,
    /// The shortest run to the state being gone on from.
    from: Reaching,
    /// After how many runs they walk on, and whether one has.
    walks_after: usize,
    walked: bool,
    /// The first failure of a walk on a way past its first, which the shortest run to it may not
    /// meet.
    broke: Option<(Choices, Failure)>,
    /// The other runs to compare: where the state they reach is in the order, then the state and
    /// way they're by; how many there are in all, how many were compared, and in how many runs.
    others: Vec<(usize, Way)>,
    every_other: usize,
    compared: usize,
    runs: usize,
}

impl Search {
    /// A search that makes at most `most` runs to visit the states, and as many to
    /// compare, up to [`MOST`]: the other runs grow with the ways on squared, so a search given more
    /// to visit would spend far longer comparing.
    pub(crate) fn of_at_most(places: Rc<dyn Places>, most: usize) -> Self {
        places.forget();
        *places.graph().borrow_mut() = Graph::new(most);
        let start = First {
            state: 0,
            before: 0,
            way: 0,
            step: 0,
            steps: 0,
        };
        Self {
            places,
            most,
            at: At::Start { again: false },
            order: vec![start],
            placed: vec![0],
            from: Reaching::default(),
            walks_after: MOST,
            walked: false,
            broke: None,
            others: Vec::new(),
            every_other: 0,
            compared: 0,
            runs: 0,
        }
    }

    /// This search, its runs walking on after `runs` of them.
    #[cfg(test)]
    pub(crate) fn walking_after(self, runs: usize) -> Self {
        Self {
            walks_after: runs,
            ..self
        }
    }

    /// The other runs it compares, each the state's place and which of its others.
    #[cfg(test)]
    pub(crate) fn to_compare(&self) -> Vec<(usize, usize)> {
        let mut seen = HashMap::new();
        let nth = |to| {
            let nth = seen.entry(to).or_insert(0);
            *nth += 1;
            (to, *nth - 1)
        };
        self.others.iter().map(|&(to, _)| to).map(nth).collect()
    }

    /// The next run's choices; none once every state has been visited and compared.
    pub(crate) fn next(&self) -> Option<Choices> {
        let choices = match &self.at {
            At::Start { .. } => Vec::new(),
            At::Visiting(place) => {
                let mut choices = self.from.then(&[]);
                let graph = self.places.graph().borrow();
                graph.ask(self.order[*place].state, &mut choices);
                choices
            }
            At::Comparing { onward, .. } => onward.from.then(&onward.step),
            At::Retracing(retrace) => self.along(&retrace.path[..retrace.ways]).choices,
            At::Showing(unlike) => unlike.left.last().cloned().unwrap_or_default(),
            At::Breaking => return self.broke.as_ref().map(|(choices, _)| choices.clone()),
            At::Done => return None,
        };
        Some(Choices::from(choices))
    }

    /// Follows the next run where it needs to be, as it's drawn as it goes: once it may walk on,
    /// `may` saying nothing else needs each run to take one way, and from then on, as a state's
    /// shortest run is then put together from others' steps. Whether it's followed.
    pub(crate) fn follows(&mut self, may: bool) -> bool {
        let mut graph = self.places.graph().borrow_mut();
        let walks = may && graph.runs() >= self.walks_after;
        let (state, lead, walks) = match &self.at {
            At::Visiting(place) if walks || self.walked => {
                (self.order[*place].state, self.from.steps, walks)
            }
            At::Comparing { onward, .. } if self.walked => (onward.state, onward.from.steps, false),
            _ => return false,
        };
        self.walked = true;
        graph.follow(state, lead, walks);
        true
    }

    /// Whether there's nothing left to run.
    pub(crate) fn done(&self) -> bool {
        matches!(self.at, At::Done)
    }

    /// The run of `drawn` passed, or its draw was discarded: chooses the next. How many ways past
    /// its first it took, each a run of its own to count.
    pub(crate) fn went(&mut self, drawn: &Choices) -> Result<u32, Stopped> {
        let to = self.places.place();
        let walked = self.walk_ended(drawn, to);
        let ways = walked.as_ref().map_or(0, |walked| walked.ways);
        let at = std::mem::replace(&mut self.at, At::Done);
        let strays = walked.is_some_and(|walked| !walked.arrived);
        let went = match at {
            At::Visiting(_) | At::Comparing { .. } if strays => {
                self.strayed(at);
                Ok(())
            }
            At::Start { again } => self.started(again, to),
            At::Visiting(place) => {
                if ways == 0 {
                    self.visited(place, drawn.choices(), to);
                }
                self.go_on(place)
            }
            At::Comparing { onward, other } => self.alike(onward, other, drawn.choices(), to),
            At::Retracing(retrace) => self.retraced(retrace, to),
            At::Showing(unlike) => self.showed(unlike, drawn, to),
            At::Breaking | At::Done => Ok(()),
        };
        went.map(|()| ways.saturating_sub(1))
    }

    /// The run of `drawn` failed with `failure`: how many ways it took first, where it was on its
    /// way past those it was sent to take, so the failure is left for a shorter run to meet; none
    /// where it's how the property ends.
    pub(crate) fn failed(&mut self, drawn: &Choices, failure: &Failure) -> Option<u32> {
        let walked = self.places.graph().borrow_mut().failed()?;
        if walked.ways > 0 {
            let broke = || (drawn.clone(), failure.clone());
            self.broke.get_or_insert_with(broke);
            return Some(walked.ways);
        }
        None
    }

    /// Goes on after a run that [`failed`](Self::failed) past the way it was sent to take.
    pub(crate) fn left(&mut self) -> Result<(), Stopped> {
        match self.at {
            At::Visiting(place) => self.go_on(place),
            _ => Ok(()),
        }
    }

    /// `outcome`, but where the run was a walk's failure, made again, that failure: a run did fail,
    /// though it passes now.
    pub(crate) fn broken(&mut self, outcome: Outcome) -> Outcome {
        match (&self.at, &outcome) {
            (At::Breaking, Outcome::Passed | Outcome::Discarded(_)) => {
                let broke = self.broke.take();
                broke.map_or(outcome, |(_, failure)| Outcome::Failed(failure))
            }
            _ => outcome,
        }
    }

    /// Ends the search before it's done, its budget spent: whether a walk failed, so that failure
    /// is still to be made again.
    pub(crate) fn breaks(&mut self) -> bool {
        if self.broke.is_some() {
            self.at = At::Breaking;
        }
        self.broke.is_some()
    }

    /// How the run just made went, if it was followed.
    fn walk_ended(&self, drawn: &Choices, to: Option<usize>) -> Option<Walked> {
        self.places
            .graph()
            .borrow_mut()
            .ended(to.is_none().then_some(drawn.choices()))
    }

    /// The run of no steps, taken twice: both must end in one state.
    fn started(&mut self, again: bool, to: Option<usize>) -> Result<(), Stopped> {
        self.places.graph().borrow_mut().ran();
        if to == Some(1) {
            return Err(Stopped::NeverEqual {
                first: self.places.text(0),
                again: self.places.text(1),
            });
        }
        if again {
            self.go_on(0)
        } else {
            self.at = At::Start { again: true };
            Ok(())
        }
    }

    /// The next way on from the state at `place` ended at `to`.
    fn visited(&mut self, place: usize, drawn: &[Choice], to: Option<usize>) {
        let step = self.from.took(drawn, to.is_some());
        let to = to.map_or(NOWHERE, |to| to as u32);
        let mut graph = self.places.graph().borrow_mut();
        graph.took(self.order[place].state, step, to);
    }

    /// Goes on from the state at `place` while it has ways left to take, then from the next that
    /// has, or, once there's none, to compare the other runs.
    fn go_on(&mut self, mut place: usize) -> Result<(), Stopped> {
        while self.goes_nowhere(place) {
            self.place_from(place);
            place += 1;
            let Some(first) = self.order.get(place) else {
                self.visited_all();
                return Ok(());
            };
            if first.steps == LONGEST {
                return self.too_many(place, true);
            }
            self.from = self.along(&self.path(place));
        }
        if self.places.graph().borrow().spent() {
            return self.too_many(place, false);
        }
        self.at = At::Visiting(place);
        Ok(())
    }

    /// Compares the other runs, every state visited, unless a walk failed, as that's how it ends.
    fn visited_all(&mut self) {
        if !self.breaks() {
            self.find_others();
            self.compare(0);
        }
    }

    /// Whether every way on from the state at `place` was taken.
    fn goes_nowhere(&self, place: usize) -> bool {
        let graph = self.places.graph().borrow();
        !graph.goes_on(self.order[place].state)
    }

    /// Puts each state first reached from the state at `place` next in the order.
    fn place_from(&mut self, place: usize) {
        let graph = self.places.graph().borrow();
        self.placed.resize(graph.len(), UNPLACED);
        let First { state, steps, .. } = self.order[place];
        let taken = LazyCell::new(|| graph.steps(state));
        for (way, to) in graph.to(state).enumerate() {
            if to == NOWHERE || self.placed[to as usize] != UNPLACED {
                continue;
            }
            self.placed[to as usize] = self.order.len();
            self.order.push(First {
                state: to,
                before: place,
                way,
                step: taken[way],
                steps: steps + 1,
            });
        }
    }

    /// The ways the shortest run to the state at `place` takes.
    fn path(&self, mut place: usize) -> Vec<Leg> {
        let mut path = Vec::with_capacity(self.order[place].steps);
        while place != 0 {
            let first = &self.order[place];
            path.push(((self.order[first.before].state, first.way), first.step));
            place = first.before;
        }
        path.reverse();
        path
    }

    /// The run that takes the ways of `path`.
    fn along(&self, path: &[Leg]) -> Reaching {
        let graph = self.places.graph().borrow();
        let mut choices = Vec::new();
        for &(_, step) in path {
            choices.push(Choice { value: 1, bound: 1 });
            choices.extend_from_slice(graph.choices(step));
        }
        Reaching {
            choices,
            steps: path.len(),
        }
    }

    /// It ran out going on from the state at `place`: what it found, each state as few steps in as
    /// the ways taken so far reach it. A walk that failed is how it ends instead.
    fn too_many(&mut self, mut place: usize, steps: bool) -> Result<(), Stopped> {
        if self.breaks() {
            return Ok(());
        }
        while place < self.order.len() {
            self.place_from(place);
            place += 1;
        }
        Err(Stopped::TooMany {
            states: self.order.len(),
            furthest: self.furthest(),
            most: self.most,
            steps,
        })
    }

    /// The other runs to a state, each state's first, then each state's second, and so on, as many
    /// as there could be runs for.
    fn find_others(&mut self) {
        let most = self.most.min(MOST);
        let mut counts = vec![0_usize; self.order.len()];
        self.each_other(|to, _| counts[to] += 1);
        self.every_other = counts.iter().sum();
        // The fewest from each state that make as many as there are runs for.
        let (mut rounds, mut enough) = (0, 0);
        while enough < most.min(self.every_other) {
            enough += counts.iter().filter(|&&count| count > rounds).count();
            rounds += 1;
        }
        let mut seen = vec![0_usize; self.order.len()];
        let mut others = Vec::with_capacity(enough);
        self.each_other(|to, way| {
            if seen[to] < rounds {
                others.push((seen[to], to, way));
            }
            seen[to] += 1;
        });
        // Of one state's, as they were found: no two are as many in.
        others.sort_unstable_by_key(|&(nth, to, _)| (nth, to));
        self.others = others.into_iter().map(|(_, to, way)| (to, way)).collect();
    }

    /// Tells `found` of each way that isn't the first to where it leads: where that is in the
    /// order, and the way. One 50 steps in can't be gone on from.
    fn each_other(&self, mut found: impl FnMut(usize, Way)) {
        let graph = self.places.graph().borrow();
        let short = |first: &&First| first.steps + 1 < LONGEST;
        for (place, first) in self.order.iter().enumerate().filter(|(_, f)| short(f)) {
            let led = graph.to(first.state).enumerate();
            for (way, to) in led.filter(|(_, to)| *to != NOWHERE) {
                let to = self.placed[to as usize];
                let reached = &self.order[to];
                let other = to == 0 || (reached.before, reached.way) != (place, way);
                other.then(|| found(to, (first.state, way)));
            }
        }
    }

    /// Goes on from the `other`th of the other runs, if there is one and there are runs left.
    fn compare(&mut self, other: usize) {
        self.compared = other;
        self.at = match self.others.get(other) {
            Some(&(to, way)) if self.runs < self.most.min(MOST) => {
                let mut path = self.path(self.placed[way.0 as usize]);
                let step = self.places.graph().borrow().step(way);
                path.push((way, step.unwrap_or_default()));
                At::Comparing {
                    onward: Onward {
                        state: self.order[to].state,
                        from: self.along(&path),
                        path,
                        step: Vec::new(),
                        ways: 0,
                    },
                    other,
                }
            }
            _ => At::Done,
        };
    }

    /// One way on from another run to a state ended at `to`: it must be the way the first run to
    /// that state went.
    fn alike(
        &mut self,
        mut onward: Onward,
        other: usize,
        drawn: &[Choice],
        to: Option<usize>,
    ) -> Result<(), Stopped> {
        self.runs += 1;
        let step = onward.from.took(drawn, to.is_some());
        let following = next(step);
        if let Some(unlike) = self.differ(&onward, step, following.as_deref(), to) {
            self.at = At::Showing(unlike);
            return Ok(());
        }
        match following {
            Some(step) => {
                onward.ways += 1;
                onward.step = step;
                self.at = At::Comparing { onward, other };
            }
            None => self.compare(other + 1),
        }
        Ok(())
    }

    /// How another run to a state, whose `step` ended at `to` and is followed by `following`, goes
    /// on differently from the first, if it does. Its bounds may differ: a bound that matters
    /// gives one run a way the other hasn't.
    fn differ(
        &self,
        onward: &Onward,
        step: &[Choice],
        following: Option<&[Choice]>,
        to: Option<usize>,
    ) -> Option<Unlike> {
        let (way, one, another) = self.differs(onward, step, following, to)?;
        Some(self.unlike(way, one, (onward.from.clone(), another)))
    }

    /// The way on that the first differs at, its step there, and the other run's.
    fn differs(
        &self,
        onward: &Onward,
        step: &[Choice],
        following: Option<&[Choice]>,
        to: Option<usize>,
    ) -> Option<Differs> {
        let graph = self.places.graph().borrow();
        let way = (onward.state, onward.ways);
        let after = (onward.state, onward.ways + 1);
        let choices = |way: Way| graph.step(way).map(|step| graph.choices(step).to_vec());
        let one = choices(way).unwrap_or_default();
        let went = graph.leads(way) == Some(to.map_or(NOWHERE, |to| to as u32));
        let values = one.iter().map(|choice| choice.value);
        if !went || !values.eq(step.iter().map(|choice| choice.value)) {
            Some((way, Some(one), Some(step.to_vec())))
        } else if graph.leads(after).is_some() != following.is_some() {
            // Where the first has no more ways, its last says so.
            let way = graph.leads(after).map_or(way, |_| after);
            Some((way, choices(after), following.map(<[Choice]>::to_vec)))
        } else {
            None
        }
    }

    /// The first run to a state goes on by its `way`, with `step` or without it, and `another`
    /// differently.
    fn unlike(&self, way: Way, step: Option<Vec<Choice>>, another: Going) -> Unlike {
        let graph = self.places.graph().borrow();
        let shortest = self.along(&self.path(self.placed[way.0 as usize]));
        let order = self.order.iter().map(|first| first.state);
        let walk = graph.before(order, way).filter(|(_, run)| !run.is_empty());
        let longer = walk.map(|(sent, run)| {
            let mut path = self.path(self.placed[sent as usize]);
            let leg = |way| (way, graph.step(way).unwrap_or_default());
            path.extend(run.into_iter().map(leg));
            self.along(&path)
        });
        let to = graph.leads(way).filter(|to| *to != NOWHERE);
        let (one, longer) = match (longer, &step) {
            // Nothing the shortest run draws would say whether it has the step.
            (Some(longer), None) => (longer, None),
            (longer, _) => (shortest, longer.map(|longer| (longer, to))),
        };
        Unlike::new(way.0, [(one, step), another], longer)
    }

    /// The run sent from `at` didn't reach the state its ways led to: each is run to in turn, to
    /// find the first that leads elsewhere.
    fn strayed(&mut self, at: At) {
        self.ran(&at);
        let path = match &at {
            At::Visiting(place) => self.path(*place),
            At::Comparing { onward, .. } => onward.path.clone(),
            _ => Vec::new(),
        };
        self.at = At::Retracing(Retrace {
            path,
            ways: 1,
            then: Box::new(at),
        });
    }

    /// Counts a run that took none of the ways it was for.
    fn ran(&mut self, at: &At) {
        match at {
            At::Comparing { .. } => self.runs += 1,
            _ => self.places.graph().borrow_mut().ran(),
        }
    }

    /// The first ways of a run being retraced ended at `to`: where the last of them led elsewhere
    /// before, two runs to the state before it go on differently.
    fn retraced(&mut self, mut retrace: Retrace, to: Option<usize>) -> Result<(), Stopped> {
        self.ran(&retrace.then);
        let (way, step) = retrace.path[retrace.ways - 1];
        let led = self.places.graph().borrow().leads(way);
        if led != to.map(|to| to as u32) {
            let from = self.along(&retrace.path[..retrace.ways - 1]);
            let step = Some(self.places.graph().borrow().choices(step).to_vec());
            self.at = At::Showing(self.unlike(way, step.clone(), (from, step)));
            return Ok(());
        }
        if retrace.ways < retrace.path.len() {
            retrace.ways += 1;
            self.at = At::Retracing(retrace);
            return Ok(());
        }
        // Each led where it did this time, so it's sent again.
        match *retrace.then {
            At::Visiting(place) => self.go_on(place),
            At::Comparing { other, .. } if self.runs >= self.most.min(MOST) => {
                self.compare(other);
                Ok(())
            }
            then => {
                self.at = then;
                Ok(())
            }
        }
    }

    /// One of the runs that show how two went on differently ended at `to`.
    fn showed(
        &mut self,
        mut unlike: Unlike,
        drawn: &Choices,
        to: Option<usize>,
    ) -> Result<(), Stopped> {
        unlike.left.pop();
        let taken = to.map(|_| self.places.taken()).unwrap_or_default();
        unlike.shown.push((taken, to));
        unlike.lengthened(drawn);
        if !unlike.left.is_empty() {
            self.at = At::Showing(unlike);
            return Ok(());
        }
        let mut shown = unlike.shown.into_iter();
        let runs = unlike.runs.map(|(_, step)| {
            let (before, _) = shown.next().unwrap_or_default();
            let after = step.and_then(|_| shown.next());
            self.went_on(&before, after)
        });
        Err(Stopped::Unlike {
            state: self.places.text(unlike.state as usize),
            runs,
        })
    }

    /// A run of the steps `before`, then how one step more went: `put(1), then take() → 0`.
    fn went_on(&self, before: &[String], after: Option<(Vec<String>, Option<usize>)>) -> String {
        let then = match after {
            None => "has no such step to take".to_string(),
            Some((_, None)) => "a step whose draw is discarded".to_string(),
            Some((taken, Some(to))) => match taken.get(before.len()) {
                Some(step) => format!("{step} → {}", self.places.text(to)),
                None => "skips that step".to_string(),
            },
        };
        let before = if before.is_empty() {
            "no steps".to_string()
        } else {
            before.join(", ")
        };
        format!("{before}, then {then}")
    }

    fn furthest(&self) -> usize {
        self.order.last().map_or(0, |first| first.steps)
    }

    /// `the_desk_keeps_its_limit passed in every state: 90, the furthest 7 steps in`, and, where
    /// the runs for it ran out, how many of the other runs to a state were compared.
    pub(crate) fn passed(&self, name: &str) -> String {
        let states = grouped(self.order.len() as u64);
        let furthest = counted(self.furthest() as u64, "step", "steps");
        let compared = if self.compared < self.every_other {
            format!(
                " · {} of {} other runs to them compared",
                grouped(self.compared as u64),
                grouped(self.every_other as u64)
            )
        } else {
            String::new()
        };
        format!("{name} passed in every state: {states}, the furthest {furthest} in{compared}")
    }

    /// How many states it has visited, for a budget that ran out first.
    pub(crate) fn states(&self) -> usize {
        self.order.len()
    }
}

impl Reaching {
    /// This run's choices, then one step more, `step`.
    fn then(&self, step: &[Choice]) -> Vec<Choice> {
        let mut choices = self.choices.clone();
        choices.push(Choice { value: 1, bound: 1 });
        choices.extend(step);
        choices
    }

    /// The step a run one step longer took, of all it has `drawn`. A run that `ended` read a last
    /// choice saying no step follows, but at the longest there is; one whose draw was discarded
    /// stopped at the step.
    fn took<'a>(&self, drawn: &'a [Choice], ended: bool) -> &'a [Choice] {
        let stops = usize::from(ended && self.steps + 1 < LONGEST);
        &drawn[self.choices.len() + 1..drawn.len() - stops]
    }
}

#[cfg(test)]
mod tests;
