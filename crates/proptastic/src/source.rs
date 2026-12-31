//! The choice sequence a try draws from. Every domain asks its [`Source`] for choices, unsigned
//! whole numbers up to a bound, and for nothing else: so the choices replay a try exactly, a
//! shrinker can work on the numbers without knowing the domains, and the files keep one text for
//! any input (`counterexamples.choices` in the contract).
//!
//! A choice of 0 is always the simplest value a domain draws: a list's end, a number's 0.

use std::cell::RefCell;
use std::rc::Rc;

use proptastic_files::choices::{Choice, Choices};

use crate::attempt::caught;
use crate::branches::{self, Branches};
use crate::domains::Whole;
use crate::search::hang::Noted;
use crate::source_form::written::is_writing;
use crate::spans::{Label, Recorder};
use crate::statistics::sizes::{Drawing, Drawn, Kind};
use crate::typed::{Amount, Forms, Typed};
use crate::{Domain, IntoDomain};

/// Where a try's choices come from.
enum Origin {
    /// Drawn afresh, leaning to small values and the largest, where bugs live.
    Random(SplitMix64),
    /// Read back from choices a try drew, each clamped to the bound it's drawn under now, then 0.
    Replay { choices: Vec<Choice>, next: usize },
    /// Read back by the branches a try drew, each branch's draws from its own choices.
    Branches(branches::Replay),
}

/// The choices one try draws, each kept with its bound. It is also the handle a domain draws
/// with: `source.draw(&digits)`.
pub struct Source {
    origin: Origin,
    drawn: Vec<Choice>,
    /// Each draw's span, kept only on a replay the shrinker asks for.
    spans: Option<Recorder>,
    /// The draws that found an edge their domain's plain path also draws, and the plain choices.
    plainly: Forms,
    /// The draws whose plain path drew one of their domain's edges, and the edge's choices.
    as_edges: Forms,
    /// Whether this draws only to check what other choices draw, so says no forms of its own.
    checking: bool,
    /// The sizes its sized values came out, for the run's statistics (decision 100).
    sizes: Drawing,
    /// Each integer drawn in one choice: where the choice is, and how its range turns a number
    /// into it, for a search's dictionary (decision 71).
    encodings: Vec<(usize, Whole)>,
    /// Each whole number that can trade an amount: where its choice is, and with which others.
    amounts: Vec<(usize, Amount)>,
    /// Where each day drawn from its place is, a time on it drawn next, kept only where spans are.
    days: Vec<usize>,
    /// Whether a value drawn so far is in a region zone, whose rules come from the tz database,
    /// so a failure names the database's version (decision 91).
    region_zones: bool,
    /// Where the check draws the rest of the try from, when the value drawn asked for it: lent
    /// to the check by [`lent`](Self::lent).
    lend: Option<Lent>,
    /// The hints a value's leaves took, replayed for a law's later draws, then any hint of a draw
    /// near it: each goes, in order, to the first leaf drawn that has a neighbour for it (decision
    /// 171).
    hints: Vec<u64>,
    /// How many of [`hints`](Self::hints) leaves have taken.
    hinted: usize,
    /// The choices a random draw wrote ahead, the next last, which the draws after it take in
    /// place of fresh ones: see [`write`](Self::write).
    written: Vec<u64>,
    /// The parts of a replay to draw afresh, each where its span opens ([`holed`](Self::holed)).
    holes: Vec<Hole>,
    /// The part being drawn afresh now, if one is: its span, and the replay to go on with.
    inside: Option<Inside>,
    /// Where each choice is noted as it's drawn, for a search that may have to say what an input
    /// that hangs has drawn.
    noted: Option<Noted>,
    /// Whether a run of steps is drawn as it goes, each step told to a search over every state.
    followed: bool,
    /// Which steps a run being drawn picks from.
    swarm: Swarm,
}

/// A try's source lent to its check, which draws from it as it goes (decision 167): a run of steps
/// that draw from what the steps before them did is drawn in the try's own play, so each step is
/// taken once, on the one state the try made. The source is the check's while the check runs, and
/// the try's again after it, its choices and spans those the check drew.
#[derive(Clone)]
pub(crate) struct Lent(Rc<RefCell<Option<Source>>>);

impl Lent {
    /// What `draw` gives, drawn from the source lent, or none once the try has it back, as when
    /// the check that drew from it was dropped.
    pub(crate) fn drawn<R>(&self, draw: impl FnOnce(&mut Source) -> R) -> Option<R> {
        self.0.borrow_mut().as_mut().map(draw)
    }

    /// The source lent, back.
    fn back(&self) -> Option<Source> {
        self.0.borrow_mut().take()
    }
}

/// A span opened on a lent source, `span`, ended when it's dropped, after the last choice drawn:
/// a span the check draws in, which ends however the check does.
pub(crate) struct Opened {
    lent: Lent,
    span: Option<usize>,
}

impl Opened {
    /// `span`, opened on `lent`'s source, to end when it's dropped.
    pub(crate) fn new(lent: &Lent, span: Option<usize>) -> Self {
        Self {
            lent: lent.clone(),
            span,
        }
    }
}

impl Drop for Opened {
    fn drop(&mut self) {
        let span = self.span.take();
        self.lent.drawn(|source| source.close(span));
    }
}

impl Source {
    /// Fresh choices from `seed`: the same seed draws the same choices.
    pub fn random(seed: u64) -> Self {
        Self::from(Origin::Random(SplitMix64(seed)))
    }

    /// This source, noting each choice it draws in `noted` too.
    pub(crate) fn noting(self, noted: Noted) -> Self {
        Self {
            noted: Some(noted),
            ..self
        }
    }

    /// This source, a run of steps drawn from it drawn as it goes, a search over every state told
    /// of each step, so it may have it go on.
    pub(crate) fn following(self) -> Self {
        Self {
            followed: true,
            ..self
        }
    }

    /// Whether a search over every state is told of each step.
    pub(crate) fn followed(&self) -> bool {
        self.followed
    }

    /// The choices drawn so far.
    pub(crate) fn so_far(&self) -> &[Choice] {
        &self.drawn
    }

    /// Has a replay read one step more, once it's read the steps it was given: the flag that says
    /// it follows, then the choices `step` adds.
    pub(crate) fn goes_on(&mut self, step: impl FnOnce(&mut Vec<Choice>)) {
        if let Origin::Replay { choices, next } = &mut self.origin {
            choices.resize(*next, Choice { value: 0, bound: 0 });
            choices.push(Choice { value: 1, bound: 1 });
            step(choices);
        }
    }

    /// Choices read back from `choices`, as a saved counterexample or a corpus entry replays them.
    /// A value past the bound it's drawn under now is clamped to that bound, and every choice past
    /// the last is 0, so choices from older domains still draw an input.
    pub fn replay(choices: &Choices) -> Self {
        Self::from(Origin::Replay {
            choices: choices.choices().to_vec(),
            next: 0,
        })
    }

    /// Choices read back from `choices`, as [`replay`](Self::replay) reads them, keeping each
    /// draw's span: what the shrinker's candidates are drawn from, so it can work on whole
    /// elements and fields.
    pub(crate) fn spanned(choices: &[Choice]) -> Self {
        Self {
            spans: Some(Recorder::default()),
            ..Self::from(Origin::Replay {
                choices: choices.to_vec(),
                next: 0,
            })
        }
    }

    /// A tree of branches read back, keeping each draw's span as [`spanned`](Self::spanned) does:
    /// a candidate the shrinker made by changing the tree's shape.
    pub(crate) fn branched(tree: &Branches) -> Self {
        Self {
            spans: Some(Recorder::default()),
            ..Self::from(Origin::Branches(branches::Replay::new(tree.clone())))
        }
    }

    fn from(origin: Origin) -> Self {
        Self {
            origin,
            drawn: Vec::new(),
            noted: None,
            followed: false,
            spans: None,
            plainly: Forms::default(),
            as_edges: Forms::default(),
            checking: false,
            sizes: Drawing::default(),
            encodings: Vec::new(),
            amounts: Vec::new(),
            days: Vec::new(),
            region_zones: false,
            lend: None,
            hints: Vec::new(),
            hinted: 0,
            written: Vec::new(),
            holes: Vec::new(),
            inside: None,
            swarm: Swarm::default(),
        }
    }

    /// This source, to lend to the check once the value is drawn, for a value that draws the rest
    /// of the try as the check goes: what [`lent`](Self::lent) lends it through.
    pub(crate) fn lending(&mut self) -> Lent {
        let lent = Lent(Rc::new(RefCell::new(None)));
        self.lend = Some(lent.clone());
        lent
    }

    /// This source, lent to the check about to run on the value just drawn, if the value asked for
    /// it ([`lending`](Self::lending)): what [`returned`](Self::returned) takes it back from once
    /// the check is done.
    pub(crate) fn lent(&mut self) -> Option<Lent> {
        let lent = self.lend.take()?;
        *lent.0.borrow_mut() = Some(self.taken());
        Some(lent)
    }

    /// This source, lent here and now to what draws from a [`Lent`], as a run drawn outside a try
    /// is: back with [`returned`](Self::returned).
    pub(crate) fn lent_here(&mut self) -> Lent {
        Lent(Rc::new(RefCell::new(Some(self.taken()))))
    }

    /// This source, taken out of its place, which keeps none of its choices.
    fn taken(&mut self) -> Self {
        let unlent = Self::from(Origin::Replay {
            choices: Vec::new(),
            next: 0,
        });
        std::mem::replace(self, unlent)
    }

    /// Whether the check draws the rest from this source as it goes.
    pub(crate) fn lends(&self) -> bool {
        self.lend.is_some()
    }

    /// This source back from the check it was `lent` to, with what the check drew from it.
    pub(crate) fn returned(&mut self, lent: Option<Lent>) {
        if let Some(source) = lent.and_then(|lent| lent.back()) {
            *self = source;
        }
    }

    /// The choices drawn from `mark` on, read back again, as only a check of what they draw: the
    /// same draw twice, once to keep and once to take, as steps drawn as the run goes are where
    /// they're drawn outside a try.
    pub(crate) fn again(&self, mark: usize) -> Self {
        Self {
            checking: true,
            ..Self::from(Origin::Replay {
                choices: self.drawn[mark..].to_vec(),
                next: 0,
            })
        }
    }

    /// The choices drawn from `mark` on, with their bounds.
    pub(crate) fn drawn_since(&self, mark: usize) -> Vec<Choice> {
        self.drawn[mark..].to_vec()
    }

    /// Whether the choices drawn from here draw the same values again: not while hints change what
    /// they draw, nor while a pin line notes each value drawn.
    pub(crate) fn draws_again(&self) -> bool {
        self.hints.is_empty() && !is_writing()
    }

    /// `choices` read back, as only a check of what they draw, as [`again`](Self::again) reads
    /// its own, each clamped to its bound and 0 past the end; with `hints`, each for the first
    /// leaf drawn that has a neighbour for it to take.
    pub(crate) fn replaying(choices: &[Choice], hints: Vec<u64>) -> Self {
        Self {
            checking: true,
            hints,
            ..Self::from(Origin::Replay {
                choices: choices.to_vec(),
                next: 0,
            })
        }
    }

    /// The next hint for a leaf that has a neighbour of what it drew, if one is left.
    pub(crate) fn hint(&self) -> Option<u64> {
        self.hints.get(self.hinted).copied()
    }

    /// Says a leaf took the hint, drawing the neighbour it says.
    pub(crate) fn hinted(&mut self) {
        self.hinted += 1;
    }

    /// Whether leaves took every hint, the last too.
    pub(crate) fn took_every_hint(&self) -> bool {
        self.hinted == self.hints.len()
    }

    /// Says whether the domain drawn next is a tuple of the property's draws, whose sizes are each
    /// counted under its own draw.
    pub(crate) fn several(&mut self, several: bool) {
        self.sizes.several(several);
    }

    /// Whether a tuple's parts are the property's draws: true once, for the first tuple drawn after
    /// [`several`](Self::several) said so.
    pub(crate) fn parts_are_draws(&mut self) -> bool {
        self.sizes.parts_are_draws()
    }

    /// A tuple's part at `place`, in a field's span: the property's draw at `place` when the
    /// tuple's parts are its `draws`.
    pub(crate) fn draw_part<T>(&mut self, draws: bool, place: usize, part: &impl Domain<T>) -> T {
        if draws {
            self.sizes.drawing(place);
        }
        self.draw_in(Label::Field, part)
    }

    /// Starts a sized value: the depth it's at, for [`sized`](Self::sized) once its size is known.
    pub(crate) fn sizing(&mut self) -> usize {
        self.sizes.sizing()
    }

    /// Says a sized value of `kind` that [`sizing`](Self::sizing) started at `depth` has `size`
    /// elements, for the run's statistics.
    pub(crate) fn sized(&mut self, depth: usize, kind: Kind, size: usize) {
        self.sizes.sized(depth, kind, size);
    }

    /// The sizes the sized values drawn so far came out.
    pub(crate) fn sizes(&self) -> &[Drawn] {
        self.sizes.drawn()
    }

    /// Notes that the choice at `at` is an integer's index in `whole`.
    pub(crate) fn encoded(&mut self, at: usize, whole: Whole) {
        self.encodings.push((at, whole));
    }

    /// Notes that the choice at `at` is a whole number that trades an amount with those of `amount`.
    pub(crate) fn trades(&mut self, at: usize, amount: Amount) {
        self.amounts.push((at, amount));
    }

    /// Notes that the last choice drawn is a day's place, and that the next is a time on it, so the
    /// shrinker can lower the day and raise the time together (decision 227).
    pub(crate) fn time_follows(&mut self) {
        if self.spans.is_some() {
            self.days.push(self.mark() - 1);
        }
    }

    /// The integers drawn in one choice, each where its choice is and how its range turns a
    /// number into it.
    pub(crate) fn encodings(&self) -> &[(usize, Whole)] {
        &self.encodings
    }

    /// Says a value was drawn in a region zone, so a failure names the tz database's version.
    #[cfg(feature = "jiff")]
    pub(crate) fn drew_region_zone(&mut self) {
        self.region_zones = true;
    }

    /// Whether any value drawn from this source was in a region zone (decision 91).
    pub(crate) fn drew_region_zones(&self) -> bool {
        self.region_zones
    }

    /// The values of the choices drawn from `mark` on.
    #[cfg(feature = "jiff")]
    pub(crate) fn since(&self, mark: usize) -> Vec<u64> {
        self.drawn[mark..]
            .iter()
            .map(|choice| choice.value)
            .collect()
    }

    /// Where the next choice goes: the place a draw starts.
    pub(crate) fn mark(&self) -> usize {
        self.drawn.len()
    }

    /// Opens a span labelled `label` at the next choice, inside the span open now: what
    /// [`close`](Self::close) ends. A source that keeps no spans gives none, which closes as
    /// nothing.
    pub(crate) fn open(&mut self, label: Label) -> Option<usize> {
        self.open_at(label, self.mark())
    }

    /// Opens a span labelled `label` at `from`, a choice already drawn, such as the flag that said
    /// an element follows.
    pub(crate) fn open_at(&mut self, label: Label, from: usize) -> Option<usize> {
        let spans = self.spans.as_mut()?;
        let depth = spans.open_depth();
        let span = spans.open(label, from);
        self.hole_at(span, label, from, depth);
        if let (Label::Branch, Origin::Branches(tree)) = (label, &mut self.origin) {
            tree.opened(span);
        }
        Some(span)
    }

    /// Ends `span`, which [`open`](Self::open) gave, after the last choice drawn.
    pub(crate) fn close(&mut self, span: Option<usize>) {
        let at = self.mark();
        if let (Some(spans), Some(span)) = (self.spans.as_mut(), span) {
            spans.close(span, at);
            if let Origin::Branches(tree) = &mut self.origin {
                tree.closed(|span| spans.closed(span));
            }
        }
        self.hole_closed();
    }

    /// A value from `domain` in a span labelled `label`.
    pub(crate) fn draw_in<T>(&mut self, label: Label, domain: &impl Domain<T>) -> T {
        self.draw_in_at(label, self.mark(), domain)
    }

    /// A value from `domain` in a span labelled `label`, as [`draw_in`](Self::draw_in) draws it,
    /// for a try's check, which may draw the rest from this source as it goes
    /// ([`Domain::draw_for_check`]).
    pub(crate) fn draw_for_check_in<T>(&mut self, label: Label, domain: &impl Domain<T>) -> T {
        let span = self.open(label);
        let value = domain.draw_for_check(self);
        self.close(span);
        value
    }

    /// A value from `domain` in a span labelled `label` from `from`, a choice already drawn.
    pub(crate) fn draw_in_at<T>(
        &mut self,
        label: Label,
        from: usize,
        domain: &impl Domain<T>,
    ) -> T {
        let span = self.open_at(label, from);
        let value = domain.draw(self);
        self.close(span);
        value
    }

    /// Says that `value`, an edge `domain` drew from `mark` on, is what its plain path draws from
    /// `plain`: so shrinking orders it by that value, and can go on from there to a smaller one.
    /// Checked by drawing it, so choices that draw anything else, or none, say nothing.
    pub(crate) fn plainly<T: PartialEq>(
        &mut self,
        mark: usize,
        domain: &impl Domain<T>,
        value: &T,
        plain: Option<Vec<u64>>,
    ) {
        if let Some(drawing) = self.drawing(domain, value, plain) {
            let to = self.mark();
            self.plainly.said(mark, to, drawing);
        }
    }

    /// Says that `value`, which `domain`'s plain path drew from `mark` on, is one of its edges,
    /// which `edge` draws: so shrinking can go on among the edges. Checked as
    /// [`plainly`](Self::plainly) checks.
    pub(crate) fn as_edge<T: PartialEq>(
        &mut self,
        mark: usize,
        domain: &impl Domain<T>,
        value: &T,
        edge: Option<Vec<u64>>,
    ) {
        if let Some(drawing) = self.drawing(domain, value, edge) {
            let to = self.mark();
            self.as_edges.said(mark, to, drawing);
        }
    }

    /// The choices `domain` draws `value` from, each with its bound, if `from` draws it; none
    /// while this source is itself checking.
    fn drawing<T: PartialEq>(
        &self,
        domain: &impl Domain<T>,
        value: &T,
        from: Option<Vec<u64>>,
    ) -> Option<Vec<Choice>> {
        let from = from.filter(|_| !self.checking)?;
        let choices: Vec<Choice> = from
            .into_iter()
            .map(|value| Choice {
                value,
                bound: u64::MAX,
            })
            .collect();
        let mut check = Self {
            checking: true,
            ..Self::from(Origin::Replay { choices, next: 0 })
        };
        let drawn = caught(|| domain.draw(&mut check)).ok()?;
        (drawn == *value).then_some(check.drawn)
    }

    /// The choices drawn so far, with their spans, and the other ways the draws said to draw the
    /// same values.
    pub(crate) fn drawn(&self) -> Typed {
        let end = self.mark();
        Typed {
            choices: self.drawn.clone(),
            spans: self
                .spans
                .as_ref()
                .map(|spans| spans.spans(end))
                .unwrap_or_default(),
            plain: self.plainly.replaced(&self.drawn),
            as_edges: self.as_edges.replaced(&self.drawn),
            amounts: self.amounts.clone(),
            days: self.days.clone(),
        }
    }

    /// One value from `domain`, or from a range or a tuple of domains: what a domain made of
    /// others calls to draw each part, `source.draw(&names)` or `source.draw(1..=100)`.
    ///
    /// # Examples
    ///
    /// ```
    /// use proptastic::{Source, domain, for_all, integers, lists};
    ///
    /// let lines = domain(|source: &mut Source| {
    ///     let quantity = source.draw(1..=9_u32);
    ///     let price = source.draw(integers::<u32>().at_most(100));
    ///     (quantity, price)
    /// });
    /// for_all(lists(lines))
    ///     .id("a_basket_costs_no_less_than_any_of_its_lines")
    ///     .check(|basket| {
    ///         let total: u32 = basket.iter().map(|(quantity, price)| quantity * price).sum();
    ///         assert!(basket.iter().all(|(quantity, price)| quantity * price <= total));
    ///     });
    /// ```
    pub fn draw<T>(&mut self, domain: impl IntoDomain<T>) -> T {
        domain.into_domain().draw(self)
    }

    /// Writes `choices` ahead: the flags, choices and wide choices drawn next are these, each clamped to
    /// its bound, in place of fresh ones, until they run out. So a lean that picks several plain
    /// choices at once, a cluster's characters or a list's units, draws exactly what the plain path would have drawn from
    /// them, and a replay reads them as it reads any (decision 136). What [`lean`](Self::lean)
    /// picks, at random only.
    pub(crate) fn write(&mut self, choices: &[u64]) {
        self.written = choices.iter().rev().copied().collect();
    }

    /// At random, with chance `p`, which of `count` leans the draw takes, each as likely; none on a
    /// replay. It records no choice, as a lean is only where the random draw lands: what it picks
    /// it writes as plain choices (decision 136).
    pub(crate) fn lean(&mut self, p: f64, count: impl FnOnce() -> usize) -> Option<usize> {
        let Origin::Random(random) = &mut self.origin else {
            return None;
        };
        (random.unit() < p).then(|| random.up_to(count() as u64 - 1) as usize)
    }

    /// The next choice written ahead, clamped to `bound`, if any is.
    fn written(&mut self, bound: u64) -> Option<u64> {
        self.written.pop().map(|value| value.min(bound))
    }

    /// A choice in `0..=bound`. Drawn at random it is the bound one time in 16; else up to 3, up
    /// to 255, or any, each a third of the rest.
    pub fn choice(&mut self, bound: u64) -> u64 {
        if let Some(value) = self.written(bound) {
            return self.record(value, bound);
        }
        let value = match &mut self.origin {
            Origin::Random(random) => leaning(random, bound),
            Origin::Replay { choices, next } => replayed(choices, next, bound),
            Origin::Branches(tree) => tree.next(bound),
        };
        self.record(value, bound)
    }

    /// A choice in `0..=bound` that, drawn at random, is as likely to be any one as another: for
    /// picking among equals, where leaning to small ones would weigh the first more. It is kept as
    /// any choice is, so it replays and shrinks the same way.
    pub fn even(&mut self, bound: u64) -> u64 {
        let value = match &mut self.origin {
            Origin::Random(random) => random.up_to(bound),
            Origin::Replay { choices, next } => replayed(choices, next, bound),
            Origin::Branches(tree) => tree.next(bound),
        };
        self.record(value, bound)
    }

    /// A choice in `0..=bound` drawn as [`even`](Self::even) draws one, but at random one of
    /// `likely`, each at most `bound`, with chance `p`: a range's ends, where bugs live.
    pub(crate) fn even_or(&mut self, bound: u64, likely: &[u64], p: f64) -> u64 {
        let value = match &mut self.origin {
            Origin::Random(random) => {
                if random.unit() < p {
                    likely[random.up_to(likely.len() as u64 - 1) as usize]
                } else {
                    random.up_to(bound)
                }
            }
            Origin::Replay { choices, next } => replayed(choices, next, bound),
            Origin::Branches(tree) => tree.next(bound),
        };
        self.record(value, bound)
    }

    /// A choice in `0..=bound` drawn as [`choice`](Self::choice) draws one, but at random one of
    /// `likely` with chance `p`, where it's at most `bound`: a domain's edge values, such as the
    /// characters where text handling breaks.
    pub(crate) fn choice_or(&mut self, bound: u64, likely: &[u64], p: f64) -> u64 {
        let value = match &mut self.origin {
            Origin::Random(random) => {
                let edge = (!likely.is_empty() && random.unit() < p)
                    .then(|| likely[random.up_to(likely.len() as u64 - 1) as usize])
                    .filter(|&edge| edge <= bound);
                edge.unwrap_or_else(|| leaning(random, bound))
            }
            Origin::Replay { choices, next } => replayed(choices, next, bound),
            Origin::Branches(tree) => tree.next(bound),
        };
        self.record(value, bound)
    }

    /// A choice in `0..=bound`, `bound` up to 128 bits wide, drawn as [`wider`](Self::wider)
    /// draws one, and at random one of `widths` one try in 16, where there are any.
    pub(crate) fn wide<W: Iterator<Item = u128>>(
        &mut self,
        bound: u128,
        (near, p): (Option<u128>, f64),
        widths: impl Fn() -> W,
    ) -> u128 {
        if let Ok(bound) = u64::try_from(bound) {
            // One choice, as nearly every number is, drawn with nothing allocated.
            let value = match &mut self.origin {
                Origin::Random(random) if self.written.is_empty() => {
                    let near = near.map(|near| near as u64);
                    wide::one_at_random(random, bound, (near, p), widths)
                }
                Origin::Random(_) => self.written.pop().unwrap_or_default().min(bound),
                Origin::Replay { choices, next } => replayed(choices, next, bound),
                Origin::Branches(tree) => tree.next(bound),
            };
            return self.record(value, bound).into();
        }
        let bound = wide::limbs_of(bound);
        let near = near.map(|near| wide::limbs_as(near, bound.len()));
        let widths: Vec<Vec<u64>> = widths()
            .map(|width| wide::limbs_as(width, bound.len()))
            .collect();
        let limbs = self.wider(&bound, (near.as_deref(), p), &widths);
        limbs
            .iter()
            .fold(0, |index, &limb| (index << 64) | u128::from(limb))
    }

    /// A choice in `0..=bound`, `bound` as wide as it needs, as its 64-bit limbs, the most
    /// significant first, the first not 0 unless it's the only one: kept as one 64-bit choice for
    /// each (decision 87). Each choice's bound is `bound`'s own 64 bits at that place while every
    /// choice before it equals `bound`'s, else 2^64-1, so the choices' order is the index's. At
    /// random the index is drawn whole, leaning as [`choice`](Self::choice) leans, and is `near`,
    /// as many limbs as `bound` and at most it, with its chance; and one of `widths`, each as many
    /// limbs and at most it, one try in 16 besides: a whole number's widths, where narrowing and
    /// overflow break (decision 149).
    pub(crate) fn wider(
        &mut self,
        bound: &[u64],
        near: (Option<&[u64]>, f64),
        widths: &[Vec<u64>],
    ) -> Vec<u64> {
        let drawn: Vec<u64> = match &mut self.origin {
            Origin::Random(random) if self.written.is_empty() => {
                wide::at_random(random, bound, near, widths)
            }
            Origin::Random(_) => bound
                .iter()
                .map(|_| self.written.pop().unwrap_or_default())
                .collect(),
            Origin::Replay { choices, next } => bound
                .iter()
                .map(|_| replayed(choices, next, u64::MAX))
                .collect(),
            Origin::Branches(tree) => wide::replayed(bound, |most| tree.next(most)),
        };
        let mut on_bound = true;
        let mut limbs = Vec::with_capacity(bound.len());
        for (&most, limb) in bound.iter().zip(drawn) {
            let limb_bound = if on_bound { most } else { u64::MAX };
            let limb = self.record(limb.min(limb_bound), limb_bound);
            on_bound &= limb == most;
            limbs.push(limb);
        }
        limbs
    }

    /// A choice of 0 or 1, kept as `1/1` or `0/1`: drawn at random, true with chance `p`.
    pub fn flag(&mut self, p: f64) -> bool {
        if let Some(value) = self.written(1) {
            return self.record(value, 1) == 1;
        }
        let value = match &mut self.origin {
            Origin::Random(random) => u64::from(random.unit() < p),
            Origin::Replay { choices, next } => replayed(choices, next, 1),
            Origin::Branches(tree) => tree.next(1),
        };
        self.record(value, 1) == 1
    }

    /// Whether a domain draws one of its edges this time: at random, with chance `p`. Unlike a
    /// [`flag`](Self::flag), it's kept with itself as its bound, `0/0` or `1/1`: a replay and the
    /// shrinker read it as a flag, but `.exhaustively()`, which turns each choice up to its bound,
    /// never turns a `0/0`, so it runs each value once, by the plain path (Java's `edge`).
    pub(crate) fn edge(&mut self, p: f64) -> bool {
        let value = match &mut self.origin {
            Origin::Random(random) => u64::from(random.unit() < p),
            Origin::Replay { choices, next } => replayed(choices, next, 1),
            Origin::Branches(tree) => tree.next(1),
        };
        self.record(value, value) == 1
    }

    /// The choices drawn so far, in order, each with the bound it was drawn under.
    pub fn choices(&self) -> Choices {
        Choices::from(self.drawn.clone())
    }

    fn record(&mut self, value: u64, bound: u64) -> u64 {
        let choice = Choice { value, bound };
        self.drawn.push(choice);
        if let Some(noted) = &self.noted {
            noted
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push(choice);
        }
        value
    }
}

/// The next replayed value, clamped to `bound`; 0 once the choices run out.
fn replayed(choices: &[Choice], next: &mut usize, bound: u64) -> u64 {
    let value = choices
        .get(*next)
        .map_or(0, |choice| choice.value.min(bound));
    *next += 1;
    value
}

/// The bound one time in 16; else uniform up to 3, 255 or the bound, each a third of the rest.
fn leaning(random: &mut SplitMix64, bound: u64) -> u64 {
    let bucket = random.next() % 16;
    if bucket == 0 {
        return bound;
    }
    let most = match bucket % 3 {
        0 => 3,
        1 => 255,
        _ => u64::MAX,
    };
    random.up_to(most.min(bound))
}

/// SplitMix64: each value the next of a 64-bit counter's walk, its bits spread by [`mixed`].
pub(crate) struct SplitMix64(pub(crate) u64);

impl SplitMix64 {
    const GAMMA: u64 = 0x9E37_79B9_7F4A_7C15;

    pub(crate) fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(Self::GAMMA);
        mixed(self.0)
    }

    /// Uniform in `0..=bound`, without the bias a remainder would give the small values.
    pub(crate) fn up_to(&mut self, bound: u64) -> u64 {
        let Some(span) = bound.checked_add(1) else {
            return self.next();
        };
        // Lemire's method: the high half of a 128-bit product, redrawn in the sliver that would
        // make some values one more likely than the rest.
        let floor = span.wrapping_neg() % span;
        loop {
            let product = u128::from(self.next()) * u128::from(span);
            if (product as u64) >= floor {
                return (product >> 64) as u64;
            }
        }
    }

    pub(crate) fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 * (1.0 / (1_u64 << 53) as f64)
    }
}

/// `value`'s bits spread over all 64, so inputs a few apart give outputs nothing alike (Stafford's
/// mix 13, SplitMix64's finaliser).
pub(crate) fn mixed(value: u64) -> u64 {
    let bits = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    let bits = (bits ^ (bits >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    bits ^ (bits >> 31)
}

mod holes;
mod swarm;
#[cfg(test)]
mod tests;
mod wide;

pub(crate) use holes::Hole;
use holes::Inside;
use swarm::Swarm;
