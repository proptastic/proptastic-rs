//! Sorting: the items of a list, a map or a stateful test put in order, the simplest first.

use std::cmp::Ordering;

use proptastic_files::choices::Choice;

use super::{ITEMS, Shrinker, Test, Typed};
use crate::spans::Label;

/// Where an item's choices are, without the flag that starts it.
pub(super) type Place = std::ops::Range<usize>;

impl<T: Test> Shrinker<'_, T> {
    /// Puts the items of each list, map or stateful test in order, the one whose choices are
    /// lowest first: `[300, 100, 200]` to `[100, 200, 300]` in one run, however far each has to
    /// move. Where the order is part of what fails, each two side by side are tried alone instead.
    /// So are a tuple's fields and a property's draws: two names swap whole.
    pub(super) async fn sort_items(&mut self) -> bool {
        let mut progress = false;
        let mut parent = 0;
        while parent < self.current.spans.len() && !self.spent() {
            progress |= self.sort(Some(parent), &ITEMS).await
                || self.sort(Some(parent), &[Label::Field]).await;
            parent += 1;
        }
        // A property's draws, which no other span holds.
        progress |= self.sort(None, &[Label::Draw]).await;
        progress
    }

    /// Puts the spans of `kinds` straight inside `parent` in order, those outside any span where it's
    /// none.
    async fn sort(&mut self, parent: Option<usize>, kinds: &[Label]) -> bool {
        let items = places_in(&self.current, parent, kinds);
        let sorted = in_order(&self.current.choices, &items);
        sorted != items
            && (self.arrange(&items, &sorted).await || self.sort_pairs(parent, kinds).await)
    }

    /// Swaps each two spans of `kinds` inside `parent` side by side when the later is lower.
    async fn sort_pairs(&mut self, parent: Option<usize>, kinds: &[Label]) -> bool {
        let mut progress = false;
        let mut items = places_in(&self.current, parent, kinds);
        let mut at = 0;
        while at + 1 < items.len() && !self.spent() {
            if compare(&self.current.choices, &items[at], &items[at + 1]).is_gt() {
                let mut swapped = items.clone();
                swapped.swap(at, at + 1);
                progress |= self.arrange(&items, &swapped).await;
                items = places_in(&self.current, parent, kinds);
            }
            at += 1;
        }
        progress
    }

    /// The items drawn straight inside the `parent` span, without their flags.
    pub(super) fn items_in(&self, parent: usize) -> Vec<Place> {
        places_in(&self.current, Some(parent), &ITEMS)
    }

    /// The best with `items` in the order `arranged`, what's between them left in place.
    async fn arrange(&mut self, items: &[Place], arranged: &[Place]) -> bool {
        self.try_it(rearranged(&self.current.choices, items, arranged))
            .await
    }
}

// These take no test, so they're compiled here once, not in each crate with a property, where a
// search would count their branches among that crate's own.

/// `items`, the one whose choices are lowest first.
fn in_order(choices: &[Choice], items: &[Place]) -> Vec<Place> {
    let mut sorted = items.to_vec();
    sorted.sort_by(|a, b| compare(choices, a, b));
    sorted
}

/// Which of two items is simpler, by their choices in turn.
fn compare(choices: &[Choice], a: &Place, b: &Place) -> Ordering {
    let values = |item: &Place| choices[item.clone()].iter().map(|choice| choice.value);
    values(a).cmp(values(b))
}

/// The spans of `kinds` drawn straight inside the `parent` span, an item without the flag that
/// starts it: a list's first items may have none, where it has a least size, so flags stay where
/// they are.
fn places_in(best: &Typed, parent: Option<usize>, kinds: &[Label]) -> Vec<Place> {
    let spans = &best.spans;
    let flag = Choice { value: 1, bound: 1 };
    let places = spans.inside(parent, kinds).into_iter().map(|span| {
        let (from, to) = (spans.from(span), spans.to(span));
        let flagged =
            ITEMS.contains(&spans.label(span)) && to - from > 1 && best.choices[from] == flag;
        from + usize::from(flagged)..to
    });
    places.collect()
}

/// `choices` with `items` in the order `arranged`, what's between them left in place.
fn rearranged(choices: &[Choice], items: &[Place], arranged: &[Place]) -> Vec<Choice> {
    let mut candidate = Vec::with_capacity(choices.len());
    let mut past = 0;
    for (place, item) in items.iter().zip(arranged) {
        candidate.extend_from_slice(&choices[past..place.start]);
        candidate.extend_from_slice(&choices[item.clone()]);
        past = place.end;
    }
    candidate.extend_from_slice(&choices[past..]);
    candidate
}
