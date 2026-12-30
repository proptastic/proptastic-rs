//! A replay token, a counterexample in one word (the contract's decision 226):
//! `pt1_50f2b393_1_0_1_1_0_1_0_1_0_1_z3`. `pt1` is its form, then the check, the 8 hex digits of a
//! new counterexample's id, then each choice's value without its bound, a run of zeros written
//! once, `z3`, and the tz database's version when the input drew a region zone, `tz2026e`. It's all
//! lower-case letters, digits and `_`, so no shell needs it quoted and a double click selects it
//! whole.
//!
//! A replay draws each choice under the test's own domains, which give back the bounds, so the
//! check, made of the choices with their bounds, says whether they're the domains the token was
//! found under ([`Token::fits`]).

use std::fmt;

use crate::choices::{Choice, Choices};
use crate::id;

/// The most choices a token holds: past any try's, and a short word can't ask for more memory.
const CHOICES_AT_MOST: usize = 1_000_000;

/// How a token of this form starts.
const FORM: &str = "pt1_";

/// The longest tz database's version a token holds.
const VERSION_AT_MOST: usize = 20;

/// A replay token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    check: String,
    values: Vec<u64>,
    tzdb: Option<String>,
}

impl Token {
    /// The token for the input of the property whose id is `property` that `choices` draw, under
    /// the tz database `tzdb` if it drew a region zone, left out when it isn't a version a token
    /// can hold; none for more choices than a token holds.
    pub fn of(property: &str, choices: &Choices, tzdb: Option<&str>) -> Option<Self> {
        (choices.len() <= CHOICES_AT_MOST).then(|| Self {
            check: check(property, choices),
            values: choices.choices().iter().map(|one| one.value).collect(),
            tzdb: tzdb.filter(|version| is_version(version)).map(String::from),
        })
    }

    /// Whether `said` means to be a token, of this form or a later one, whole or not: `pt`, digits
    /// and `_`.
    pub fn looks_like(said: &str) -> bool {
        said.strip_prefix("pt")
            .and_then(|rest| rest.split_once('_'))
            .is_some_and(|(form, _)| {
                !form.is_empty() && form.bytes().all(|byte| byte.is_ascii_digit())
            })
    }

    /// Reads a token exactly as it's written; none for anything else.
    pub fn parse(said: &str) -> Option<Self> {
        let mut words = said.strip_prefix(FORM)?.split('_').peekable();
        let check = words.next().filter(|check| is_check(check))?;
        let mut token = Self {
            check: check.to_string(),
            values: Vec::new(),
            tzdb: None,
        };
        while let Some(word) = words.next() {
            match word.strip_prefix("tz") {
                Some(version) if is_version(version) && words.peek().is_none() => {
                    token.tzdb = Some(version.to_string());
                }
                Some(_) => return None,
                None => token.read(word)?,
            }
        }
        // One way to write each: no leading zero, and every run of zeros as one.
        (token.to_string() == said).then_some(token)
    }

    /// Adds the choices `word` holds, `7` or `z3`; none when it isn't either, or there are more
    /// than a token holds.
    fn read(&mut self, word: &str) -> Option<()> {
        let (zeros, value) = match word.strip_prefix('z') {
            Some(zeros) => (zeros.parse::<usize>().ok()?, 0),
            None => (1, word.parse::<u64>().ok()?),
        };
        if zeros > CHOICES_AT_MOST - self.values.len() {
            return None;
        }
        self.values.resize(self.values.len() + zeros, value);
        Some(())
    }

    /// The choices to replay, each with no bound: the domains that draw them give it.
    pub fn choices(&self) -> Choices {
        let unbounded = |&value: &u64| Choice {
            value,
            bound: u64::MAX,
        };
        Choices::from(self.values.iter().map(unbounded).collect::<Vec<Choice>>())
    }

    /// The tz database the input was found under, if it drew a region zone.
    pub fn tzdb(&self) -> Option<&str> {
        self.tzdb.as_deref()
    }

    /// Whether the property whose id is `property` drew this token's input: `drawn` starts with its
    /// choices, value for value, and with their bounds they make its check. A stateful run may draw
    /// past them, where the run that failed stopped.
    pub fn fits(&self, property: &str, drawn: &[Choice]) -> bool {
        self.starts_as(drawn)
            && drawn.get(..self.values.len()).is_some_and(|own| {
                let own = Choices::from(own.to_vec());
                check(property, &own) == self.check
            })
    }

    /// Whether `drawn`, a try's choices so far, are this token's as far as both go.
    pub fn starts_as(&self, drawn: &[Choice]) -> bool {
        self.values
            .iter()
            .zip(drawn)
            .all(|(value, drawn)| *value == drawn.value)
    }

    /// How many choices it holds.
    pub fn len(&self) -> usize {
        self.values.len()
    }

    /// Whether it holds no choices: the input of a property that drew nothing.
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    /// The token as an error names it, however long: its form and check, `pt1_50f2b393_…`.
    pub fn shown(&self) -> String {
        let more = if self.is_empty() { "" } else { "_…" };
        format!("{FORM}{}{more}", self.check)
    }
}

/// The token whole: `pt1_50f2b393_1_0_1_z3`.
impl fmt::Display for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{FORM}{}", self.check)?;
        for run in self.values.chunk_by(|one, next| *one == 0 && *next == 0) {
            match run {
                [value] => write!(f, "_{value}")?,
                zeros => write!(f, "_z{}", zeros.len())?,
            }
        }
        self.tzdb
            .as_ref()
            .map_or(Ok(()), |version| write!(f, "_tz{version}"))
    }
}

/// The check: the 8 hex digits of the id a counterexample with `choices` is given when it's first
/// saved for `property`.
fn check(property: &str, choices: &Choices) -> String {
    id::digits(property, &choices.to_string())
}

fn is_check(word: &str) -> bool {
    word.len() == 8
        && word
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

fn is_version(word: &str) -> bool {
    (1..=VERSION_AT_MOST).contains(&word.len())
        && word
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'z'))
}

#[cfg(test)]
mod tests;
