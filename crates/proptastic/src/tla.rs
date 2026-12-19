//! A TLA+ spec a stateful test follows (decisions 34, 36 and 37): `for_all(steps).follows(spec(…))`
//! in place of `.check()`. Every state TLC reached and every step between them, read from its
//! `-dump dot,actionlabels` graph, `models/tla/<name>.dot`. The graph keeps a history variable,
//! `last = <<"Reserve", B>>`, so each step says which it is and for what: a step the code takes
//! must reach the state the spec's step for it reaches, and a step that changes nothing is allowed
//! only where the spec has no such step. [`crate::models::build`] writes the graph from a spec
//! written without it. A state outside the constants the spec was checked with left the model:
//! counted, and the rest of that run isn't checked.

mod actions;
mod config;
pub(crate) mod followed;
mod graph;
mod invariants;
pub(crate) mod tlc;
mod traced;
mod traced_spec;
mod traced_step;
mod traces;
mod value;

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use serde::Serialize;

use crate::following::{Again, Floor, Followed};
use crate::how_sure::{self, Pointed, Unit};
use crate::json;
use crate::run::{counted, grouped};
use crate::settings::Settings;
use crate::source_form::Plain;
use crate::steps::{Later, Left, Said, Text, Watch};
use actions::{Actions, share};
use config::Config;
use graph::Graph;
use invariants::Invariants;
use traced_spec::TracedSpec;
use traces::Traces;
use value::{State, Value};

/// A TLA+ spec's state graph, which a stateful test's steps follow, made by [`spec`]: what the
/// steps' state is in the spec's variables, and whether it's within the constants TLC checked.
pub struct Spec<S> {
    name: String,
    graph: Option<PathBuf>,
    variables: Rc<Variables<S>>,
    within: Rc<dyn Fn(&S) -> bool>,
}

/// The spec's variables the state gives, as serde writes them, or why they can't be compared.
type Variables<S> = dyn Fn(&S) -> Result<State, String>;

/// A TLA+ spec a stateful test follows, `.follows(spec("Reserve", variables, within))`: by its
/// name, the graph TLC dumped beside it, `models/tla/Reserve.dot` (`PROPTASTIC_MODELS` moves the
/// directory), or by its name and the graph's path, `spec(("Reserve", "specs/Reserve.dot"), …)`.
/// `variables` gives the spec's variables the state has, as a struct or a map of their values,
/// written through serde and compared by the spec's own values (the `tlaValues` binding, E30): a
/// TLA+ set with an array holding the same members, each once, in any order; a sequence with an
/// array, in order; a function or a record with an object, its keys compared as their text; a
/// number with a whole number; a string, or a model value the config declares, with a string;
/// `TRUE` and `FALSE` with booleans. A step's arguments are compared with its `last` each only
/// with its own kind (decision 133): a number with a whole number, a string or a model value with a string or an
/// enum's unit variant of that name, a boolean with a boolean, a sequence with a list in order and
/// a set with a set, so `"1"` is never `1`; an argument of no such kind, as a float or a struct,
/// is never the spec's. `within` says whether the state is within the constants TLC
/// checked the spec with: a step to one that isn't left the model, and the rest of its run is
/// counted, not checked.
///
/// # Examples
///
/// ```
/// use proptastic::{for_all, spec, steps};
/// use serde::Serialize;
///
/// #[derive(Serialize)]
/// struct Counted {
///     i: u32,
/// }
///
/// let counter = steps(|| 0_u32)
///     .step("increment", (), |count, ()| *count += 1)
///     .step("reset", (), |count, ()| *count = 0);
/// // Spec Counter counts to 8, so a count past it has left the model.
/// let counted = spec(
///     ("Counter", "tests/models/tla/Counter.dot"),
///     |count: &u32| Counted { i: *count },
///     |count| *count <= 8,
/// );
/// for_all(counter).id("a_counter_follows_its_spec").follows(counted);
/// ```
pub fn spec<S, V: Serialize>(
    spec: impl SpecGraph,
    variables: impl Fn(&S) -> V + 'static,
    within: impl Fn(&S) -> bool + 'static,
) -> Spec<S> {
    let (name, graph) = spec.named();
    Spec {
        name,
        graph,
        variables: Rc::new(move |state: &S| state_of(&variables(state))),
        within: Rc::new(within),
    }
}

/// What [`spec`] takes: a spec's name, `"Reserve"`, or its name and its graph's path,
/// `("Reserve", "specs/Reserve.dot")`.
pub trait SpecGraph {
    #[doc(hidden)]
    fn named(self) -> (String, Option<PathBuf>);
}

impl SpecGraph for &str {
    fn named(self) -> (String, Option<PathBuf>) {
        (self.to_string(), None)
    }
}

impl SpecGraph for String {
    fn named(self) -> (String, Option<PathBuf>) {
        (self, None)
    }
}

impl<N: Into<String>, P: Into<PathBuf>> SpecGraph for (N, P) {
    fn named(self) -> (String, Option<PathBuf>) {
        (self.0.into(), Some(self.1.into()))
    }
}

/// The variables `value` gives, as serde writes them without a sum type's tag: refused unless
/// they're an object, a struct or a map.
fn state_of<V: Serialize>(value: &V) -> Result<State, String> {
    match json::untagged(value) {
        Ok(json::Json::Object(members)) => Ok(members
            .iter()
            .map(|(name, value)| (name.clone(), Value::of(value)))
            .collect()),
        Ok(other) => Err(format!(
            "proptastic: spec(…)'s variables are a struct or a map of each variable's value, and \
             they gave {}",
            other.shown()
        )),
        Err(why) => Err(format!(
            "proptastic: spec(…)'s variables couldn't be written: {why}"
        )),
    }
}

/// How one property's runs follow a spec: by its graph, or, where it has none, by TLC traces
/// (decision 110).
pub(crate) enum Route<S> {
    Graph(Rc<Following<S>>),
    Traces(Rc<Traces<S>>),
}

impl<S: 'static> Route<S> {
    /// What checks each step the runs take.
    pub(crate) fn watch(&self) -> Rc<dyn Watch<S>> {
        match self {
            Self::Graph(following) => Rc::clone(following) as Rc<dyn Watch<S>>,
            Self::Traces(traces) => Rc::clone(traces) as Rc<dyn Watch<S>>,
        }
    }

    /// What a pass is held to.
    pub(crate) fn floor(&self) -> Rc<dyn Floor> {
        match self {
            Self::Graph(following) => Rc::clone(following) as Rc<dyn Floor>,
            Self::Traces(traces) => Rc::clone(traces) as Rc<dyn Floor>,
        }
    }

    /// What a pass says it followed, and how sure it is, from the `random` runs it passed.
    pub(crate) fn claim(&self, random: u32, explain: bool, pointed: &Pointed) -> String {
        match self {
            Self::Graph(following) => following.claim(random, explain, pointed),
            Self::Traces(traces) => traces.claim(random, explain, pointed),
        }
    }
}

impl<S: 'static> Spec<S> {
    /// One property's runs following the spec, from where `settings` say models are: by its graph
    /// when there's one, else by TLC traces when the spec and its config are where the graph goes,
    /// a failure showing the state by `text`. The actions `unreachable` names are left out, each
    /// with why. Or why it can't be followed.
    pub(crate) fn route(
        &self,
        settings: &Settings,
        unreachable: Vec<(String, String)>,
        text: Option<Text<S>>,
    ) -> Result<Route<S>, String> {
        let path = self.graph_path(settings);
        let directory = path.parent().unwrap_or(Path::new(""));
        let traced = if path.is_file() {
            None
        } else {
            TracedSpec::beside(&self.name, directory)?
        };
        let Some(traced) = traced else {
            return Ok(Route::Graph(Rc::new(
                self.following(settings, unreachable)?,
            )));
        };
        let version = config::version(&self.name, directory, &path);
        let invariants = Invariants::of(
            traced.config.clone(),
            settings.tlc.clone(),
            settings.mutant.is_some(),
        );
        let traces = Traces::new(self, traced, version, invariants, unreachable)?;
        let spec = traces.spec();
        let judge =
            Box::new(move |tlc: &Path, steps: &_, judged: &_| spec.verdicts_of(tlc, steps, judged));
        Ok(Route::Traces(Rc::new(
            traces.shown_by(text).judged_by(judge),
        )))
    }

    /// Where the spec's graph goes: the path `spec(…)` gave, else `<name>.dot` in `tla` where
    /// `settings` say models are.
    fn graph_path(&self, settings: &Settings) -> PathBuf {
        self.graph.clone().unwrap_or_else(|| {
            settings
                .models
                .join("tla")
                .join(format!("{}.dot", self.name))
        })
    }

    /// One property's runs following the spec, its graph read from where `settings` say models
    /// are, the actions `unreachable` names left out, each with why; or why it can't be followed.
    pub(crate) fn following(
        &self,
        settings: &Settings,
        unreachable: Vec<(String, String)>,
    ) -> Result<Following<S>, String> {
        let name = &self.name;
        let path = self.graph_path(settings);
        let graph = Graph::read(name, &path)?;
        let directory = path.parent().unwrap_or(Path::new("")).to_path_buf();
        let version = config::version(name, &directory, &path);
        Actions {
            name,
            version: &version,
            actions: &graph.actions,
            unreachable: &unreachable,
        }
        .known()?;
        let config = Config::beside(name, &directory);
        Ok(Following {
            name: name.clone(),
            version,
            invariants: Arc::new(Invariants::of(
                config,
                settings.tlc.clone(),
                settings.mutant.is_some(),
            )),
            graph,
            variables: Rc::clone(&self.variables),
            within: Rc::clone(&self.within),
            unreachable,
            progress: RefCell::default(),
        })
    }
}

/// One property's runs following a spec: the spec, and what they reached of it.
pub(crate) struct Following<S> {
    name: String,
    version: String,
    graph: Graph,
    invariants: Arc<Invariants>,
    variables: Rc<Variables<S>>,
    within: Rc<dyn Fn(&S) -> bool>,
    unreachable: Vec<(String, String)>,
    progress: RefCell<Progress>,
}

/// What the runs reached: each action's steps, the edges taken, the runs, the steps that changed
/// the state within the model and those that left it; and where this run is.
#[derive(Default)]
struct Progress {
    taken: HashMap<String, u64>,
    reached: BTreeSet<(String, String)>,
    runs: u64,
    changed: u64,
    left: u64,
    at: Vec<String>,
    out: bool,
}

impl<S> Following<S> {
    /// `spec Reserve sha256:1a2b3c4d`: the spec, and which version of it was followed.
    fn named(&self) -> String {
        format!("spec {} {}", self.name, self.version)
    }

    /// The state's variables, or why the run can't go on.
    fn projected(&self, state: &S) -> Result<State, Left> {
        (self.variables)(state).map_err(|why| self.left(why, None))
    }

    /// What the run fails with: `message`, keyed on the spec's name, saying `more` once shown.
    fn left(&self, message: String, more: Option<Later>) -> Left {
        Left {
            message,
            key: format!("spec {}", self.name),
            more: more.unwrap_or_else(|| Later(Arc::new(String::new))),
            through: None,
        }
    }

    /// Those of `candidates` the code's state `projected` is, and whose `last` is `step`'s when
    /// one is given.
    fn matching(
        &self,
        candidates: &[String],
        projected: &State,
        step: Option<&Step>,
    ) -> Vec<String> {
        candidates
            .iter()
            .filter(|id| {
                self.graph.state(id).is_some_and(|spec| {
                    value::is_state(spec, projected)
                        && step.is_none_or(|step| step.is_last(spec.get("last")))
                })
            })
            .cloned()
            .collect()
    }

    /// The states the spec's edges for `step` reach from where the run is.
    fn allowed(&self, at: &[String], step: &Step) -> Vec<String> {
        let mut allowed: Vec<String> = Vec::new();
        let reached = at.iter().flat_map(|from| {
            let edges = self.graph.next.get(&format!("{from} {}", step.action));
            edges.into_iter().flatten()
        });
        for to in reached {
            let last = self.graph.state(to).and_then(|state| state.get("last"));
            if step.is_last(last) && !allowed.contains(to) {
                allowed.push(to.clone());
            }
        }
        allowed
    }

    /// The spec's states `ids`, each its variables in `keys` only: what's shown of them.
    fn shown(&self, ids: &[String], keys: &State) -> Vec<State> {
        ids.iter()
            .filter_map(|id| self.graph.state(id))
            .map(|state| {
                state
                    .iter()
                    .filter(|(name, _)| keys.contains_key(*name))
                    .map(|(name, value)| (name.clone(), value.clone()))
                    .collect()
            })
            .collect()
    }

    /// The failure of a step the spec doesn't allow: what the spec allowed, what the code did and
    /// what differs, said now; which invariants the code's state keeps, said once it's shown.
    fn not_allowed(&self, did: State, detail: &str, taken: &[Said], step: &Step) -> Left {
        let lead = format!(
            "does not follow {} (TLA+)\nstep {} is not one spec {} allows: {}\n",
            self.named(),
            taken.len(),
            self.name,
            taken
                .last()
                .map_or_else(String::new, |said| said.shown.flat())
        );
        let invariants = Arc::clone(&self.invariants);
        let variables = self.graph.variables();
        let last = step.tla(&invariants.config.model_values());
        let more = Later(Arc::new(move || {
            let lines = invariants.said(&did, &variables, &last);
            lines.iter().map(|line| format!("\n{line}")).collect()
        }));
        self.left(lead + detail, Some(more))
    }

    /// `followed spec Reserve 1 on 100 runs (TLC: 154 states, 57 of 204 edges reached) · actions
    /// Reserve 118 · … · left the model 0%`, a warning when over half the changing steps left it,
    /// then how sure it is of runs drawn as these were, from the `random` runs it passed.
    pub(crate) fn claim(&self, random: u32, explain: bool, pointed: &Pointed) -> String {
        let progress = self.progress.borrow();
        let share = share(progress.left, progress.changed + progress.left);
        let claim = format!(
            "followed {} on {} (TLC: {} states, {} of {} edges reached) · actions {} · left the \
             model {share}%",
            self.named(),
            counted(progress.runs, "run", "runs"),
            grouped(self.graph.states.len() as u64),
            grouped(progress.reached.len() as u64),
            grouped(self.graph.edges as u64),
            self.actions().counted(&progress.taken),
        );
        claim + &how_sure::told(random, Unit::Runs, explain, pointed) + actions::warned(share)
    }

    /// The spec's actions, as a pass holds them.
    fn actions(&self) -> Actions<'_> {
        Actions {
            name: &self.name,
            version: &self.version,
            actions: &self.graph.actions,
            unreachable: &self.unreachable,
        }
    }
}

/// `allowed …`, `did …` and, nearest the state the code reached, `differs …`: what the spec
/// allowed from where the run was, what the code did, and what differs; with nothing allowed,
/// what `changed` from the state before the step.
pub(crate) fn detail(allowed: &[State], before: &[State], did: &State) -> String {
    let said = if allowed.is_empty() {
        "nothing: the spec has no such step here".to_string()
    } else {
        let each: Vec<String> = allowed.iter().map(value::variables).collect();
        each.join(" or ")
    };
    let (label, nearest) = if allowed.is_empty() {
        ("changed", before)
    } else {
        ("differs", allowed)
    };
    let differs = nearest
        .iter()
        .map(|spec| value::differences(spec, did))
        .filter(|found| !found.is_empty())
        .min_by_key(Vec::len)
        .map_or_else(String::new, |found| {
            format!("\n  {label} {}", found.join(" · "))
        });
    format!(
        "  allowed {said}\n  did     {}{differs}",
        value::variables(did)
    )
}

/// A step as the spec names it: its action, `reserve` as `Reserve`, and its arguments as a
/// failure shows them.
struct Step {
    action: String,
    /// Its arguments as a failure shows them.
    shown: Vec<String>,
    /// Its arguments as plain values, none when one has no plain kind: then no step of the spec
    /// with arguments is this one.
    plain: Option<Vec<Plain>>,
}

impl Step {
    /// The last of `taken`, as the spec names it.
    fn of(taken: &[Said]) -> Self {
        let last = taken.last();
        let (name, shown) = last
            .and_then(|said| said.shown.called())
            .map_or_else(Default::default, |(open, arguments)| {
                (open.trim_end_matches('(').to_string(), arguments)
            });
        let mut chars = name.chars();
        let action = chars.next().map_or_else(String::new, |first| {
            first.to_uppercase().chain(chars).collect()
        });
        let plain = last.and_then(|said| said.plain.clone());
        Self {
            action,
            shown,
            plain,
        }
    }

    /// Whether the spec's `last`, `<<"Reserve", A>>`, is this step's: its action, and each
    /// argument the spec's value of its own kind (the `tlaValues` binding, E30).
    fn is_last(&self, last: Option<&Value>) -> bool {
        let Some(Value::Seq(last)) = last else {
            return false;
        };
        let Some((Value::Text(action), arguments)) = last.split_first() else {
            return false;
        };
        let Some(plain) = &self.plain else {
            return false;
        };
        *action == self.action
            && arguments.len() == plain.len()
            && arguments
                .iter()
                .zip(plain)
                .all(|(spec, argument)| value::is_argument(spec, argument))
    }

    /// The step's `last` in TLA+, `<<"Reserve", A>>`: a string a model value the config declares
    /// written bare; an argument with no plain kind as a failure shows it.
    fn tla(&self, models: &[String]) -> String {
        let mut parts = vec![format!("\"{}\"", self.action)];
        let plain = self.plain.as_deref().unwrap_or_default();
        for (at, shown) in self.shown.iter().enumerate() {
            let written = plain
                .get(at)
                .and_then(|argument| value::tla(&Value::from(argument), models).ok());
            parts.push(written.unwrap_or_else(|| shown.clone()));
        }
        format!("<<{}>>", parts.join(", "))
    }
}

// A try run again for `nondeterministic` is no run of the spec's: it's neither counted nor
// watched, so what the run followed stays as its tries left it (decision 160).
impl<S> Watch<S> for Following<S> {
    fn start(&self, state: &S) -> Result<(), Left> {
        if crate::health::running_again() {
            return Ok(());
        }
        let mut progress = self.progress.borrow_mut();
        progress.runs += 1;
        progress.out = !(self.within)(state);
        if progress.out {
            return Ok(());
        }
        let projected = self.projected(state)?;
        progress.at = self.matching(&self.graph.initial, &projected, None);
        if progress.at.is_empty() {
            let message = format!(
                "the state steps start from, {}, isn't one of spec {}'s initial states",
                Value::Map(projected.into_iter().collect()).plainly(),
                self.name
            );
            return Err(self.left(message, None));
        }
        Ok(())
    }

    fn step(&self, state: &S, taken: &[Said]) -> Result<(), Left> {
        if crate::health::running_again() {
            return Ok(());
        }
        let mut progress = self.progress.borrow_mut();
        if progress.out || !(self.within)(state) {
            progress.out = true;
            progress.left += 1;
            return Ok(());
        }
        let step = Step::of(taken);
        let projected = self.projected(state)?;
        let allowed = self.allowed(&progress.at, &step);
        let did = self.matching(&allowed, &projected, Some(&step));
        if !did.is_empty() {
            let from = std::mem::replace(&mut progress.at, did.clone());
            for edge in from
                .iter()
                .flat_map(|from| did.iter().map(move |to| (from, to)))
            {
                progress.reached.insert((edge.0.clone(), edge.1.clone()));
            }
            *progress.taken.entry(step.action).or_default() += 1;
            progress.changed += 1;
            return Ok(());
        }
        let unchanged = !self.matching(&progress.at, &projected, None).is_empty();
        if allowed.is_empty() && unchanged {
            // The spec has no such step here, and the code did nothing.
            return Ok(());
        }
        let detail = detail(
            &self.shown(&allowed, &projected),
            &self.shown(&progress.at, &projected),
            &projected,
        );
        Err(self.not_allowed(projected, &detail, taken, &step))
    }
}

impl<S> Floor for Following<S> {
    /// Fails when an action never came up and isn't said to be unreachable, or came up though
    /// it's said to be. Else the spec as a pass's event names it, a model of the kind `TLA+`, which
    /// proves none, and each of its actions as an outcome, with the steps it took.
    fn floor(&self, again: &Again) -> Result<Followed, String> {
        let progress = self.progress.borrow();
        self.actions().floor(&progress.taken, progress.runs, again)
    }
}

#[cfg(test)]
mod tests;
