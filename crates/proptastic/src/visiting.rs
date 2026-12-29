//! Every state a small stateful model reaches, for `.in_every_state(…)` (decision 223): from each
//! state's shortest run, every way to take one step more, breadth first, each run taken from the
//! start. A run that ends in a state not seen before is that state's shortest. States are told
//! apart by what the test's function gives, so once they've all been visited, each further run
//! that reached a state goes one step on too: it must go on as the first did, or what the function
//! gives leaves something out.

use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt::Debug;
use std::hash::Hash;
use std::rc::Rc;

use proptastic_files::choices::{Choice, Choices};

use crate::exhaustive::{MOST, next};
use crate::report::{Fact, block};
use crate::run::{counted, grouped};
use crate::steps::{LONGEST, Taken};

/// What a stateful test's play tells of the state its steps ended at.
pub(crate) trait Ends<S> {
    fn ended(&self, state: &S, taken: Vec<Taken>);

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
}

/// The states runs end at, told apart by the key `of` gives.
pub(crate) struct Keys<S, K> {
    of: Box<dyn Fn(&S) -> K>,
    last: RefCell<Option<K>>,
    taken: RefCell<Vec<Taken>>,
    places: RefCell<HashMap<K, usize>>,
}

impl<S, K> Keys<S, K> {
    pub(crate) fn new(of: impl Fn(&S) -> K + 'static) -> Rc<Self> {
        Rc::new(Self {
            of: Box::new(of),
            last: RefCell::default(),
            taken: RefCell::default(),
            places: RefCell::default(),
        })
    }
}

impl<S: 'static, K: Eq + Hash + Debug + 'static> Ends<S> for Keys<S, K> {
    fn ended(&self, state: &S, taken: Vec<Taken>) {
        *self.last.borrow_mut() = Some((self.of)(state));
        *self.taken.borrow_mut() = taken;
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
}

/// A run to a state: the choices up to where its steps end, and how many steps those are.
#[derive(Debug, Clone, Default)]
struct Reaching {
    choices: Vec<Choice>,
    steps: usize,
}

/// A way to take one step more: its choices, and the place it ends at, none for a draw discarded.
struct Way {
    step: Vec<Choice>,
    to: Option<usize>,
}

/// A state reached: the shortest run to it, each way on from there, and the other runs to it, each
/// the place it goes on from and which of that state's ways it takes, as a search keeps many.
#[derive(Default)]
struct State {
    first: Reaching,
    ways: Vec<Way>,
    others: Vec<(usize, usize)>,
}

/// One step more being taken after a run to the state at `place`: the next step's choices to
/// raise, and the ways counted so far.
struct Onward {
    place: usize,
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
    /// Each way on from a state's shortest run.
    Visiting(Onward),
    /// Each way on from another run to a state, of `others` in the order they're compared.
    Comparing {
        onward: Onward,
        other: usize,
    },
    /// The two runs that went on differently, the first taken again to be shown, then the other.
    Showing(Unlike),
    Done,
}

/// Two runs to one state that go on from it differently, run again to be shown: each with the step
/// they differ at, none where the run can't take it; what's left to run; and what ran.
struct Unlike {
    place: usize,
    runs: [(Reaching, Option<Vec<Choice>>); 2],
    left: Vec<Vec<Choice>>,
    shown: Vec<(Vec<String>, Option<usize>)>,
}

impl Unlike {
    fn new(place: usize, runs: [(Reaching, Option<Vec<Choice>>); 2]) -> Self {
        let mut left: Vec<Vec<Choice>> = runs
            .iter()
            .flat_map(|(from, step)| {
                let with = step.as_ref().map(|step| from.then(step));
                std::iter::once(from.choices.clone()).chain(with)
            })
            .collect();
        left.reverse();
        Self {
            place,
            runs,
            left,
            shown: Vec::new(),
        }
    }
}

/// Why a search can't say it visited every state.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Stopped {
    /// Two runs of no steps end in states that aren't equal.
    NeverEqual { first: String, again: String },
    /// It ran out of runs, or of steps when `steps`, with states left to go on from.
    TooMany {
        states: usize,
        furthest: usize,
        most: usize,
        steps: bool,
    },
    /// Two runs reach a state, and go on from it differently: each as a failure shows it.
    Unlike { state: String, runs: [String; 2] },
}

impl Stopped {
    /// What the property `name` fails with, `width` wide.
    pub(crate) fn message(&self, name: &str, width: usize) -> String {
        let (header, facts, hint) = match self {
            Self::NeverEqual { first, again } => (
                format!("{name} failed: its state at the start isn't equal to itself"),
                vec![
                    Fact::new("one run", first.clone()),
                    Fact::new("another", again.clone()),
                ],
                "a run of no steps must always end in one state: give .in_every_state(…) what the \
                 next step depends on, and start each run the same"
                    .to_string(),
            ),
            Self::TooMany {
                states,
                furthest,
                most,
                steps,
            } => {
                let (limit, more) = if *steps {
                    (format!("the {LONGEST} steps a run may take"), "")
                } else {
                    let runs = format!("{} runs", grouped(*most as u64));
                    (runs, "allow more with .limit(…), ")
                };
                (
                    format!("{name} failed: {limit} didn't reach every state"),
                    vec![
                        Fact::new("states so far", grouped(*states as u64)),
                        Fact::new(
                            "the furthest",
                            counted(*furthest as u64, "step in", "steps in"),
                        ),
                    ],
                    format!(
                        "bound what the steps draw or how far the state can go, leave out of \
                         .in_every_state(…) what no step depends on, {more}or take it off to \
                         sample runs"
                    ),
                )
            }
            Self::Unlike { state, runs } => (
                format!("{name} failed: two runs reach one state, then go on differently"),
                vec![
                    Fact::new("state", state.clone()),
                    Fact::new("one run", runs[0].clone()),
                    Fact::new("another", runs[1].clone()),
                ],
                "the next step depends on something .in_every_state(…) leaves out: add it"
                    .to_string(),
            ),
        };
        block(&header, &facts, &[&hint], width)
    }
}

/// A search over every state.
pub(crate) struct Search {
    places: Rc<dyn Places>,
    most: usize,
    at: At,
    states: Vec<State>,
    runs: usize,
    /// The other runs to compare, a state's place and which of its others, the first of each
    /// state's before the second of any; and how many were.
    others: Vec<(usize, usize)>,
    compared: usize,
}

impl Search {
    /// A search that makes at most `most` runs to visit the states, and as many to
    /// compare, up to [`MOST`]: the other runs grow with the ways on squared, so a search given more
    /// to visit would spend far longer comparing.
    pub(crate) fn of_at_most(places: Rc<dyn Places>, most: usize) -> Self {
        places.forget();
        Self {
            places,
            most,
            at: At::Start { again: false },
            states: vec![State::default()],
            runs: 0,
            others: Vec::new(),
            compared: 0,
        }
    }

    /// The next run's choices; none once every state has been visited and compared.
    pub(crate) fn next(&self) -> Option<Choices> {
        let choices = match &self.at {
            At::Start { .. } => Vec::new(),
            At::Visiting(onward) | At::Comparing { onward, .. } => onward.from.then(&onward.step),
            At::Showing(unlike) => unlike.left.last().cloned().unwrap_or_default(),
            At::Done => return None,
        };
        Some(Choices::from(choices))
    }

    /// Whether there's nothing left to run.
    pub(crate) fn done(&self) -> bool {
        matches!(self.at, At::Done)
    }

    /// The run of `drawn` passed, or its draw was discarded: chooses the next.
    pub(crate) fn went(&mut self, drawn: &Choices) -> Result<(), Stopped> {
        self.runs += 1;
        let to = self.places.place();
        match std::mem::replace(&mut self.at, At::Done) {
            At::Start { again } => self.started(again, to),
            At::Visiting(onward) => self.visited(onward, drawn.choices(), to),
            At::Comparing { onward, other } => self.alike(onward, other, drawn.choices(), to),
            At::Showing(mut unlike) => {
                unlike.left.pop();
                self.showed(unlike, to)
            }
            At::Done => Ok(()),
        }
    }

    /// The run of no steps, taken twice: both must end in one state.
    fn started(&mut self, again: bool, to: Option<usize>) -> Result<(), Stopped> {
        if to == Some(1) {
            return Err(Stopped::NeverEqual {
                first: self.places.text(0),
                again: self.places.text(1),
            });
        }
        if again {
            self.visit(0)
        } else {
            self.at = At::Start { again: true };
            Ok(())
        }
    }

    /// Goes on from the state at `place`, or, once there's none, to compare the other runs.
    fn visit(&mut self, place: usize) -> Result<(), Stopped> {
        let Some(state) = self.states.get(place) else {
            self.others = self.to_compare();
            self.runs = 0;
            self.compare(0);
            return Ok(());
        };
        let steps = state.first.steps == LONGEST;
        if steps || self.runs >= self.most {
            return Err(self.too_many(steps));
        }
        self.at = At::Visiting(Onward::new(place, state.first.clone()));
        Ok(())
    }

    fn too_many(&self, steps: bool) -> Stopped {
        Stopped::TooMany {
            states: self.states.len(),
            furthest: self.furthest(),
            most: self.most,
            steps,
        }
    }

    /// One way on from a state's shortest run ended at `to`.
    fn visited(
        &mut self,
        mut onward: Onward,
        drawn: &[Choice],
        to: Option<usize>,
    ) -> Result<(), Stopped> {
        let (reached, step) = onward.took(drawn, to.is_some());
        let following = next(&step);
        let ways = &mut self.states[onward.place].ways;
        let way = (onward.place, ways.len());
        ways.push(Way { step, to });
        if let Some(to) = to {
            if to == self.states.len() {
                self.states.push(State {
                    first: reached,
                    ..State::default()
                });
            } else if reached.steps < LONGEST {
                self.states[to].others.push(way);
            }
        }
        let Some(step) = following else {
            return self.visit(onward.place + 1);
        };
        if self.runs >= self.most {
            return Err(self.too_many(false));
        }
        onward.step = step;
        self.at = At::Visiting(onward);
        Ok(())
    }

    /// Every state's first other run, then every state's second, and so on.
    pub(crate) fn to_compare(&self) -> Vec<(usize, usize)> {
        let mut others: Vec<(usize, usize)> = self
            .states
            .iter()
            .enumerate()
            .flat_map(|(place, state)| (0..state.others.len()).map(move |other| (place, other)))
            .collect();
        others.sort_by_key(|&(place, other)| (other, place));
        others
    }

    /// Goes on from the `other`th of the other runs, if there is one and there are runs left.
    fn compare(&mut self, other: usize) {
        self.compared = other;
        self.at = match self.others.get(other) {
            Some(&(place, which)) if self.runs < self.most.min(MOST) => {
                let (before, way) = self.states[place].others[which];
                let from = self.states[before].on(way);
                At::Comparing {
                    onward: Onward::new(place, from),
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
        let (_, step) = onward.took(drawn, to.is_some());
        let following = next(&step);
        let state = &self.states[onward.place];
        let first = &state.ways[onward.ways];
        let after = state.ways.get(onward.ways + 1);
        let differ = if !first.goes_as(&step, to) {
            Some((Some(first.step.clone()), Some(step)))
        } else if after.is_some() != following.is_some() {
            Some((after.map(|way| way.step.clone()), following.clone()))
        } else {
            None
        };
        if let Some((one, another)) = differ {
            let runs = [(state.first.clone(), one), (onward.from, another)];
            self.at = At::Showing(Unlike::new(onward.place, runs));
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

    /// One of the runs that show how two went on differently ended at `to`.
    fn showed(&mut self, mut unlike: Unlike, to: Option<usize>) -> Result<(), Stopped> {
        let taken = to.map(|_| self.places.taken()).unwrap_or_default();
        unlike.shown.push((taken, to));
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
            state: self.places.text(unlike.place),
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
        self.states.last().map_or(0, |state| state.first.steps)
    }

    /// `the_desk_keeps_its_limit passed in every state: 90, the furthest 7 steps in`, and, where
    /// the runs for it ran out, how many of the other runs to a state were compared.
    pub(crate) fn passed(&self, name: &str) -> String {
        let states = grouped(self.states.len() as u64);
        let furthest = counted(self.furthest() as u64, "step", "steps");
        let compared = if self.compared < self.others.len() {
            format!(
                " · {} of {} other runs to them compared",
                grouped(self.compared as u64),
                grouped(self.others.len() as u64)
            )
        } else {
            String::new()
        };
        format!("{name} passed in every state: {states}, the furthest {furthest} in{compared}")
    }

    /// How many states it has visited, for a budget that ran out first.
    pub(crate) fn states(&self) -> usize {
        self.states.len()
    }
}

impl State {
    /// The shortest run to this state, then its `way`th way on.
    fn on(&self, way: usize) -> Reaching {
        Reaching {
            choices: self.first.then(&self.ways[way].step),
            steps: self.first.steps + 1,
        }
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
}

impl Way {
    /// Whether another run's step, of the same values, went where this one did. Its bounds may
    /// differ: a bound that matters gives one run a way the other hasn't.
    fn goes_as(&self, step: &[Choice], to: Option<usize>) -> bool {
        let values = |step: &[Choice]| step.iter().map(|choice| choice.value).collect::<Vec<_>>();
        self.to == to && values(&self.step) == values(step)
    }
}

impl Onward {
    fn new(place: usize, from: Reaching) -> Self {
        Self {
            place,
            from,
            step: Vec::new(),
            ways: 0,
        }
    }

    /// The run one step longer, as `drawn`, and that step's choices. A run that `ended` read a
    /// last choice saying no step follows, but at the longest there is; one whose draw was
    /// discarded stopped at the step.
    fn took(&self, drawn: &[Choice], ended: bool) -> (Reaching, Vec<Choice>) {
        let steps = self.from.steps + 1;
        let stops = usize::from(ended && steps < LONGEST);
        let choices = drawn[..drawn.len() - stops].to_vec();
        let step = choices[self.from.choices.len() + 1..].to_vec();
        (Reaching { choices, steps }, step)
    }
}
