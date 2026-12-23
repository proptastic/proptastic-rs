//! [`Branches`], a try's choices as the tree its branches make: what each branch drew itself, and
//! the branches inside it, as Java's `Branches` keeps them. In a flat sequence a tree's height, one
//! lower, moves every later choice to another draw; here each branch keeps its own, so the tree
//! can change shape and stay the tree it was (decision 207).

use proptastic_files::choices::Choice;

use crate::spans::Label;
use crate::typed::Typed;

/// Where [`Branches`] has what no branch drew.
pub(crate) const TOP: usize = 0;

/// What one branch drew, or what no branch did.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
struct Part {
    /// The choices drawn outside the branches in it.
    own: Vec<Choice>,
    /// The parts drawn straight inside it, in order.
    inner: Vec<usize>,
}

/// What's drawn outside any branch, then each branch, in the order they opened.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct Branches(Vec<Part>);

impl Branches {
    /// The branches of `drawn`, by its spans; none where it drew no recursive value.
    pub(crate) fn of(drawn: &Typed) -> Option<Self> {
        let spans = &drawn.spans;
        let branches: Vec<usize> = (0..spans.len())
            .filter(|&span| spans.label(span) == Label::Branch)
            .collect();
        if branches.is_empty() {
            return None;
        }
        let mut parts = vec![Part::default(); branches.len() + 1];
        let mut holder = vec![TOP; drawn.choices.len()];
        for (place, &span) in branches.iter().enumerate() {
            let part = place + 1;
            let outer = std::iter::successors(spans.parent(span), |&outer| spans.parent(outer))
                .find_map(|outer| branches.binary_search(&outer).ok());
            parts[outer.map_or(TOP, |outer| outer + 1)].inner.push(part);
            // A branch opens after the one it's in, so the innermost is written last.
            holder[spans.from(span)..spans.to(span)].fill(part);
        }
        for (&part, &choice) in holder.iter().zip(&drawn.choices) {
            parts[part].own.push(choice);
        }
        Some(Self(parts))
    }

    /// How many parts there are: the top, then each branch.
    pub(crate) fn len(&self) -> usize {
        self.0.len()
    }

    /// The choices `part` drew itself.
    pub(crate) fn own(&self, part: usize) -> &[Choice] {
        &self.0[part].own
    }

    /// The part `part` is straight inside; [`TOP`] for a branch in no other.
    pub(crate) fn outer(&self, part: usize) -> usize {
        let holds = |each: &Part| each.inner.contains(&part);
        self.0.iter().position(holds).unwrap_or(TOP)
    }

    /// Every branch inside `part`, at any depth, each before those in it.
    pub(crate) fn inside(&self, part: usize) -> Vec<usize> {
        let mut all = Vec::new();
        for &each in &self.0[part].inner {
            all.push(each);
            all.extend(self.inside(each));
        }
        all
    }

    /// These, with `part`'s own choice at `at` made `value`.
    pub(crate) fn with(&self, part: usize, at: usize, value: u64) -> Self {
        let mut changed = self.clone();
        changed.0[part].own[at].value = value;
        changed
    }

    /// These, with the branch `inner` where the branch `outer` was.
    pub(crate) fn replaced(&self, outer: usize, inner: usize) -> Self {
        let mut changed = self.clone();
        for part in &mut changed.0 {
            for each in part.inner.iter_mut().filter(|each| **each == outer) {
                *each = inner;
            }
        }
        changed
    }

    /// Where `part`'s own choices have a number, one with more than two values: the rest are flags,
    /// or an edge's.
    pub(crate) fn numbers(&self, part: usize) -> Vec<usize> {
        let own = self.own(part);
        (0..own.len())
            .filter(|&at| !is_flag(own[at].bound))
            .collect()
    }
}

fn is_flag(bound: u64) -> bool {
    bound <= 1
}

/// A branch open in a replay: its span and its part, none where the tree had no such branch, and
/// how far it's read.
#[derive(Default)]
struct Open {
    span: Option<usize>,
    part: Option<usize>,
    at: usize,
    branch: usize,
}

/// [`Branches`] replayed, keeping each draw's span: a branch the replay opens reads the next branch
/// inside the one it was in, and a draw the next choice there of its kind, a flag or a number. What
/// there's none left of is 0, a value's simplest.
pub(crate) struct Replay {
    tree: Branches,
    open: Vec<Open>,
}

impl Replay {
    pub(crate) fn new(tree: Branches) -> Self {
        let top = Open {
            part: Some(TOP),
            ..Open::default()
        };
        Self {
            tree,
            open: vec![top],
        }
    }

    /// A branch opened, its span `span`.
    pub(crate) fn opened(&mut self, span: usize) {
        let part = self.open.last_mut().and_then(|within| {
            let place = within.branch;
            within.branch += 1;
            self.tree.0[within.part?].inner.get(place).copied()
        });
        self.open.push(Open {
            span: Some(span),
            part,
            ..Open::default()
        });
    }

    /// The branches whose spans have `ended`, closed.
    pub(crate) fn closed(&mut self, ended: impl Fn(usize) -> bool) {
        while let Some(span) = self.open.last().and_then(|open| open.span) {
            if !ended(span) {
                break;
            }
            self.open.pop();
        }
    }

    /// The next choice of a draw up to `bound`.
    pub(crate) fn next(&mut self, bound: u64) -> u64 {
        let next = self.open.last_mut().and_then(|open| {
            let own = &self.tree.0[open.part?].own;
            let of_its_kind = |at: &usize| is_flag(own[*at].bound) == is_flag(bound);
            let at = (open.at..own.len()).find(of_its_kind)?;
            open.at = at + 1;
            Some(own[at].value)
        });
        next.map_or(0, |value| value.min(bound))
    }
}

#[cfg(test)]
pub(crate) mod tests;
