//! Names for the counterexample line. A closure doesn't know its
//! parameters' names, but `check` is `#[track_caller]`, so on a failure
//! the report reads the test's own source at the call and takes the names
//! from `|xs|` or `|(a, b)|`. When the source can't be read, the report
//! prints the value alone.

use std::panic::Location;
use std::path::{Path, PathBuf};

/// The closure's parameter pattern, as names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Names {
    One(String),
    Tuple(Vec<String>),
}

pub(crate) fn at(location: &Location<'_>) -> Option<Names> {
    let text = std::fs::read_to_string(find(location.file())?).ok()?;
    in_text(&text, location.line(), location.column())
}

/// The file as rustc named it: relative to the workspace root for a
/// workspace member, while tests run from the package root.
fn find(file: &str) -> Option<PathBuf> {
    let path = Path::new(file);
    if path.is_absolute() {
        return path.exists().then(|| path.to_path_buf());
    }
    let mut roots = Vec::new();
    if let Ok(dir) = std::env::var("CARGO_MANIFEST_DIR") {
        roots.push(PathBuf::from(dir));
    }
    if let Ok(dir) = std::env::current_dir() {
        roots.push(dir);
    }
    roots
        .iter()
        .flat_map(|root| root.ancestors())
        .map(|dir| dir.join(path))
        .find(|candidate| candidate.is_file())
}

/// Reads the pattern of the closure passed to the `check` at `line`:`column`.
pub(crate) fn in_text(text: &str, line: u32, column: u32) -> Option<Names> {
    let start = text.lines().nth(line.checked_sub(1)? as usize)?;
    let offset = start.as_ptr() as usize - text.as_ptr() as usize;
    let at: usize = start
        .chars()
        .take(column.checked_sub(1)? as usize)
        .map(char::len_utf8)
        .sum();
    // `check`, or the crate's own `check_with(settings, …)`: the closure
    // is the last argument, so skip any arguments before it.
    let rest = text[offset + at..].strip_prefix("check")?;
    let rest = rest.trim_start_matches(|c: char| c.is_alphanumeric() || c == '_');
    let rest = rest.trim_start().strip_prefix('(')?;
    let bar = rest.find('|')?;
    let before = rest[..bar].trim();
    let before = before.strip_suffix("move").unwrap_or(before).trim_end();
    if !(before.is_empty() || before.ends_with(',')) {
        return None;
    }
    let rest = &rest[bar + 1..];
    let pattern = &rest[..rest.find('|')?];
    let pattern = top_level_split(pattern, ':').into_iter().next()?.trim();
    parse(pattern)
}

fn parse(pattern: &str) -> Option<Names> {
    match pattern.strip_prefix('(').and_then(|p| p.strip_suffix(')')) {
        Some(inner) => {
            let names: Vec<String> = top_level_split(inner, ',')
                .into_iter()
                .map(name)
                .filter(|n| !n.is_empty())
                .collect();
            (!names.is_empty()).then_some(Names::Tuple(names))
        }
        None => {
            let n = name(pattern);
            (!n.is_empty() && n != "_").then_some(Names::One(n))
        }
    }
}

fn name(part: &str) -> String {
    let part = part.trim();
    let part = part.strip_prefix("mut ").unwrap_or(part);
    part.trim().to_string()
}

/// Splits at `sep` outside brackets of any kind.
fn top_level_split(text: &str, sep: char) -> Vec<&str> {
    let (mut depth, mut from, mut parts) = (0i32, 0, Vec::new());
    for (i, c) in text.char_indices() {
        match c {
            '(' | '[' | '{' | '<' => depth += 1,
            ')' | ']' | '}' | '>' => depth -= 1,
            c if c == sep && depth == 0 => {
                parts.push(&text[from..i]);
                from = i + c.len_utf8();
            }
            _ => {}
        }
    }
    parts.push(&text[from..]);
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(source: &str) -> Option<Names> {
        let column = source.find("check").unwrap() as u32 + 1;
        in_text(source, 1, column)
    }

    #[test]
    fn one_name() {
        assert_eq!(
            names("    .check(|xs| assert!(xs.is_empty()));"),
            Some(Names::One("xs".into()))
        );
        assert_eq!(
            names(".check(move |mut xs: Vec<u8>| {})"),
            Some(Names::One("xs".into()))
        );
    }

    #[test]
    fn a_tuple_of_names() {
        assert_eq!(
            names(".check(|(a, mut b): (BTreeMap<u8, u8>, u8)| {})"),
            Some(Names::Tuple(vec!["a".into(), "b".into()]))
        );
    }

    #[test]
    fn no_names_for_a_function_or_a_wildcard() {
        assert_eq!(names(".check(holds)"), None);
        assert_eq!(names(".check(|_| {})"), None);
    }

    #[test]
    fn this_very_file_is_found() {
        let location = Location::caller();
        assert!(find(location.file()).is_some(), "{}", location.file());
    }
}
