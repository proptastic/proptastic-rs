//! The `paths` module, behind the `paths` feature: path text with the names that broke real tools,
//! under a named profile, [`PathProfile`]. CVE-2014-9390 let `.Git/config`, `git~1/config` or a
//! `.git` with a code point HFS+ ignores overwrite `.git/config`; Windows reads `CON.txt` as a
//! device and `a.` as `a`. Provisional: which system's rules count is contested, so a minor release
//! may change what it draws.
//!
//! ```
//! use proptastic::for_all;
//! use proptastic::paths::{PathProfile, paths_under};
//!
//! // A doctest runs where no test's name can be seen, so the property names itself.
//! for_all(paths_under(PathProfile::Windows))
//!     .id("a_windows_path_has_one_to_five_names")
//!     .tries(50)
//!     .check(|path| assert!((1..=5).contains(&path.split('\\').count())));
//! ```
//!
//! A path is drawn as a `String`, never a `PathBuf`: the bugs are in code that takes text, and some
//! of these names are no path on the system the test runs on. Rust has no overloads, so the form
//! that takes a profile has a name of its own, as `domains_under` has:
//! `paths_under(PathProfile::Windows)`.

mod hazards;
mod names;
mod rules;

use crate::spans::Label;
use crate::{Domain, Source};
use hazards::Split;
use rules::Rules;

/// How often a path is one of its profile's edges: one try in 8, as every domain's edges.
const EDGE: f64 = 1.0 / 8.0;

/// How often a name is a hostile one.
const HOSTILE: f64 = 0.25;

/// How often a path goes on to another name.
const MORE: f64 = 0.4;

/// The most names a path has.
const MOST_NAMES: usize = 5;

/// Whose rules a path is drawn under: the separator it's joined with, and which hostile names it
/// draws. Provisional: which system's rules count is contested, so a minor release may change it.
#[cfg_attr(docsrs, doc(cfg(feature = "paths")))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PathProfile {
    /// POSIX's: joined with `/`, a backslash an ordinary character; `..`, `.git` in other cases
    /// and with code points macOS's HFS+ ignores, NFC and NFD, a backslash inside a name, and
    /// names past 255 characters.
    Posix,
    /// Windows's: joined with `\`, a `/` a separator too; `..`, `.git` in other cases, its 8.3
    /// short name `git~1`, device names such as `CON` and `COM1.txt`, trailing dots and spaces,
    /// NFC and NFD, a `/` inside a name, and names past 255 characters.
    Windows,
    /// Every system's: joined with `/`, drawing each hostile name either of the others draws, for
    /// text that must be safe wherever it ends up. What [`paths`] draws.
    Portable,
}

/// Path text that must be safe on every system, [`PathProfile::Portable`]'s: see
/// [`paths_under`]. A counterexample shrinks toward `a`. Provisional: a minor release may change what
/// it draws.
///
/// # Examples
///
/// ```
/// use proptastic::for_all;
/// use proptastic::paths::paths;
///
/// for_all(paths())
///     .id("a_portable_path_has_a_name")
///     .tries(50)
///     .check(|path| assert!(!path.is_empty()));
/// ```
#[cfg_attr(docsrs, doc(cfg(feature = "paths")))]
pub fn paths() -> Paths {
    paths_under(PathProfile::Portable)
}

/// Path text under `profile`'s rules, `paths_under(PathProfile::Windows)`: one to five names joined
/// by its separator, each an ordinary name or, one in four, a hostile one, such as `..`, `.Git`,
/// `git~1`, `CON.txt`, `a.` or a name past 255 characters; one try in 8, a path that broke a real
/// tool, such as `.Git/config`. A `String`, not a `PathBuf`. A counterexample shrinks toward `a`.
/// Java's `paths(profile)`: Rust has no overloads, so it has a name of its own. Provisional: which
/// system's rules count is contested, so a minor release may change what it draws.
#[cfg_attr(docsrs, doc(cfg(feature = "paths")))]
pub fn paths_under(profile: PathProfile) -> Paths {
    Paths { profile }
}

/// Path text: made by [`paths`] and [`paths_under`].
#[cfg_attr(docsrs, doc(cfg(feature = "paths")))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Paths {
    profile: PathProfile,
}

impl Paths {
    /// The rules this domain's profile draws by.
    fn rules(self) -> &'static Rules {
        Rules::of(self.profile)
    }
}

impl Domain<String> for Paths {
    /// Whether it's an edge, then each name, each past the first after a flag.
    fn draw(&self, source: &mut Source) -> String {
        let rules = self.rules();
        let mark = source.mark();
        if source.edge(EDGE) {
            let at = source.even(rules.edges.len() as u64 - 1) as usize;
            let edge = rules.edges[at].to_string();
            source.plainly(mark, self, &edge, self.plain_choices(&edge));
            return edge;
        }
        let names = Names(rules);
        let span = source.open(Label::List);
        let mut path = source.draw_in(Label::Element, &names);
        for _ in 1..MOST_NAMES {
            let flag = source.mark();
            if !source.flag(MORE) {
                break;
            }
            path.push_str(rules.separator);
            path.push_str(&source.draw_in_at(Label::Element, flag, &names));
        }
        source.close(span);
        path
    }

    /// No edge, then each name's choices, each past the first after a flag, then the end's flag.
    fn plain_choices(&self, path: &String) -> Option<Vec<u64>> {
        let rules = self.rules();
        let parts: Vec<&str> = path.split(rules.separator).collect();
        if parts.len() > MOST_NAMES {
            return None;
        }
        let mut choices = vec![0];
        for (at, part) in parts.iter().enumerate() {
            let name = name_choices(rules, part)?;
            if at > 0 {
                choices.push(1);
            }
            choices.extend(name);
        }
        if parts.len() < MOST_NAMES {
            choices.push(0);
        }
        Some(choices)
    }
}

/// One name of a path under `.0`'s rules: an ordinary one, or one of its hostile ones.
struct Names(&'static Rules);

impl Domain<String> for Names {
    fn draw(&self, source: &mut Source) -> String {
        let name = names::name(source);
        if !source.flag(HOSTILE) {
            if !source.flag(names::EXTENSION) {
                return name;
            }
            return format!("{name}.{}", names::extension(source));
        }
        let hazards = self.0.hazards;
        let hazard = hazards[source.even(hazards.len() as u64 - 1) as usize];
        hazard.draw(source, name, self.0.other)
    }
}

/// The choices a name is drawn from under `rules`, or none if it can't be: as a hostile name if
/// it's one, so an edge such as `aux.txt`, which an ordinary name can spell too, shrinks among the
/// devices.
fn name_choices(rules: &Rules, name: &str) -> Option<Vec<u64>> {
    let hostile = rules
        .hazards
        .iter()
        .enumerate()
        .find_map(|(index, hazard)| Some((index, hazard.choices(name, rules.other)?)));
    let Some((index, Split { name, rest })) = hostile else {
        return ordinary_choices(name);
    };
    Some([name, vec![1, index as u64], rest].concat())
}

/// The choices an ordinary name, `a.txt`, is drawn from, or none if it isn't one.
fn ordinary_choices(text: &str) -> Option<Vec<u64>> {
    let (name, extension) = match text.split_once('.') {
        Some((name, extension)) => (name, Some(names::extension_choices(extension)?)),
        None => (text, None),
    };
    let mut out = names::name_choices(name)?;
    out.push(0);
    match extension {
        Some(extension) => {
            out.push(1);
            out.extend(extension);
        }
        None => out.push(0),
    }
    Some(out)
}

#[cfg(test)]
mod tests;
