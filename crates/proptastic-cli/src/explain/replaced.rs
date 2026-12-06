//! A property another has taken the place of: its test renamed, so the manifest, which keeps a
//! line until it's deleted, still has it, and its last event is from before the rename. `explain`
//! says it didn't run, as `run` does, rather than show that event as how it last went.

use std::path::Path;

use proptastic_files::events::{self, Event, Stamp};
use proptastic_files::manifest::Property;
use proptastic_files::time::Instant;

use crate::select::Known;

/// The property at `known`'s place whose last run started after `last`, `known`'s last event,
/// when `known`'s test is named nowhere in `source`, its file: so `last` is from before it was
/// renamed. Both are asked, as a helper that calls `for_all` puts the tests that call it at one
/// place, each still named in the source.
pub(super) fn by<'a>(
    known: &'a [Known],
    (module, property): &Known,
    last: Option<&Event>,
    source: Option<&Path>,
) -> Option<&'a Property> {
    let at = property.at.as_ref()?;
    let since = started(last)?;
    let text = std::fs::read_to_string(source?).ok()?;
    if named_in(&text, test_name(&property.method)) {
        return None;
    }
    known
        .iter()
        .filter(|(other_module, other)| {
            other_module.files == module.files && other.id != property.id
        })
        .filter(|(_, other)| other.at.as_ref() == Some(at))
        .find(|(_, other)| {
            let event = events::read(&module.files, &other.id).ok().flatten();
            started(event.as_ref()).is_some_and(|other_started| other_started > since)
        })
        .map(|(_, other)| other)
}

fn started(event: Option<&Event>) -> Option<Instant> {
    event?.stamp().and_then(Stamp::started)
}

/// The test's own name in `method`, as the manifest has it: a Rust test's after its module path,
/// `tests::sorts` → `sorts`.
fn test_name(method: &str) -> &str {
    method.rsplit("::").next().unwrap_or(method)
}

/// Whether `text` has `name` as a word of code, not within a longer one.
fn named_in(text: &str, name: &str) -> bool {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    !name.is_empty()
        && text.match_indices(name).any(|(start, _)| {
            let before = text[..start].chars().next_back();
            let after = text[start + name.len()..].chars().next();
            !before.is_some_and(word) && !after.is_some_and(word)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_test_is_named_as_a_word_of_its_source_not_within_a_longer_one() {
        let text = "fn sorts_twice() {}\nfn sorts() {}\n";
        assert!(named_in(text, "sorts"));
        assert!(named_in(text, "sorts_twice"));
        assert!(!named_in("fn sorts_twice() {}", "sorts"));
        assert!(!named_in("fn resorts() {}", "sorts"));
        assert!(!named_in("fn sorts() {}", ""));
        assert!(named_in("sorts", "sorts"));
    }

    #[test]
    fn a_rust_test_s_name_is_after_its_module_path() {
        assert_eq!(test_name("tests::sorts"), "sorts");
        assert_eq!(test_name("sorts"), "sorts");
        assert_eq!(test_name("reversesTwice"), "reversesTwice");
    }
}
