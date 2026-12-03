//! A choice sequence as the library's files write it: each choice its value and the bound it was
//! drawn under, unsigned, separated by spaces, `1/1 124/255 0/1`. A counterexample file's and a
//! corpus entry's `choices=` line hold one; replaying it gives the same input.

use std::fmt;

/// One choice: its value, and the bound it was drawn under; `None` when the file gave none, as an
/// older file may, which the library reads as any value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Choice {
    pub value: u64,
    pub bound: Option<u64>,
}

/// A choice sequence, and its text as the file wrote it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choices {
    text: String,
    choices: Vec<Choice>,
}

impl Choices {
    /// Reads `text`, as a `choices=` line holds it after the `=`; what isn't a choice is said.
    pub fn parse(text: &str) -> Result<Self, String> {
        let text = text.trim();
        let choices = text
            .split_ascii_whitespace()
            .map(choice)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            text: text.to_string(),
            choices,
        })
    }

    /// The text as the file wrote it, trimmed: what a counterexample's id and a corpus entry's
    /// name are worked from, never written again from the numbers.
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn choices(&self) -> &[Choice] {
        &self.choices
    }

    pub fn len(&self) -> usize {
        self.choices.len()
    }

    pub fn is_empty(&self) -> bool {
        self.choices.is_empty()
    }
}

impl fmt::Display for Choices {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

fn choice(word: &str) -> Result<Choice, String> {
    let (value, bound) = match word.split_once('/') {
        Some((value, bound)) => (value, Some(bound)),
        None => (word, None),
    };
    let number = |digits: &str| {
        digits.parse::<u64>().map_err(|_| {
            format!("`{word}` isn't a choice, which is a value and its bound, as `124/255`")
        })
    };
    Ok(Choice {
        value: number(value)?,
        bound: bound.map(number).transpose()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_are_read_with_their_bounds() {
        let choices = Choices::parse(" 1/1 124/255 0/18446744073709551615 7\n").unwrap();
        assert_eq!(choices.text(), "1/1 124/255 0/18446744073709551615 7");
        assert_eq!(choices.to_string(), choices.text());
        assert_eq!(choices.len(), 4);
        assert!(!choices.is_empty());
        assert_eq!(
            choices.choices()[1],
            Choice {
                value: 124,
                bound: Some(255)
            }
        );
        assert_eq!(choices.choices()[2].bound, Some(u64::MAX));
        assert_eq!(choices.choices()[3].bound, None);
    }

    #[test]
    fn no_choices_is_an_empty_sequence() {
        let choices = Choices::parse("").unwrap();
        assert!(choices.is_empty());
        assert_eq!(choices.text(), "");
    }

    #[test]
    fn what_isnt_a_choice_is_said() {
        for text in ["1/x", "-1/2", "1/2/3", "a"] {
            let error = Choices::parse(text).unwrap_err();
            assert!(error.contains("isn't a choice"), "{text}: {error}");
        }
    }
}
