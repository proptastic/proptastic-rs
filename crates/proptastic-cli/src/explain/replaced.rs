//! A property another has taken the place of: its test renamed, so the manifest, which keeps a
//! line until it's deleted, still has it, and its last event is from before the rename. `explain`
//! says it didn't run, as `run` does, rather than show that event as how it last went.

use std::path::Path;

use proptastic_files::events::{self, Stamp};
use proptastic_files::manifest::Property;

use crate::select::Known;

/// The property at `known`'s place whose last run started after `last`, `known`'s last event, so
/// never `known` itself,
/// when `known`'s test is named nowhere in `source`, its file: so `last` is from before it was
/// renamed. Both are asked, as a helper that calls `for_all` puts the tests that call it at one
/// place, each still named in the source.
pub(super) fn by<'a>(
    known: &'a [Known],
    (module, property): &Known,
    last: Option<&Stamp>,
    source: Option<&Path>,
) -> Option<&'a Property> {
    let at = property.at.as_ref()?;
    let since = last.and_then(Stamp::started)?;
    let text = std::fs::read_to_string(source?).ok()?;
    if named_in(&text, test_name(&property.method)) {
        return None;
    }
    known
        .iter()
        .filter(|(other_module, other)| {
            other_module.files == module.files && other.at.as_ref() == Some(at)
        })
        .find(|(_, other)| {
            let event = events::read(&module.files, &other.id).ok().flatten();
            let ended = events::read_inconclusive(&module.files, &other.id);
            let ended = ended.ok().flatten();
            super::stamped(event.as_ref(), ended.as_ref())
                .and_then(Stamp::started)
                .is_some_and(|other_started| other_started > since)
        })
        .map(|(_, other)| &other.property)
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
    use std::path::PathBuf;

    use proptastic_hosts::Module;

    use super::*;
    use crate::select::Named;

    /// A module of its own under the temporary directory, with `Test.java` holding `source`.
    fn module_in(name: &str, source: &str) -> (Module, PathBuf) {
        let dir =
            std::env::temp_dir().join(format!("proptastic-replaced-{}-{name}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("Test.java");
        std::fs::write(&file, source).unwrap();
        let module = Module {
            files: dir.join("files"),
            dir,
            path: ":".into(),
        };
        (module, file)
    }

    /// The property `Test#method()`, its `forAll` at `Test.java:line`.
    fn property(method: &str, line: u32) -> Named {
        serde_json::from_value(serde_json::json!({
            "id": format!("Test#{method}()"), "class": "Test", "method": method,
            "signature": format!("{method}()"), "key": format!("Test#{method}()"),
            "domains": "integers[1,3000]", "seed": "0x1", "seeded": "random", "tries": 100,
            "budget": null, "profile": "local", "at": {"path": "Test.java", "line": line},
        }))
        .map(Property::into)
        .unwrap()
    }

    /// A pass of `property` written in `files`, started at `started`, and read back.
    fn passed(files: &Path, property: &Property, started: &str) -> Stamp {
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join(
            "tests/fixtures/calendar/files/events/\
             calendar.CalendarTest_followsTheLeapYearRule__-f1d7a1ce.json",
        );
        let line = std::fs::read_to_string(fixture)
            .unwrap()
            .replace("2026-12-03T07:02:19.397Z", started);
        let file = events::file(files, &property.id);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, line).unwrap();
        let event = events::read(files, &property.id).unwrap().unwrap();
        event.stamp().unwrap().clone()
    }

    const BEFORE: &str = "2026-12-01T09:00:00.000Z";
    const AFTER: &str = "2026-12-02T09:00:00.000Z";

    #[test]
    fn a_test_named_nowhere_is_replaced_by_one_at_its_line_that_ran_since() {
        let (module, file) = module_in("renamed", "void now() { forAll(…) }\n");
        let (old, now, elsewhere) = (property("old", 3), property("now", 3), property("other", 9));
        let last = passed(&module.files, &old, BEFORE);
        passed(&module.files, &now, AFTER);
        passed(&module.files, &elsewhere, AFTER);
        let known = vec![
            (module.clone(), elsewhere),
            (module.clone(), old.clone()),
            (module.clone(), now),
        ];
        let by_now = by(&known, &known[1], Some(&last), Some(&file));
        assert_eq!(by_now.map(|other| other.method.as_str()), Some("now"));
        assert!(by(&known, &known[1], None, Some(&file)).is_none());
        assert!(by(&known, &known[1], Some(&last), None).is_none());
        let gone = module.dir.join("Gone.java");
        assert!(by(&known, &known[1], Some(&last), Some(&gone)).is_none());
        std::fs::remove_dir_all(&module.dir).ok();
    }

    /// A test renamed, and the one at its line now failed with no counterexample.
    #[test]
    fn one_that_failed_with_no_counterexample_replaces_it_too() {
        let (module, file) = module_in("ended", "void now() { forAll(…) }\n");
        let (old, now) = (property("old", 3), property("now", 3));
        let last = passed(&module.files, &old, BEFORE);
        let line = include_str!(
            "../../../proptastic-files/tests/fixtures/events/failed-a-health-check.json"
        );
        let written = events::file(&module.files, &now.id);
        std::fs::write(written, line).unwrap();
        let known = vec![(module.clone(), old), (module.clone(), now)];
        let by_now = by(&known, &known[0], Some(&last), Some(&file));
        assert_eq!(by_now.map(|other| other.method.as_str()), Some("now"));
        std::fs::remove_dir_all(&module.dir).ok();
    }

    #[test]
    fn a_test_still_named_or_one_that_ran_no_earlier_isn_t_replaced() {
        let (module, file) =
            module_in("kept", "void old() { check(); }\nvoid now() { check(); }\n");
        let (old, now) = (property("old", 3), property("now", 3));
        let last = passed(&module.files, &old, BEFORE);
        passed(&module.files, &now, AFTER);
        let known = vec![(module.clone(), old.clone()), (module.clone(), now.clone())];
        assert!(by(&known, &known[0], Some(&last), Some(&file)).is_none());
        std::fs::write(&file, "void now() {}\n").unwrap();
        let same = passed(&module.files, &old, AFTER);
        assert!(by(&known, &known[0], Some(&same), Some(&file)).is_none());
        std::fs::remove_dir_all(&module.dir).ok();
    }

    #[test]
    fn only_a_property_of_its_own_module_replaces_one() {
        let (module, file) = module_in("modules", "void now() {}\n");
        let (other, _) = module_in("elsewhere", "");
        let (old, now) = (property("old", 3), property("now", 3));
        let last = passed(&module.files, &old, BEFORE);
        passed(&module.files, &now, AFTER);
        let known = vec![(module.clone(), old), (other.clone(), now)];
        assert!(by(&known, &known[0], Some(&last), Some(&file)).is_none());
        std::fs::remove_dir_all(&module.dir).ok();
        std::fs::remove_dir_all(&other.dir).ok();
    }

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
