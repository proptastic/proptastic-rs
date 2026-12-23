//! What the harness asks of a benchmark's program, whatever its property is given.

use std::fmt::{Debug, Display};
use std::hash::Hash;

use proptastic_files::choices::Choices;

use super::distance::Labels;
use crate::Domain;

pub(super) trait Benchmark: 'static {
    /// What a property is given, printed as the paper prints it.
    type Input: Clone + Eq + Hash + Debug + Display + Labels + 'static;
    /// The ways to draw it.
    type Way: Copy + Debug;
    /// What a search keeps between tasks.
    type Known: Default;

    /// Every how many tasks the everyday run shrinks one, from one seed, to stay quick.
    const EVERYDAY: usize;
    /// How many tries it looks for a failure in, fewer than a person who measures gives it.
    const EVERYDAY_TRIES: u32 = 2_000;

    fn name(&self) -> &'static str;

    fn tasks(&self) -> Vec<Task<Self::Input>>;

    /// What the task's property is given, drawn by `way`: several draws, as its own arguments
    /// would be.
    fn inputs(
        &'static self,
        way: Self::Way,
        task: &Task<Self::Input>,
    ) -> Box<dyn Domain<Self::Input>>;

    /// The simplest choices that draw `input` by `way`, if any do.
    fn choices_of(
        &'static self,
        way: Self::Way,
        task: &Task<Self::Input>,
        input: &Self::Input,
    ) -> Option<Choices>;

    /// The property's precondition.
    fn valid(&self, task: &Task<Self::Input>, input: &Self::Input) -> bool;

    /// Whether the property holds of `input`, which is valid.
    fn holds(&self, task: &Task<Self::Input>, input: &Self::Input) -> bool;

    fn size(&self, input: &Self::Input) -> usize;

    /// Every failure of the smallest size up to `most` that has any.
    fn smallest(
        &self,
        task: &Task<Self::Input>,
        most: usize,
        known: &mut Self::Known,
    ) -> Option<Vec<Self::Input>>;

    /// The smallest failures of a task, as we found them before: where the paper prints none, or
    /// where a search for those tied with the printed one, which is first, takes too long.
    fn ours(&self, _task: &Task<Self::Input>) -> Vec<Self::Input> {
        vec![]
    }
}

/// A bug, a property it breaks, and the smallest failure the paper prints, if it found one.
#[derive(Debug)]
pub(super) struct Task<I> {
    pub property: &'static str,
    pub bug: &'static str,
    pub printed: Option<I>,
}

impl<I> Task<I> {
    /// The task on a line of a program's file: its property, bug and answer.
    pub(super) fn read(line: &'static str, answer: fn(&str) -> I) -> Self {
        let mut words = line.splitn(3, ' ');
        let mut word = || words.next().unwrap();
        let (property, bug, printed) = (word(), word(), word());
        Self {
            property,
            bug,
            printed: (printed != "-").then(|| answer(printed)),
        }
    }
}
