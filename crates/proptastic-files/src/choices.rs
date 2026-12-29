//! A choice sequence as the library's files write it: each choice its value and the bound it was
//! drawn under, unsigned, separated by spaces, `1/1 124/255 0/1`. A counterexample file's and a
//! corpus entry's `choices=` line hold one; replaying it gives the same input.
//!
//! The text is the contract's (`counterexamples.choices`), pinned as a grammar:
//!
//! ```text
//! choices = [ choice *( SP choice ) ]
//! choice  = number [ "/" number ]
//! number  = "0" / %x31-39 *%x30-39   ; unsigned, at most 18446744073709551615
//! ```
//!
//! ASCII digits only, no sign, no leading zero, exactly one space between choices and none around
//! them. A value alone, `7`, is read as bound 2^64-1, any value, and written with it. Anything else
//! is refused rather than guessed at.

use std::fmt;
use std::sync::OnceLock;

/// One choice: its value, and the largest value it could take.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Choice {
    /// The value drawn, from 0 up to [`bound`](Choice::bound).
    pub value: u64,
    /// The largest value the choice could take: `u64::MAX` when any value could be drawn.
    pub bound: u64,
}

/// A choice sequence, and its text as the file wrote it, or, for choices a run drew, as a writer
/// writes them, worked out once it's asked for: a run draws many sequences and writes few.
#[derive(Debug, Clone)]
pub struct Choices {
    text: OnceLock<String>,
    choices: Vec<Choice>,
}

impl Choices {
    /// Reads `text`, exactly as a `choices=` line holds it after the `=`; what breaks the grammar
    /// is said.
    ///
    /// # Errors
    ///
    /// When `text` breaks the grammar, saying where and how.
    pub fn parse(text: &str) -> Result<Self, String> {
        let choices = if text.is_empty() {
            Vec::new()
        } else {
            text.split(' ')
                .map(|word| choice(word, text))
                .collect::<Result<Vec<_>, _>>()?
        };
        Ok(Self {
            text: OnceLock::from(text.to_string()),
            choices,
        })
    }

    /// The text as the file wrote it: what a counterexample's id and a corpus entry's name are
    /// worked from, never written again from the numbers. [`Choices`]' `Display` is the text a
    /// writer writes, each choice with its bound.
    pub fn text(&self) -> &str {
        self.text.get_or_init(|| written(&self.choices))
    }

    /// Each choice in order, as replaying them draws them.
    pub fn choices(&self) -> &[Choice] {
        &self.choices
    }

    /// How many choices there are.
    pub fn len(&self) -> usize {
        self.choices.len()
    }

    /// Whether there are no choices: a property that drew nothing.
    pub fn is_empty(&self) -> bool {
        self.choices.is_empty()
    }
}

/// Choices a run drew, each with its bound: their text is the text a writer writes.
impl From<Vec<Choice>> for Choices {
    fn from(choices: Vec<Choice>) -> Self {
        Self {
            text: OnceLock::new(),
            choices,
        }
    }
}

/// Equal when their choices are and their texts are: `7` and `7/18446744073709551615` hold the
/// same choice, but name different files.
impl PartialEq for Choices {
    fn eq(&self, other: &Self) -> bool {
        self.choices == other.choices && self.text() == other.text()
    }
}

impl Eq for Choices {}

/// The text a writer writes: each choice as its value, a slash and its bound, one space apart.
impl fmt::Display for Choices {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&written(&self.choices))
    }
}

fn written(choices: &[Choice]) -> String {
    let words: Vec<String> = choices
        .iter()
        .map(|choice| format!("{}/{}", choice.value, choice.bound))
        .collect();
    words.join(" ")
}

fn choice(word: &str, text: &str) -> Result<Choice, String> {
    if word.is_empty() {
        return Err(format!(
            "`{text}` has a space too many: choices are one space apart, with none before the \
             first or after the last"
        ));
    }
    let (value, bound) = match word.split_once('/') {
        Some((value, bound)) => (value, Some(bound)),
        None => (word, None),
    };
    let number = |digits: &str| {
        number(digits).ok_or_else(|| {
            format!("`{word}` isn't a choice, which is a value and its bound, as `124/255`")
        })
    };
    Ok(Choice {
        value: number(value)?,
        bound: bound.map_or(Ok(u64::MAX), number)?,
    })
}

/// `0`, or ASCII digits without a leading zero, that fit in 64 bits.
fn number(digits: &str) -> Option<u64> {
    let plain = !digits.is_empty()
        && digits.bytes().all(|b| b.is_ascii_digit())
        && (digits == "0" || !digits.starts_with('0'));
    plain.then(|| digits.parse().ok()).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_are_read_with_their_bounds() {
        let choices = Choices::parse("1/1 124/255 0/18446744073709551615 7").unwrap();
        assert_eq!(choices.text(), "1/1 124/255 0/18446744073709551615 7");
        assert_eq!(
            choices.to_string(),
            "1/1 124/255 0/18446744073709551615 7/18446744073709551615"
        );
        assert_eq!(choices.len(), 4);
        assert!(!choices.is_empty());
        assert_eq!(
            choices.choices()[1],
            Choice {
                value: 124,
                bound: 255
            }
        );
        assert_eq!(choices.choices()[2].bound, u64::MAX);
        assert_eq!(choices.choices()[3].bound, u64::MAX);
    }

    #[test]
    fn drawn_choices_are_written_with_their_bounds() {
        let drawn = vec![
            Choice { value: 1, bound: 1 },
            Choice {
                value: 124,
                bound: 255,
            },
        ];
        let choices = Choices::from(drawn.clone());
        assert_eq!(choices.text(), "1/1 124/255");
        assert_eq!(choices.choices(), drawn);
        assert_eq!(Choices::from(Vec::new()).text(), "");
    }

    #[test]
    fn choices_are_equal_when_their_texts_are_too() {
        let any = Choice {
            value: 7,
            bound: u64::MAX,
        };
        let drawn = Choices::from(vec![any]);
        let written = Choices::parse("7/18446744073709551615").unwrap();
        assert_eq!(drawn, written);
        assert_ne!(drawn, Choices::parse("7").unwrap());
        assert_ne!(drawn, Choices::parse("7/9").unwrap());
        // Whether a text was asked for yet doesn't matter.
        assert_eq!(drawn, Choices::from(vec![any]));
    }

    #[test]
    fn no_choices_is_an_empty_sequence() {
        let choices = Choices::parse("").unwrap();
        assert!(choices.is_empty());
        assert_eq!(choices.text(), "");
        assert_eq!(choices.to_string(), "");
    }

    #[test]
    fn what_isnt_a_choice_is_said() {
        let words = [
            "1/x", "-1/2", "1/2/3", "a", "+1/1", "01/1", "1/", "/1", "1/1\t0/1",
        ];
        for text in words {
            let error = Choices::parse(text).unwrap_err();
            assert!(error.contains("isn't a choice"), "{text}: {error}");
        }
        for text in [" ", "1/1 ", " 1/1", "1/1  0/1"] {
            let error = Choices::parse(text).unwrap_err();
            assert!(error.contains("a space too many"), "{text:?}: {error}");
        }
        assert!(Choices::parse("18446744073709551616/1").is_err());
    }
}
