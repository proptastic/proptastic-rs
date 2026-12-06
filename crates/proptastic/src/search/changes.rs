//! A kept input changed into the next one a search runs, as the Java edition's `Mutations` changes
//! one (decision 69): one to four changes, each a choice changed as `target` changes one, a span
//! of up to 8 deleted or duplicated, the input spliced with another kept one, or a span copied
//! from one. Each gives a sequence any domain can replay, as a replay clamps a choice to its bound
//! and reads 0 past the end.

use super::input::Input;
use crate::mutations::changed;
use crate::splittable::Splittable;

/// `from` with one to four changes, taking from one of `others` when a change splices or copies.
pub(crate) fn mutated(random: &mut Splittable, from: &Input, others: &[Input]) -> Input {
    let mut next = from.clone();
    for _ in 0..=random.below(4) {
        let other = if others.is_empty() {
            from
        } else {
            &others[below(random, others.len())]
        };
        next = once(random, &next, other);
    }
    next
}

/// One change of `from`; `other` itself when `from` has no choices.
fn once(random: &mut Splittable, from: &Input, other: &Input) -> Input {
    if from.is_empty() {
        return other.clone();
    }
    match random.below(5) {
        0 => deleted(random, from),
        1 => duplicated(random, from),
        2 => spliced(random, from, other),
        3 => copied(random, from, other),
        _ => changed_one(random, from),
    }
}

fn changed_one(random: &mut Splittable, from: &Input) -> Input {
    let at = below(random, from.len());
    let choice = from.choice(at);
    from.with(at, changed(random, choice.value, choice.bound))
}

/// A span's length and where it starts, within `from`.
fn span(random: &mut Splittable, from: &Input) -> (usize, usize) {
    let span = from.len().min(random.one_to_eight());
    let at = below(random, from.len() - span + 1);
    (at, span)
}

fn deleted(random: &mut Splittable, from: &Input) -> Input {
    let (at, span) = span(random, from);
    Input::joined(&[from.slice(0, at), from.slice(at + span, from.len())])
}

fn duplicated(random: &mut Splittable, from: &Input) -> Input {
    let (at, span) = span(random, from);
    Input::joined(&[
        from.slice(0, at + span),
        from.slice(at, at + span),
        from.slice(at + span, from.len()),
    ])
}

/// This input up to a point, then `other`'s from there.
fn spliced(random: &mut Splittable, from: &Input, other: &Input) -> Input {
    let cut = below(random, from.len() + 1);
    let theirs = cut.min(other.len());
    Input::joined(&[from.slice(0, cut), other.slice(theirs, other.len())])
}

/// A span of `other`'s written over this one's at the same place.
fn copied(random: &mut Splittable, from: &Input, other: &Input) -> Input {
    if other.is_empty() {
        return from.clone();
    }
    let at = below(random, other.len());
    let span = (other.len() - at).min(random.one_to_eight());
    if at >= from.len() {
        return from.clone();
    }
    let end = (at + span).min(from.len());
    Input::joined(&[
        from.slice(0, at),
        other.slice(at, end),
        from.slice(end, from.len()),
    ])
}

/// `nextInt(count)`, `count` above 0, as a place.
pub(crate) fn below(random: &mut Splittable, count: usize) -> usize {
    random.below(i32::try_from(count).unwrap_or(i32::MAX)) as usize
}

#[cfg(test)]
mod tests;
