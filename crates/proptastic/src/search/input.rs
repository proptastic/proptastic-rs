//! [`Input`], an input as a search keeps and changes it: its choices, and for each, how its
//! domain turns a number into it, where the domain said, so a compared number goes in as the
//! choice that draws it (decision 71).

use proptastic_files::choices::{Choice, Choices};

use crate::Source;
use crate::domains::Whole;

/// A choice sequence, each choice with the range that turns a number into it, where an integer
/// was drawn in it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Input {
    choices: Vec<Choice>,
    encodings: Vec<Option<Whole>>,
}

impl Input {
    /// What `source` drew, with how each integer it drew was encoded.
    pub(crate) fn drawn(source: &Source) -> Self {
        let choices = source.choices().choices().to_vec();
        let mut encodings = vec![None; choices.len()];
        for (at, whole) in source.encodings() {
            if let Some(encoding) = encodings.get_mut(*at) {
                *encoding = Some(whole.clone());
            }
        }
        Self { choices, encodings }
    }

    pub(crate) fn choices(&self) -> Choices {
        Choices::from(self.choices.clone())
    }

    pub(crate) fn len(&self) -> usize {
        self.choices.len()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.choices.is_empty()
    }

    pub(crate) fn choice(&self, at: usize) -> Choice {
        self.choices[at]
    }

    pub(crate) fn encoding(&self, at: usize) -> Option<&Whole> {
        self.encodings[at].as_ref()
    }

    /// This input with the choice at `at` given `value`.
    pub(crate) fn with(&self, at: usize, value: u64) -> Self {
        let mut changed = self.clone();
        changed.choices[at].value = value;
        changed
    }

    /// The choices from `from` up to `to`, each with its encoding.
    pub(crate) fn slice(&self, from: usize, to: usize) -> Self {
        Self {
            choices: self.choices[from..to].to_vec(),
            encodings: self.encodings[from..to].to_vec(),
        }
    }

    /// `parts`, one after another.
    pub(crate) fn joined(parts: &[Self]) -> Self {
        Self {
            choices: parts.iter().flat_map(|part| part.choices.clone()).collect(),
            encodings: parts
                .iter()
                .flat_map(|part| part.encodings.clone())
                .collect(),
        }
    }
}
