//! The ordinary names `paths()` joins (decision 120): one to eight lower-case letters, digits,
//! hyphens and underscores, sometimes with an extension of one to three letters. Each is drawn
//! character by character, the first from `a`, so a name shrinks toward `a`; and each says the
//! choices it's drawn from, so an edge can say its plain path's.

use crate::Source;

/// What a name is made of, in order: the first is the simplest.
pub(super) const NAME: &str = "abcdefghijklmnopqrstuvwxyz0123456789-_";

/// What an extension is made of.
const LETTERS: &str = "abcdefghijklmnopqrstuvwxyz";

/// The most characters a name has.
const MOST_NAME: usize = 8;

/// The most letters an extension has.
const MOST_EXTENSION: usize = 3;

/// How often a name grows by another character.
const LONGER: f64 = 0.5;

/// How often an ordinary name has an extension.
pub(super) const EXTENSION: f64 = 0.3;

/// A name, without an extension.
pub(super) fn name(source: &mut Source) -> String {
    drawn(source, NAME, MOST_NAME)
}

/// An extension's letters, without its dot.
pub(super) fn extension(source: &mut Source) -> String {
    drawn(source, LETTERS, MOST_EXTENSION)
}

/// One of `alphabet`'s characters, its first the simplest; `alphabet` is ASCII.
pub(super) fn character(source: &mut Source, alphabet: &str) -> char {
    let at = source.even(alphabet.len() as u64 - 1) as usize;
    char::from(alphabet.as_bytes()[at])
}

/// One to `most` characters of `alphabet`, each past the first after a flag.
pub(super) fn drawn(source: &mut Source, alphabet: &str, most: usize) -> String {
    let mut out = String::from(character(source, alphabet));
    while out.len() < most && source.flag(LONGER) {
        out.push(character(source, alphabet));
    }
    out
}

/// The choices [`name`] draws `text` from, or none if it can't.
pub(super) fn name_choices(text: &str) -> Option<Vec<u64>> {
    drawn_choices(text, NAME, MOST_NAME)
}

/// The choices [`extension`] draws `text` from, or none if it can't.
pub(super) fn extension_choices(text: &str) -> Option<Vec<u64>> {
    drawn_choices(text, LETTERS, MOST_EXTENSION)
}

/// The choice [`character`] draws `each` from, or none if `alphabet` hasn't it.
pub(super) fn character_choice(each: char, alphabet: &str) -> Option<u64> {
    alphabet.find(each).map(|at| at as u64)
}

/// The choices [`drawn`] draws `text` from, or none if it can't.
pub(super) fn drawn_choices(text: &str, alphabet: &str, most: usize) -> Option<Vec<u64>> {
    let characters: Vec<char> = text.chars().collect();
    if characters.is_empty() || characters.len() > most {
        return None;
    }
    let mut out = Vec::new();
    for (at, each) in characters.iter().enumerate() {
        if at > 0 {
            out.push(1);
        }
        out.push(character_choice(*each, alphabet)?);
    }
    if characters.len() < most {
        out.push(0);
    }
    Some(out)
}
