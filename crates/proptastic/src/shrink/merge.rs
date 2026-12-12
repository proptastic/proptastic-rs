//! Deletions that take something else with them: an element's value with the flag that starts the
//! next element, and an item with one off the size picked for its list.

use proptastic_files::choices::Choice;

use super::{Shrinker, Test, without};
use crate::spans::Label;

impl<T: Test> Shrinker<'_, T> {
    /// Deletes each element's value with the flag that starts the element after it, so the next
    /// element's value takes its place: a long hazard name then `.gIt` becomes `.gIt` alone where
    /// neither element's deletion alone fails. An element is a list's, a set's or a string's, as
    /// the spans say; the flag is the next element's first choice.
    pub(super) async fn merge_elements(&mut self) -> bool {
        let mut progress = false;
        let mut span = 0;
        while span < self.current.spans.len() {
            let spans = &self.current.spans;
            let (from, to) = (spans.from(span), spans.to(span));
            // An element another starts right after: its flag is there, so before the end.
            let merges = spans.label(span) == Label::Element && self.starts_element(to);
            if merges && self.merge_at(from, to).await {
                // The spans are the candidate's now: the one at this place is the next to try.
                progress = true;
            } else {
                span += 1;
            }
        }
        progress
    }

    /// Lowers a size picked just before its list by one, with one of the list's items deleted:
    /// under a `flat_map` that sizes a list, a lower size alone drops the last item, which may be
    /// the one that fails, and deleting an item alone leaves the list short.
    pub(super) async fn lower_sizes(&mut self) -> bool {
        let mut progress = false;
        let mut parent = 0;
        while parent < self.current.spans.len() && !self.spent() {
            progress |= self.lower_size(parent).await;
            parent += 1;
        }
        progress
    }

    /// The size just before the `parent` span lowered by one for each of its items that can go.
    async fn lower_size(&mut self, parent: usize) -> bool {
        let mut progress = false;
        let mut item = 0;
        // A try past the budget is refused, as one tried before is, so this needs no check of
        // its own.
        while let Some(lowered) = self.lower_size_without(parent, item) {
            if self.try_it(lowered).await {
                progress = true;
            } else {
                item += 1;
            }
        }
        progress
    }

    /// The best with `parent`'s size one lower and its `item` deleted; none once every item has
    /// been tried, where no size can go lower, or where a lower size drew no such list.
    fn lower_size_without(&self, parent: usize, item: usize) -> Option<Vec<Choice>> {
        if parent >= self.current.spans.len() {
            return None;
        }
        let size = self.current.spans.from(parent).checked_sub(1)?;
        let place = self.items_in(parent).get(item)?.clone();
        let mut lowered = without(&self.current.choices, place.start, place.len());
        lowered[size].value = lowered[size].value.checked_sub(1)?;
        Some(lowered)
    }

    /// Deletes the element at `from`, up to `to`, where the next element's flag is, its value with
    /// that flag: after the element's own flag, as a list's elements each have one, or from its
    /// start, as an element drawn with none does, such as a path's first name.
    async fn merge_at(&mut self, from: usize, to: usize) -> bool {
        for value in [from + 1, from] {
            let merged = without(&self.current.choices, value, to + 1 - value);
            if self.try_it(merged).await {
                return true;
            }
        }
        false
    }

    /// Whether an element's span starts at `at`, after the one that ends there.
    fn starts_element(&self, at: usize) -> bool {
        let spans = &self.current.spans;
        let next = spans.innermost(at, &[Label::Element]);
        next.is_some_and(|next| spans.from(next) == at)
    }
}
