//! Gathering: a choice's value spread over the others of its bound, and the item that held it
//! deleted, so a sum of items up to a bound shrinks to the fewest full ones.

use super::{Shrinker, Test, without};
use crate::spans::Label;

/// What a gathered item is: an element, an entry or a step, as the spans say.
const ITEMS: [Label; 3] = [Label::Element, Label::Entry, Label::Step];

/// The choices an item is: from its flag, if it has one, to its last.
#[derive(Debug, Clone, Copy)]
struct Item {
    from: usize,
    length: usize,
}

impl Item {
    fn holds(self, at: usize) -> bool {
        (self.from..self.from + self.length).contains(&at)
    }
}

impl<T: Test> Shrinker<'_, T> {
    /// Empties each choice into the room the others of its bound have, up to their bound, and
    /// deletes the item that holds it: a sum of 5,000 of items up to 1,000 shrinks to five 1,000s,
    /// where lowering or deleting any one item alone drops the sum below and passes. An item drawn
    /// from 1, whose choice is one less than its value, is spread as one more than its choice too.
    pub(super) async fn gather_each(&mut self) -> bool {
        let mut progress = false;
        let mut from = self.len().saturating_sub(1);
        while from > 0 && !self.spent() {
            let item = (from < self.len() && self.bound(from) > 1)
                .then(|| self.item_of(from))
                .flatten();
            if let Some(item) = item {
                progress |= (self.value(from) > 0 && self.spread(from, item, 0).await)
                    || self.spread(from, item, 1).await;
            }
            from -= 1;
        }
        progress
    }

    /// The item the choice at `from` is part of: the innermost element, entry or step that holds
    /// it, as the draws' spans say, however many choices sit between its flag and this one, such as
    /// a step's pick. Where no span says, as for choices written by hand, the choice and its
    /// flag, the choice of bound 1 before it past any of bound 0; none if no flag is there.
    fn item_of(&self, from: usize) -> Option<Item> {
        let spans = &self.current.spans;
        if let Some(span) = spans.innermost(from, &ITEMS) {
            return Some(Item {
                from: spans.from(span),
                length: spans.length(span),
            });
        }
        let mut flag = from - 1;
        while flag > 0 && self.bound(flag) == 0 {
            flag -= 1;
        }
        (self.bound(flag) == 1).then_some(Item {
            from: flag,
            length: from - flag + 1,
        })
    }

    /// The choice at `from`'s value and `extra` spread over the room the choices of its bound
    /// outside its `item` have, first come first filled, then the item deleted; nothing if they
    /// haven't room for it.
    async fn spread(&mut self, from: usize, item: Item, extra: u64) -> bool {
        let bound = self.bound(from);
        // Java's sums are signed, so no choice of a bound past the largest signed one takes any.
        if bound > i64::MAX as u64 {
            return false;
        }
        let mut choices = self.current.choices.clone();
        let mut left = choices[from].value + extra;
        for (at, choice) in choices.iter_mut().enumerate() {
            if left > 0 && !item.holds(at) && choice.bound == bound {
                let moved = left.min(bound - choice.value);
                choice.value += moved;
                left -= moved;
            }
        }
        left == 0 && self.try_it(without(&choices, item.from, item.length)).await
    }
}
