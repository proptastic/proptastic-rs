//! Which parts of a shrunk counterexample's values mattered (decision 192): decision 60's check
//! taken inside a value. Each field of a struct or a tuple, and each element of a list, is drawn
//! afresh `PROPTASTIC_REDRAWS` times, everything else held as shrinking left it; a part for which
//! every counted try still fails as the same bug, and which only ever changed that part of the
//! value as the failure shows it, didn't matter, and the counterexample leaves it out:
//! `Order { quantity: 11, .. }`, `[_, _, 0]`. Parts that each didn't matter alone are drawn afresh
//! together once more, and are left out only if the failure holds for any of them at once.
//!
//! What's left out has to be the part's alone (decision 217). `lists(versions)`, each version made
//! from a major and a minor number, shows one item for both: where only the minor didn't matter,
//! `[_]` would say any version fails. So everything beside the part is drawn afresh as well, and
//! an item that changes then is kept.

use proptastic_files::choices::{Choice, Choices};

use super::{Checked, enough, seed_at};
use crate::Source;
use crate::attempt::{Outcome, caught};
use crate::bug::Bug;
use crate::checker::Checker;
use crate::form::Form;
use crate::report::Showing;
use crate::run::tried;
use crate::source::{Hole, SplitMix64, mixed};
use crate::spans::{Label, Spans};

/// Mixed into the run's seed for the streams a part is drawn afresh from.
const PARTS: u64 = 0x7061_7274_735F_6F66;

/// Mixed into the run's seed for the streams what's beside a part is drawn afresh from.
const BESIDE: u64 = 0x6265_7369_6465_7331;

/// Mixed into the run's seed for the stream the parts are drawn afresh from together.
const TOGETHER: u64 = 0x746F_6765_7468_6572;

/// The most parts checked in one failure, the outermost first: so a long list's elements, or its
/// elements' fields, cost at most this many parts' redraws.
pub(crate) const MOST_PARTS: usize = 16;

/// Each draw's parts that didn't matter, as ways into the draw's form ([`Form::elided`]), none
/// for a draw whose parts all mattered; each part drawn afresh `redraws` times from a stream keyed
/// on `seed`, the rest held at `shrunk`'s. The draws at `free` didn't matter as a whole, and
/// `fails for any:` says so, so their parts aren't checked: `[_]` beside it would say it twice.
pub(crate) async fn parts<T>(
    property: &mut Checked<'_, impl Showing<T>, impl Checker<T>>,
    shrunk: &Choices,
    (seed, redraws): (u64, u32),
    free: &[usize],
) -> Ways {
    let Some((forms, spans)) = drawn(property.domain, shrunk.choices()) else {
        return Ways::none();
    };
    let candidates = Candidates::of(&spans, property.domain.several(), free);
    let mut left_out: Vec<(usize, Found)> = Vec::new();
    for at in 0..candidates.len() {
        let Some(span) = candidates.open(at, &spans, &left_out) else {
            continue;
        };
        let hole = hole(&spans, span);
        let stream = SplitMix64(mixed(seed ^ PARTS).wrapping_add(span as u64));
        let part = Part { hole, stream };
        if let Some(found) = free_part(property, shrunk.choices(), &forms, part, redraws).await {
            let stream = SplitMix64(mixed(seed ^ BESIDE).wrapping_add(span as u64));
            let beside = Beside::of(&spans, candidates.beside(&spans, span), (stream, redraws));
            if beside.keeps(property.domain, shrunk.choices(), &forms, &found) {
                left_out.push(found);
            }
        }
    }
    if left_out.len() > 1 && !together(property, shrunk.choices(), &left_out, seed, redraws).await {
        left_out.clear();
    }
    Ways::of(left_out, forms.len())
}

// What follows is kept out of the generic functions on purpose: they're compiled into the crate
// under test once for each property, so std's code they call for std's own types, a `Vec` of
// `Vec`s say, would be counted as the person's branches (decision 165). Code here, and types of
// proptastic's, are told apart as proptastic's.

/// Each draw's parts that didn't matter, as ways into its form.
pub(crate) struct Ways(Vec<Vec<Vec<usize>>>);

impl Ways {
    /// No part left out of any draw.
    fn none() -> Self {
        Self(Vec::new())
    }

    /// The parts `left_out`, by the draw each is in, of `draws`.
    fn of(left_out: Vec<(usize, Found)>, draws: usize) -> Self {
        let mut ways = vec![Vec::new(); draws];
        for (draw, part) in left_out {
            ways[draw].push(part.way);
        }
        Self(ways)
    }

    /// Each of `forms` with its parts left out, none for a draw with none.
    pub(crate) fn elided(self, forms: &[Form]) -> Vec<Option<Form>> {
        forms
            .iter()
            .enumerate()
            .map(|(draw, form)| {
                let ways = self.0.get(draw).filter(|ways| !ways.is_empty())?;
                Some(form.elided(ways))
            })
            .collect()
    }
}

/// The spans whose parts are checked, outermost first, and those of the draws that didn't matter
/// as a whole, whose parts aren't.
struct Candidates {
    spans: Vec<usize>,
    free: Vec<usize>,
    /// The record the property's draws make, when there are several.
    draws: Option<usize>,
}

impl Candidates {
    /// The candidates of `spans`, with the draws at `free` left alone, as [`candidates`] says.
    fn of(spans: &Spans, several: bool, free: &[usize]) -> Self {
        Self {
            spans: candidates(spans, several),
            free: free_draws(spans, several, free),
            draws: draws(spans, several),
        }
    }

    fn len(&self) -> usize {
        self.spans.len()
    }

    /// The candidate at `at`, unless it's inside a draw that didn't matter or a part already
    /// `left_out`.
    fn open(&self, at: usize, spans: &Spans, left_out: &[(usize, Found)]) -> Option<usize> {
        let span = self.spans[at];
        let inside_free = self.free.iter().any(|&draw| spans.holds(draw, span));
        let inside_part = left_out.iter().any(|(_, found)| found.holds(spans, span));
        (!inside_free && !inside_part).then_some(span)
    }

    /// The spans beside `span` in its draw, in the order drawn: at each span it's inside, up to its
    /// draw's own, the others that one holds.
    fn beside(&self, spans: &Spans, span: usize) -> Vec<usize> {
        let around: Vec<usize> =
            std::iter::successors(spans.parent(span), |&outer| spans.parent(outer))
                .take_while(|&outer| Some(outer) != self.draws)
                .collect();
        (0..spans.len())
            .filter(|&other| {
                spans
                    .parent(other)
                    .is_some_and(|outer| around.contains(&outer))
            })
            .filter(|other| *other != span && !around.contains(other))
            .collect()
    }
}

/// The span `span` as a hole, drawn as its simplest value.
fn hole(spans: &Spans, span: usize) -> Hole {
    Hole {
        from: spans.from(span),
        to: spans.to(span),
        label: spans.label(span),
        depth: spans.depth(span),
        seed: None,
    }
}

/// What's beside a part, to draw afresh `redraws` times, and the stream it's drawn from.
struct Beside {
    holes: Vec<Hole>,
    stream: SplitMix64,
    redraws: u32,
}

impl Beside {
    fn of(spans: &Spans, beside: Vec<usize>, (stream, redraws): (SplitMix64, u32)) -> Self {
        let holes = beside.into_iter().map(|span| hole(spans, span)).collect();
        Self {
            holes,
            stream,
            redraws,
        }
    }

    /// Whether the item `found` changed is its alone: with everything beside it drawn afresh,
    /// `redraws` times, the item reads as in `forms` each time, at least half of them drawn. The
    /// check isn't run: only what the draws make is asked.
    fn keeps<T>(
        mut self,
        domain: &impl Showing<T>,
        shrunk: &[Choice],
        forms: &[Form],
        found: &(usize, Found),
    ) -> bool {
        let mut read = Vec::new();
        for _ in 0..self.redraws {
            read.push(holed_forms(domain, shrunk, self.afresh()));
        }
        self.same(forms, &read, found)
    }

    /// Each hole, seeded with the stream's next.
    fn afresh(&mut self) -> Vec<Hole> {
        self.holes
            .iter()
            .map(|hole| Hole {
                seed: Some(self.stream.next()),
                ..*hole
            })
            .collect()
    }

    /// Whether the item `found` changed reads as in `forms` in each of `read` that was drawn.
    fn same(&self, forms: &[Form], read: &[Option<Vec<Form>>], found: &(usize, Found)) -> bool {
        let shown = found.1.item(forms, found.0);
        let read = read.iter().flatten();
        read.clone()
            .all(|forms| found.1.item(forms, found.0) == shown)
            && enough(
                u32::try_from(read.count()).unwrap_or(u32::MAX),
                self.redraws,
            )
    }
}

/// The record the property's draws make when there are `several`.
fn draws(spans: &Spans, several: bool) -> Option<usize> {
    if several {
        spans.inside(Some(0), &[Label::Record]).first().copied()
    } else {
        None
    }
}

/// What the tries of a part showed: how many counted, and the one item they changed.
struct Tally {
    counted: u32,
    place: Option<(usize, Vec<usize>)>,
}

impl Tally {
    /// No try yet.
    fn new() -> Self {
        Self {
            counted: 0,
            place: None,
        }
    }

    /// Counts a try that failed as the bug with forms `redrawn`; false where it changed more than
    /// one item, or another item than an earlier try.
    fn count(&mut self, forms: &[Form], redrawn: &[Form]) -> bool {
        self.counted += 1;
        let Some(changed) = changed(forms, redrawn) else {
            return false;
        };
        let Some(changed) = changed else {
            return true;
        };
        if self.place.as_ref().is_some_and(|kept| *kept != changed) {
            return false;
        }
        self.place = Some(changed);
        true
    }

    /// The part at `hole`, if its tries changed an item and at least half of `redraws` counted.
    fn found(self, hole: Hole, redraws: u32) -> Option<(usize, Found)> {
        let (draw, way) = self.place.filter(|_| enough(self.counted, redraws))?;
        Some((draw, Found { hole, way }))
    }
}

/// A part to draw afresh: where it is in the choices, and the stream its tries are drawn from.
struct Part {
    hole: Hole,
    stream: SplitMix64,
}

/// A part that didn't matter: where it is, and the way to it in its draw's form.
struct Found {
    hole: Hole,
    way: Vec<usize>,
}

impl Found {
    /// Whether the span `span` is inside this part, so is left out with it.
    fn holds(&self, spans: &Spans, span: usize) -> bool {
        self.hole.from <= spans.from(span) && spans.to(span) <= self.hole.to
    }

    /// This part's item in the form of the draw `draw` among `forms`; none where there's no such
    /// item, as a value of another shape has others.
    fn item<'a>(&self, forms: &'a [Form], draw: usize) -> Option<&'a Form> {
        forms.get(draw)?.part(&self.way)
    }
}

/// Each draw's form and the spans of the choices `choices` draw, as a try draws them; none if they
/// don't draw.
pub(super) fn drawn<T>(domain: &impl Showing<T>, choices: &[Choice]) -> Option<(Vec<Form>, Spans)> {
    let mut source = Source::spanned(choices);
    let value = caught(|| source.draw_for_check_in(Label::Draw, domain)).ok()?;
    Some((
        domain.showing(&value).forms().to_vec(),
        source.drawn().spans,
    ))
}

/// The spans of the draws at `free`: each a field of the record the draws make when there are
/// `several`, else the one draw's own.
fn free_draws(spans: &Spans, several: bool, free: &[usize]) -> Vec<usize> {
    if !several {
        return if free.contains(&0) {
            vec![0]
        } else {
            Vec::new()
        };
    }
    let Some(&draws) = spans.inside(Some(0), &[Label::Record]).first() else {
        return Vec::new();
    };
    spans
        .inside(Some(draws), &[Label::Field])
        .into_iter()
        .enumerate()
        .filter(|(place, _)| free.contains(place))
        .map(|(_, span)| span)
        .collect()
}

/// The spans that are parts of a value, outermost first: each field of a record but the
/// property's own draws, which decision 60 checks, and each element of a list. A set's elements,
/// a map's entries and a string's characters aren't, as their order or their text isn't theirs
/// alone to change.
fn candidates(spans: &Spans, several: bool) -> Vec<usize> {
    let draws = draws(spans, several);
    let part = |span: usize| match (spans.label(span), spans.parent(span)) {
        (Label::Field, Some(record)) => {
            spans.label(record) == Label::Record && Some(record) != draws
        }
        (Label::Element, Some(list)) => spans.label(list) == Label::List,
        _ => false,
    };
    let mut parts: Vec<usize> = (0..spans.len())
        .filter(|&span| part(span) && spans.length(span) > 0)
        .collect();
    parts.sort_by_key(|&span| spans.depth(span));
    parts.truncate(MOST_PARTS);
    parts
}

/// The draw and the way into its form of `part`, if it didn't matter: drawn as its simplest value,
/// then afresh `redraws` times, every counted try failed as the bug, at least half of `redraws`
/// counted, and each that changed the value changed only the one item, the same in each.
async fn free_part<T>(
    property: &mut Checked<'_, impl Showing<T>, impl Checker<T>>,
    shrunk: &[Choice],
    forms: &[Form],
    part: Part,
    redraws: u32,
) -> Option<(usize, Found)> {
    let Part { hole, mut stream } = part;
    let mut tally = Tally::new();
    for at in 0..redraws.saturating_add(1) {
        let holes = vec![Hole {
            seed: seed_at(at, &mut stream),
            ..hole
        }];
        match redrawn(property, shrunk, holes).await {
            Redrawn::Rejected => {}
            Redrawn::Passed => return None,
            Redrawn::Failed(redrawn) if !tally.count(forms, &redrawn) => return None,
            Redrawn::Failed(_) => {}
        }
    }
    tally.found(hole, redraws)
}

/// Where `redrawn` changed `forms`: none when it didn't; the draw and the item in it as it can be
/// left out when it changed one item of one draw; and none of that, `None`, when it changed more,
/// or the whole of a draw, which no item stands for.
fn changed(forms: &[Form], redrawn: &[Form]) -> Option<Option<(usize, Vec<usize>)>> {
    if forms.len() != redrawn.len() {
        return None;
    }
    let mut differing = forms
        .iter()
        .zip(redrawn)
        .enumerate()
        .filter_map(|(draw, (form, other))| Some((draw, form, form.differs(other)?)));
    let Some((draw, form, way)) = differing.next() else {
        return Some(None);
    };
    if differing.next().is_some() {
        return None;
    }
    Some(Some((draw, form.elidable(&way)?)))
}

/// Whether the parts `left_out` drawn afresh all at once, `redraws` times, still fail as the bug
/// every counted time, at least half of them counted.
async fn together<T>(
    property: &mut Checked<'_, impl Showing<T>, impl Checker<T>>,
    shrunk: &[Choice],
    left_out: &[(usize, Found)],
    seed: u64,
    redraws: u32,
) -> bool {
    let mut stream = SplitMix64(mixed(seed ^ TOGETHER));
    let mut counted = 0;
    for _ in 0..redraws {
        let holes = left_out
            .iter()
            .map(|(_, part)| Hole {
                seed: Some(stream.next()),
                ..part.hole
            })
            .collect();
        match redrawn(property, shrunk, holes).await {
            Redrawn::Rejected => {}
            Redrawn::Passed => return false,
            Redrawn::Failed(_) => counted += 1,
        }
    }
    enough(counted, redraws)
}

/// What a try with parts drawn afresh did.
enum Redrawn {
    /// A filter or an assumption rejected it.
    Rejected,
    /// It passed, or failed as another bug.
    Passed,
    /// It failed as the bug, with each draw's form as it drew it.
    Failed(Vec<Form>),
}

/// One try of the property on `shrunk` with each of `holes` drawn afresh.
async fn redrawn<T>(
    property: &mut Checked<'_, impl Showing<T>, impl Checker<T>>,
    shrunk: &[Choice],
    holes: Vec<Hole>,
) -> Redrawn {
    let mut source = Source::holed(shrunk, holes);
    match tried(&mut source, property.domain, property.check).await {
        Outcome::Discarded(_) => Redrawn::Rejected,
        Outcome::Failed(failure) if Bug::of(&failure).same(&property.bug) => {
            Redrawn::Failed(forms(property.domain, &source.choices()))
        }
        _ => Redrawn::Passed,
    }
}

/// Each draw's form of the values `shrunk` draws with `holes` drawn afresh; none if they don't draw.
fn holed_forms<T>(
    domain: &impl Showing<T>,
    shrunk: &[Choice],
    holes: Vec<Hole>,
) -> Option<Vec<Form>> {
    let mut source = Source::holed(shrunk, holes);
    let value = caught(|| source.draw_for_check_in(Label::Draw, domain)).ok()?;
    Some(domain.showing(&value).forms().to_vec())
}

/// Each draw's form, as the failure shows the value `choices` draw; none if they don't draw.
pub(super) fn forms<T>(domain: &impl Showing<T>, choices: &Choices) -> Vec<Form> {
    caught(|| Source::replay(choices).draw(domain))
        .map(|value| domain.showing(&value).forms().to_vec())
        .unwrap_or_default()
}
