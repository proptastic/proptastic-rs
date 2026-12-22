//! Which of a shrunk counterexample's draws mattered, the explain phase (decision 60). Each draw in
//! turn is drawn as its simplest value (decision 197), then afresh, `PROPTASTIC_REDRAWS` times, 20
//! unless it says, from a stream of its own keyed on the run's seed, the others held at the choices
//! shrinking left them; a draw for which every counted try still fails as the same bug didn't
//! matter, and the failure says so: `fails for any: value 2 of 3`. A try a filter or an assumption
//! rejects isn't counted, and fewer than half counted say nothing.

use proptastic_files::choices::Choices;

use crate::attempt::{Outcome, caught};
use crate::bug::Bug;
use crate::checker::Checker;
use crate::form::Form;
use crate::report::{Showing, Shown};
use crate::source::{SplitMix64, mixed};
use crate::{Domain, Source};

mod parts;
mod relations;

use relations::Draws;

/// Mixed into the run's seed for the fresh draws' streams, the Java edition's constant.
const EXPLAIN: u64 = 0x9E37_79B9_7F4A_7C15;

/// The sources a property's draws are drawn from apart, one for each, so one can be drawn afresh
/// while the others are held: what [`Domain::draw_apart`] draws from.
#[doc(hidden)]
pub struct Apart {
    sources: Vec<Source>,
    /// Where each draw started in the one source every draw shares, when they share one: to find
    /// each draw's own choices.
    starts: Option<Vec<usize>>,
}

impl Apart {
    /// The source draw `place` draws from; each draw asks once, in order.
    #[doc(hidden)]
    pub fn source(&mut self, place: usize) -> &mut Source {
        match &mut self.starts {
            Some(starts) => {
                starts.push(self.sources[0].mark());
                &mut self.sources[0]
            }
            None => &mut self.sources[place],
        }
    }
}

/// What a property is, for its draws to be drawn afresh: its domain, its check, and the bug it
/// failed as.
pub(crate) struct Checked<'a, D, C> {
    pub domain: &'a D,
    pub check: &'a mut C,
    pub bug: Bug,
}

/// The places of the draws that fail whatever their value, the others held at `shrunk`'s, each
/// drawn as its simplest value, then afresh `redraws` times from a stream keyed on `seed`; none
/// when that's never.
pub(crate) async fn free<T>(
    property: Checked<'_, impl Domain<T>, impl Checker<T>>,
    shrunk: &Choices,
    seed: u64,
    redraws: u32,
) -> Vec<usize> {
    if redraws == 0 {
        return Vec::new();
    }
    let segments = segments(property.domain, shrunk);
    let mut property = property;
    let mut free = Vec::new();
    for place in 0..segments.len() {
        let stream = stream(seed, place);
        if always_fails(&mut property, &segments, place, stream, redraws).await {
            free.push(place);
        }
    }
    free
}

/// The stream the draw at `place` is drawn afresh from, its own, keyed on the run's `seed`.
fn stream(seed: u64, place: usize) -> SplitMix64 {
    SplitMix64(mixed(seed ^ EXPLAIN).wrapping_add(place as u64))
}

/// Each draw's own choices in `shrunk`, in order.
fn segments<T>(domain: &impl Domain<T>, shrunk: &Choices) -> Vec<Choices> {
    let mut apart = Apart {
        sources: vec![Source::replay(shrunk)],
        starts: Some(Vec::new()),
    };
    let _ = caught(|| domain.draw_apart(&mut apart));
    let mut starts = apart.starts.unwrap_or_default();
    let drawn = apart.sources[0].choices();
    starts.push(drawn.len());
    starts
        .windows(2)
        .map(|run| Choices::from(drawn.choices()[run[0]..run[1]].to_vec()))
        .collect()
}

/// Whether the property fails as its bug with the draw at `place` drawn as its simplest value, then
/// afresh `redraws` times, at least half of `redraws` counted.
async fn always_fails<T>(
    property: &mut Checked<'_, impl Domain<T>, impl Checker<T>>,
    segments: &[Choices],
    place: usize,
    mut stream: SplitMix64,
    redraws: u32,
) -> bool {
    let mut counted = 0;
    // The draw's simplest value first, which shrinking passed by where it could (decision 197),
    // then fresh ones.
    for at in 0..redraws.saturating_add(1) {
        let seed = seed_at(at, &mut stream);
        let sources = segments
            .iter()
            .enumerate()
            .map(|(each, held)| {
                if each != place {
                    Source::replay(held)
                } else if let Some(seed) = seed {
                    Source::random(seed)
                } else {
                    Source::replay(&Choices::from(Vec::new()))
                }
            })
            .collect();
        let mut apart = Apart {
            sources,
            starts: None,
        };
        let outcome = match caught(|| property.domain.draw_apart(&mut apart)) {
            Ok(value) => property.check.attempt(value).await,
            Err(outcome) => outcome,
        };
        match outcome {
            Outcome::Discarded(_) => continue,
            Outcome::Failed(failure) if Bug::of(&failure).same(&property.bug) => counted += 1,
            _ => return false,
        }
    }
    enough(counted, redraws)
}

/// Each draw of a shrunk failure as the explain phase says it, where that isn't its value as
/// `shown` shows it: with its parts that didn't matter left out (decision 192), or by an earlier
/// draw of its type it follows, by `names` (decision 193); none for the rest. The draws at `free`
/// didn't matter (decision 60), so are said as they are. Nothing when `redraws` is 0.
pub(crate) async fn general<T>(
    property: Checked<'_, impl Showing<T>, impl Checker<T>>,
    shrunk: &Choices,
    (seed, redraws): (u64, u32),
    (shown, names): (&Shown, &[Option<String>]),
    free: &[usize],
) -> Vec<Option<Form>> {
    if redraws == 0 {
        return Vec::new();
    }
    let mut property = property;
    let ways = parts::parts(&mut property, shrunk, (seed, redraws), free).await;
    let forms = shown.forms();
    let mut general = ways.elided(forms);
    let draws = Draws {
        names,
        kinds: shown.kinds(),
        raws: shown.raws(),
        forms,
        kept: kept(free, &general),
    };
    relations::related(&mut property, shrunk, (seed, redraws), &draws)
        .await
        .into_general(&mut general);
    general
}

/// Whether each draw is to be said as it is, by its place: those at `free`, which didn't matter,
/// and those `general` says with parts left out.
fn kept(free: &[usize], general: &[Option<Form>]) -> Vec<bool> {
    (0..general.len())
        .map(|draw| free.contains(&draw) || general[draw].is_some())
        .collect()
}

/// Whether `counted` tries of `redraws` are enough to say anything: at least half.
fn enough(counted: u32, redraws: u32) -> bool {
    counted >= redraws.div_ceil(2)
}

/// The seed of try `at` of a part or a draw drawn afresh: none first, for its simplest value,
/// then `stream`'s.
fn seed_at(at: u32, stream: &mut SplitMix64) -> Option<u64> {
    (at > 0).then(|| stream.next())
}

/// What follows a draw's place in the `!` line for a draw with no name (decision 187).
const NO_NAME: &str = " has no name: put #[proptastic::property] beside #[test] to name each by \
                       the check's parameters, or name its domain with .named(\"…\")";

/// What follows it where `#[proptastic::property]` read a part of the check's parameters for
/// each draw, and this draw's isn't a name (decision 190).
const NO_NAME_READ: &str =
    " has no name: name it in the check's parameters, or name its domain with .named(\"…\")";

/// The draws at `places` as a failure names them: by its name in `names`, else which of how
/// many, `value 2 of 3`, or `the value` when there's one draw (decision 187).
pub(crate) fn named(places: &[usize], names: &[Option<String>], draws: usize) -> Vec<String> {
    places
        .iter()
        .map(|place| match names.get(*place) {
            Some(Some(name)) => name.clone(),
            _ if draws == 1 => "the value".to_string(),
            _ => format!("value {} of {draws}", place + 1),
        })
        .collect()
}

/// The draws at `free`, which fail whatever their value, as `fails for any:` names them, and the
/// `!` line saying how to name a draw with no name (decision 187): by `names`, of `draws`, where
/// `read_each` says the attribute read a part of the check's parameters for each draw.
pub(crate) fn said(
    free: &[usize],
    names: &[Option<String>],
    draws: usize,
    read_each: bool,
) -> (Vec<String>, Option<String>) {
    let line = unnamed(free, names, draws).map(|place| {
        let how = if read_each { NO_NAME_READ } else { NO_NAME };
        format!("{place}{how}")
    });
    (named(free, names, draws), line)
}

/// The draw of `draws` with no name in `names` the `!` line names, as the failure names it: the
/// first such among those `free` names, where `fails for any:` points the reader, else the first
/// of all (decision 189). None for one draw, nothing to tell it from, nor when every draw has a
/// name (decision 187).
pub(crate) fn unnamed(free: &[usize], names: &[Option<String>], draws: usize) -> Option<String> {
    if draws < 2 {
        return None;
    }
    let bare = |place: &usize| *place < draws && !matches!(names.get(*place), Some(Some(_)));
    let place = free
        .iter()
        .copied()
        .filter(bare)
        .min()
        .or_else(|| (0..draws).find(bare))?;
    Some(named(&[place], names, draws).concat())
}

#[cfg(test)]
mod tests;
