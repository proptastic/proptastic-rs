//! The hostile names `paths()` draws (decision 120), each a rule, never a list: one name of a path
//! that a file system reads as another name, or as no name at all. Each draws a name from an
//! ordinary name drawn before it and its own choices, the simplest first, and says the choices it
//! draws a name from.

use super::names::{self, NAME};
use crate::Source;

/// The longest name POSIX's `NAME_MAX` and NTFS allow, in characters.
pub(super) const LONGEST: usize = 255;

/// How many characters past one more than [`LONGEST`] a long name may have.
const LONG_EXTRA: u64 = 44;

/// Windows's device names, which are the device in any folder and with any extension.
pub(super) const DEVICES: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// The code points HFS+ leaves out when it compares names, each a format character: the
/// zero-width non-joiner and joiner, the directional marks, embeddings and overrides, the
/// deprecated format characters and the zero-width no-break space.
pub(super) const IGNORABLES: [char; 16] = [
    '\u{200C}', '\u{200D}', '\u{200E}', '\u{200F}', '\u{202A}', '\u{202B}', '\u{202C}', '\u{202D}',
    '\u{202E}', '\u{206A}', '\u{206B}', '\u{206C}', '\u{206D}', '\u{206E}', '\u{206F}', '\u{FEFF}',
];

/// Accented letters as NFC writes them, each one code point.
pub(super) const COMPOSED: [&str; 4] = ["\u{E9}", "\u{FC}", "\u{F1}", "\u{E5}"];

/// The same letters as NFD writes them, a letter and a combining mark.
pub(super) const DECOMPOSED: [&str; 4] = ["e\u{301}", "u\u{308}", "n\u{303}", "a\u{30A}"];

/// The folder every hazard on `.git` disguises.
const GIT: &str = ".git";

/// The 8.3 short name NTFS gives `.git`.
const GIT_SHORT: &str = "git~1";

/// How many ways three letters can be cased.
const GIT_CASES: u64 = 8;

/// What a trailing run is made of, the dot first.
const TRAILERS: &str = ". ";

/// The most characters a trailing run has.
const MOST_TRAILING: usize = 3;

/// A hostile name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Hazard {
    /// `..`, the folder above: a path that climbs out of where it's put.
    DotDot,
    /// `.git` in another case, `.Git` first: the same folder where case is ignored.
    GitCase,
    /// `.git` with one code point HFS+ ignores in a name, a zero-width non-joiner first, before any
    /// of its characters or after them all: `.git` to macOS.
    GitIgnorable,
    /// `git~1`, the 8.3 short name NTFS gives `.git`, in any case.
    GitShort,
    /// A Windows device name, `CON` first, in capitals or lower case, and sometimes an extension,
    /// `CON.txt`, which Windows reads as the device all the same.
    Device,
    /// The name, or `.git`, then one to three dots and spaces, `a.` first, which Windows strips:
    /// `.git.` is `.git` there.
    Trailing,
    /// The name, ending in an accented letter, composed as NFC writes it or decomposed as NFD
    /// does, `a` and an e with an acute accent first: two names to code that compares code
    /// points, one to macOS.
    Normalization,
    /// The name and another with the profile's other separator between them, `a\a` first: one
    /// name to POSIX, a folder and a name to Windows.
    Separators,
    /// A name longer than [`LONGEST`] characters, the most POSIX and NTFS allow in a name.
    Long,
}

/// A hostile name's choices: the ordinary name's drawn before it, then its own after the choice
/// of hazard.
#[derive(Debug, PartialEq)]
pub(super) struct Split {
    /// The ordinary name's choices.
    pub(super) name: Vec<u64>,
    /// The hazard's own choices.
    pub(super) rest: Vec<u64>,
}

impl Split {
    /// A hazard's own choices, after a name it doesn't use, which the simplest, `a`, draws.
    fn unnamed(rest: Vec<u64>) -> Self {
        Self {
            name: vec![0, 0],
            rest,
        }
    }
}

impl Hazard {
    /// The hazard's name in the contract's `paths.profiles`, which the tests hold the rules to.
    #[cfg(test)]
    pub(super) fn word(self) -> &'static str {
        match self {
            Self::DotDot => "dotDot",
            Self::GitCase => "gitCase",
            Self::GitIgnorable => "gitIgnorable",
            Self::GitShort => "gitShort",
            Self::Device => "device",
            Self::Trailing => "trailing",
            Self::Normalization => "normalization",
            Self::Separators => "separators",
            Self::Long => "long",
        }
    }

    /// A name, from `name`, an ordinary name drawn before it, which only some hazards use, and
    /// `other`, the separator the profile doesn't join with. The name comes first, so no hostile
    /// name is drawn from fewer choices than the ordinary name `a`, which is the simplest.
    pub(super) fn draw(self, source: &mut Source, name: String, other: &str) -> String {
        match self {
            Self::DotDot => "..".to_string(),
            Self::GitCase => cased(GIT, 1 + source.even(GIT_CASES - 2)),
            Self::GitIgnorable => ignored_in_git(source),
            Self::GitShort => cased(GIT_SHORT, source.even(GIT_CASES - 1)),
            Self::Device => device(source),
            Self::Trailing => trailing(source, name),
            Self::Normalization => accented(source, name),
            Self::Separators => format!("{name}{other}{}", names::name(source)),
            Self::Long => long(source),
        }
    }

    /// The choices this draws `name` from, or none if it can't draw it.
    pub(super) fn choices(self, name: &str, other: &str) -> Option<Split> {
        match self {
            Self::DotDot => (name == "..").then(|| Split::unnamed(vec![])),
            Self::GitCase => {
                let mask = case_of(GIT, name).filter(|mask| *mask > 0)?;
                Some(Split::unnamed(vec![mask - 1]))
            }
            Self::GitIgnorable => ignored_in_git_choices(name),
            Self::GitShort => Some(Split::unnamed(vec![case_of(GIT_SHORT, name)?])),
            Self::Device => device_choices(name),
            Self::Trailing => trailing_choices(name),
            Self::Normalization => accented_choices(name),
            Self::Separators => {
                let (first, second) = name.split_once(other)?;
                Some(Split {
                    name: names::name_choices(first)?,
                    rest: names::name_choices(second)?,
                })
            }
            Self::Long => long_choices(name),
        }
    }
}

/// `text` with its letters in capitals where `mask`'s bits say, the first lowest.
pub(super) fn cased(text: &str, mask: u64) -> String {
    let mut letter = 0;
    let mut out = String::new();
    for each in text.chars() {
        let is_letter = each.is_ascii_alphabetic();
        let upper = is_letter && (mask >> letter) & 1 == 1;
        out.push(if upper {
            each.to_ascii_uppercase()
        } else {
            each
        });
        letter += u64::from(is_letter);
    }
    out
}

/// The mask [`cased`] makes `name` from `text` with, if any does.
fn case_of(text: &str, name: &str) -> Option<u64> {
    (0..GIT_CASES).find(|mask| cased(text, *mask) == name)
}

/// `.git` with one of [`IGNORABLES`] before any of its characters or after them all.
fn ignored_in_git(source: &mut Source) -> String {
    let ignorable = IGNORABLES[source.even(IGNORABLES.len() as u64 - 1) as usize];
    let at = source.even(GIT.len() as u64) as usize;
    format!("{}{ignorable}{}", &GIT[..at], &GIT[at..])
}

/// The choices [`ignored_in_git`] draws `name` from: which ignorable, and where.
fn ignored_in_git_choices(name: &str) -> Option<Split> {
    IGNORABLES
        .iter()
        .enumerate()
        .find_map(|(index, ignorable)| {
            let at = name.find(*ignorable)?;
            let without = format!("{}{}", &name[..at], &name[at + ignorable.len_utf8()..]);
            // What comes before it is the start of `.git`, ASCII, so its bytes are its characters.
            (without == GIT).then(|| Split::unnamed(vec![index as u64, at as u64]))
        })
}

/// One of [`DEVICES`], in capitals or lower case, sometimes with an extension.
fn device(source: &mut Source) -> String {
    let device = DEVICES[source.even(DEVICES.len() as u64 - 1) as usize];
    let named = if source.even(1) == 0 {
        device.to_string()
    } else {
        device.to_ascii_lowercase()
    };
    if source.flag(names::EXTENSION) {
        return format!("{named}.{}", names::extension(source));
    }
    named
}

/// The choices [`device`] draws `name` from.
fn device_choices(name: &str) -> Option<Split> {
    let (named, extension) = match name.split_once('.') {
        Some((named, extension)) => (named, Some(names::extension_choices(extension)?)),
        None => (name, None),
    };
    let upper = named.to_ascii_uppercase();
    let index = DEVICES.iter().position(|device| *device == upper)?;
    let case = if named == upper {
        0
    } else if named == named.to_ascii_lowercase() {
        1
    } else {
        return None;
    };
    let mut rest = vec![index as u64, case];
    match extension {
        Some(extension) => {
            rest.push(1);
            rest.extend(extension);
        }
        None => rest.push(0),
    }
    Some(Split::unnamed(rest))
}

/// The name, or `.git`, then one to three of [`TRAILERS`].
fn trailing(source: &mut Source, name: String) -> String {
    let base = if source.even(1) == 0 {
        name
    } else {
        GIT.to_string()
    };
    base + &names::drawn(source, TRAILERS, MOST_TRAILING)
}

/// The choices [`trailing`] draws `name` from.
fn trailing_choices(name: &str) -> Option<Split> {
    let base = name.trim_end_matches(|each| TRAILERS.contains(each));
    let trail = names::drawn_choices(&name[base.len()..], TRAILERS, MOST_TRAILING)?;
    if base == GIT {
        return Some(Split::unnamed([vec![1], trail].concat()));
    }
    Some(Split {
        name: names::name_choices(base)?,
        rest: [vec![0], trail].concat(),
    })
}

/// The name, then one of the accented letters, as NFC or NFD writes it.
fn accented(source: &mut Source, name: String) -> String {
    let letter = source.even(COMPOSED.len() as u64 - 1) as usize;
    let forms = if source.even(1) == 0 {
        COMPOSED
    } else {
        DECOMPOSED
    };
    name + forms[letter]
}

/// The choices [`accented`] draws `name` from.
fn accented_choices(name: &str) -> Option<Split> {
    let accents = (0..COMPOSED.len()).flat_map(|letter| {
        [
            (letter, 0, COMPOSED[letter]),
            (letter, 1, DECOMPOSED[letter]),
        ]
    });
    accents.into_iter().find_map(|(letter, form, accent)| {
        let head = name.strip_suffix(accent)?;
        Some(Split {
            name: names::name_choices(head)?,
            rest: vec![letter as u64, form],
        })
    })
}

/// A name of 256 to 300 of [`NAME`]'s characters.
fn long(source: &mut Source) -> String {
    let length = LONGEST as u64 + 1 + source.even(LONG_EXTRA);
    (0..length)
        .map(|_| names::character(source, NAME))
        .collect()
}

/// The choices [`long`] draws `name` from.
fn long_choices(name: &str) -> Option<Split> {
    let length = name.chars().count();
    let extra = length.checked_sub(LONGEST + 1)? as u64;
    if extra > LONG_EXTRA {
        return None;
    }
    let characters = name.chars().map(|each| names::character_choice(each, NAME));
    let mut rest = vec![extra];
    rest.extend(characters.collect::<Option<Vec<u64>>>()?);
    Some(Split::unnamed(rest))
}
