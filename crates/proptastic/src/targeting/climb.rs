//! The climb toward one label's highest score (decision 177), step for step as Java's. Each of its
//! tries starts from the best so far, in one of two ways: joined to another good one, the best up
//! to a point, then the other from any point, so what each got right adds up and a list gets
//! longer; or with a few choices changed. The way that has been paying off is taken more often. A
//! change of one choice that scored higher is made again, twice as far, until it stops helping,
//! then half as far until there's nothing left of it.

use proptastic_files::choices::{Choice, Choices};

use crate::mutations::changed;
use crate::splittable::Splittable;

/// How many of the best tries are kept to join to: few, so each is worth joining.
const GOOD: usize = 8;

/// A way to make a try: how many it made, and how many of them scored higher than any before.
#[derive(Default)]
struct Way {
    made: u32,
    paid: u32,
}

impl Way {
    /// How often it pays, as if it had once in two tries before any.
    fn odds(&self) -> f64 {
        (f64::from(self.paid) + 1.0) / (f64::from(self.made) + 2.0)
    }

    fn made(&mut self, higher: bool) {
        self.made += 1;
        self.paid += u32::from(higher);
    }
}

/// How the try that's running was made.
#[derive(Clone, Copy, PartialEq)]
enum Running {
    Join,
    Change,
    /// A change that helped, made again: taken whenever there is one, so it has no odds.
    Again,
}

/// A change of one choice: which, and how far it moved, down as its two's complement.
#[derive(Clone, Copy)]
struct Moved {
    at: usize,
    by: i64,
}

/// A label's best tries, and how the climb has been getting on.
#[derive(Default)]
pub(super) struct Climb {
    /// The best tries, the highest score first, and of one score the first found.
    good: Vec<(f64, Choices)>,
    join: Way,
    change: Way,
    /// None once the try's score is known.
    running: Option<Running>,
    /// The last change of one choice, while it helps.
    moved: Option<Moved>,
}

impl Climb {
    /// The highest score so far, once a try has scored.
    pub(super) fn best(&self) -> f64 {
        self.good[0].0
    }

    /// Keeps a try's score, and learns from it if it's the one this climb made.
    pub(super) fn scored(&mut self, score: f64, drawn: impl Fn() -> Choices) {
        self.settle(!self.good.is_empty() && score > self.best());
        let place = self.good.partition_point(|(kept, _)| *kept >= score);
        if place < GOOD {
            self.good.insert(place, (score, drawn()));
            self.good.truncate(GOOD);
        }
    }

    /// The next try's choices, once a try has scored.
    pub(super) fn next(&mut self, random: &mut Splittable) -> Choices {
        self.settle(false); // one that said no score, such as a discarded one, didn't help
        let from = self.good[0].1.choices().to_vec();
        if from.is_empty() {
            return Choices::from(from);
        }
        if let Some(further) = self.further(&from) {
            self.running = Some(Running::Again);
            return Choices::from(further);
        }
        let join = self.join.odds();
        if random.next_double() * (join + self.change.odds()) < join {
            self.running = Some(Running::Join);
            let other = &self.good[below(random, self.good.len())].1;
            return joined(random, from, other.choices());
        }
        self.running = Some(Running::Change);
        Choices::from(if random.next_boolean() {
            self.changed_one(random, from)
        } else {
            self.changed_few(random, from)
        })
    }

    /// Learns whether the try that's running scored higher than any before it.
    fn settle(&mut self, higher: bool) {
        let Some(running) = self.running.take() else {
            return;
        };
        match running {
            Running::Join => self.join.made(higher),
            Running::Change => self.change.made(higher),
            Running::Again => {}
        }
        let again = running == Running::Again;
        self.moved = self
            .moved
            .map(|Moved { at, by }| {
                let by = match (higher, again) {
                    (true, true) if by.wrapping_abs() < i64::MAX / 2 => by.wrapping_mul(2),
                    (true, _) => by,
                    (false, true) => by / 2,
                    (false, false) => 0,
                };
                Moved { at, by }
            })
            .filter(|moved| moved.by != 0);
    }

    /// The last change that helped, made again; none if none did or it's at the choice's end.
    fn further(&mut self, from: &[Choice]) -> Option<Vec<Choice>> {
        let Moved { at, by } = self.moved?;
        let choice = from.get(at)?;
        let to = choice.value.wrapping_add_signed(by);
        // one that wrapped round moved the other way
        let onward = (to > choice.value) == (by > 0);
        if onward && to <= choice.bound {
            return Some(with(from.to_vec(), at, to));
        }
        self.moved = None;
        None
    }

    fn changed_one(&mut self, random: &mut Splittable, from: Vec<Choice>) -> Vec<Choice> {
        let at = below(random, from.len());
        let Choice { value, bound } = from[at];
        let to = changed(random, value, bound);
        let by = to.wrapping_sub(value) as i64;
        self.moved = Some(Moved { at, by });
        with(from, at, to)
    }

    /// One to three choices changed, as a score may need two to move at once.
    fn changed_few(&mut self, random: &mut Splittable, mut from: Vec<Choice>) -> Vec<Choice> {
        self.moved = None;
        for _ in 0..=random.below(3) {
            let at = below(random, from.len());
            let to = changed(random, from[at].value, from[at].bound);
            from = with(from, at, to);
        }
        from
    }
}

/// The best's choices up to any point, then another's from any point on.
fn joined(random: &mut Splittable, mut from: Vec<Choice>, other: &[Choice]) -> Choices {
    let cut = below(random, from.len() + 1);
    let theirs = below(random, other.len() + 1);
    from.truncate(cut);
    from.extend_from_slice(&other[theirs..]);
    Choices::from(from)
}

fn with(mut choices: Vec<Choice>, at: usize, to: u64) -> Vec<Choice> {
    choices[at].value = to;
    choices
}

/// One of `count`, as Java's `nextInt(count)`.
fn below(random: &mut Splittable, count: usize) -> usize {
    random.below(i32::try_from(count).unwrap_or(i32::MAX)) as usize
}

#[cfg(test)]
mod tests;
