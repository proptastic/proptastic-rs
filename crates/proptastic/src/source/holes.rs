//! A replay with parts drawn afresh: each part a span the replay opens, its choices drawn at random
//! in place of the ones it read, the replay going on after them as before. So the explain phase can
//! ask whether a part of a value mattered, a field of a struct or an element of a list, as it asks
//! of a whole draw (decision 192), with every other part held as shrinking left it, however many
//! choices the part drew afresh takes.

use proptastic_files::choices::Choice;

use super::{Origin, Source, SplitMix64};
use crate::spans::Label;

/// A part of a replay to draw afresh: the span labelled `label`, `depth` spans deep, that opens at
/// the replay's choice `from` and ends before its choice `to`, drawn from a stream of its own,
/// `seed`'s, or as the simplest value it draws, every choice 0, where there's no seed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Hole {
    pub from: usize,
    pub to: usize,
    pub label: Label,
    pub depth: usize,
    pub seed: Option<u64>,
}

/// The part being drawn afresh: its span, where the replay goes on once it ends, and the replay's
/// choices.
pub(super) struct Inside {
    span: usize,
    resume: usize,
    choices: Vec<Choice>,
}

impl Source {
    /// `choices` read back as [`spanned`](Self::spanned) reads them, but each of `holes` drawn
    /// afresh where its span opens.
    pub(crate) fn holed(choices: &[Choice], holes: Vec<Hole>) -> Self {
        Self {
            holes,
            ..Self::spanned(choices)
        }
    }

    /// Starts drawing afresh if `span`, labelled `label`, opening at the choice `from`, `depth`
    /// spans deep, is one of the holes: from the place it opens, as replayed.
    pub(super) fn hole_at(&mut self, span: usize, label: Label, from: usize, depth: usize) {
        if self.holes.is_empty() || self.inside.is_some() {
            return;
        }
        let Origin::Replay { next, .. } = &self.origin else {
            return;
        };
        // The replay reads its choice `next` next, as the draw's `mark()`: so `from` is the
        // replay's choice this far back from it.
        let Some(at) = (*next + from).checked_sub(self.mark()) else {
            return;
        };
        let matches = |hole: &Hole| hole.from == at && hole.label == label && hole.depth == depth;
        let Some(place) = self.holes.iter().position(matches) else {
            return;
        };
        let hole = self.holes.remove(place);
        let fresh = match hole.seed {
            Some(seed) => Origin::Random(SplitMix64(seed)),
            None => Origin::Replay {
                choices: Vec::new(),
                next: 0,
            },
        };
        if let Origin::Replay { choices, .. } = std::mem::replace(&mut self.origin, fresh) {
            self.inside = Some(Inside {
                span,
                resume: hole.to,
                choices,
            });
        }
    }

    /// Goes back to the replay, after the part's own choices, once the part drawn afresh ends.
    pub(super) fn hole_closed(&mut self) {
        let ended = match (&self.inside, &self.spans) {
            (Some(inside), Some(spans)) => spans.closed(inside.span),
            _ => false,
        };
        if let Some(inside) = self.inside.take_if(|_| ended) {
            self.origin = Origin::Replay {
                choices: inside.choices,
                next: inside.resume,
            };
            self.written.clear();
        }
    }
}

