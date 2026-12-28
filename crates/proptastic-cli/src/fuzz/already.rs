//! The failures a search doesn't look for, as `proptastic run` fails on them already: a pinned
//! example, a saved counterexample, or an entry of the property's corpus, where the last search
//! put its find. On a fresh machine, as CI's are, the corpus is all there is of an earlier find, so
//! it alone must tell a known bug from a new one: the library's event says when the failing input
//! was a corpus entry, and an input the corpus held before the search began is known too, whatever
//! an edition's event says of it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use proptastic_files::events::{self, Event, Failed};
use proptastic_files::{corpus, counterexamples};
use proptastic_hosts::Host;

use super::Asked;
use crate::select::Known;

/// A property that already fails, so its search ended there: its id and its name, and the first
/// line of what it said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Already {
    pub id: String,
    pub name: String,
    pub said: String,
}

/// What each property chosen had before the search: proptastic's directory it saves in, and its
/// corpus's entries, by their names.
#[derive(Debug, Clone, Default)]
pub struct Before {
    properties: BTreeMap<String, (PathBuf, BTreeSet<String>)>,
}

impl Before {
    /// What `chosen`'s properties, `host`'s, have now.
    pub fn of(chosen: &[&Known], host: &dyn Host, asked: &Asked<'_>) -> Before {
        let properties = chosen
            .iter()
            .map(|(module, property)| {
                let root = crate::corpus::root_of(&host.home(module, property), asked.environment);
                let kept = corpus::read_kept(&corpus::dir(&root, &property.key));
                let names = kept
                    .map(|kept| kept.entries.into_iter().map(|entry| entry.hash).collect())
                    .unwrap_or_default();
                (property.id.clone(), (module.files.clone(), names))
            })
            .collect();
        Before { properties }
    }

    /// What `id`'s failure said, when the search that says it found `counterexample` only met what
    /// already failed; none when the find is new, or no event tells.
    pub(super) fn met(&self, id: &str, counterexample: Option<&str>) -> Option<String> {
        let (files, _) = self.properties.get(id)?;
        match events::read(files, id).ok()?? {
            // Another counterexample's event is an earlier run's.
            Event::Failed(failed) if failed.id.as_deref() == counterexample => self
                .had(id, &failed)
                .then(|| failed.assertion.unwrap_or_default()),
            _ => None,
        }
    }

    /// Whether `failed`, `id`'s failure, is one it already had: on a pinned example, its saved
    /// counterexample or an entry of its corpus.
    pub(super) fn had(&self, id: &str, failed: &Failed) -> bool {
        failed.example.is_some()
            || failed.tries == Some(0)
            || failed.from_corpus == Some(true)
            || self.kept(id, failed)
    }

    /// Whether the counterexample saved for `failed` was in `id`'s corpus before the search.
    fn kept(&self, id: &str, failed: &Failed) -> bool {
        let Some((files, names)) = self.properties.get(id) else {
            return false;
        };
        let saved = counterexamples::read(files, id).ok().flatten();
        saved.is_some_and(|saved| {
            saved.id == failed.id && names.contains(&corpus::hash(&saved.choices))
        })
    }
}

#[cfg(test)]
impl Before {
    /// The property `id`, its files in `files` and nothing in its corpus.
    pub(super) fn saved_in(files: &std::path::Path, id: &str) -> Before {
        let had = (files.to_path_buf(), BTreeSet::new());
        Before {
            properties: BTreeMap::from([(id.to_string(), had)]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptastic_files::choices::Choices;

    const ID: &str = "bank::transfers keeps";

    /// `keeps`'s files in a scratch directory, `name`: its event, with `fields`, the counterexample
    /// `1/9` saved for it, and what it had before, its corpus holding `held`.
    fn before(name: &str, fields: &str, held: &[&str]) -> (PathBuf, Before) {
        let files =
            std::env::temp_dir().join(format!("proptastic-already-{}-{name}", std::process::id()));
        std::fs::remove_dir_all(&files).ok();
        let choices = Choices::parse("1/9").unwrap();
        let id = counterexamples::save(&files, ID, 1, &choices, None)
            .unwrap()
            .id
            .unwrap();
        let event = format!(
            r#"{{"schema":"proptastic.events/v1","edition":"rust","reason":"property-failed","property":"keeps","run":"0123456789abcdef","started":"2999-01-01T00:00:00.000Z","id":"{id}","shrunk":true,"flaky":false,"counterexample":{{"text":"x = 1","values":[]}},"assertion":"no","rendered":"keeps failed"{fields}}}"#
        );
        let file = events::file(&files, ID);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, event).unwrap();
        let names = held
            .iter()
            .map(|text| corpus::hash(&Choices::parse(text).unwrap()))
            .collect();
        let properties = BTreeMap::from([(ID.to_string(), (files.clone(), names))]);
        (files, Before { properties })
    }

    /// Whether the find `before` describes is one the property already had.
    fn met(name: &str, fields: &str, held: &[&str]) -> bool {
        let (files, before) = before(name, fields, held);
        let id = counterexamples::read(&files, ID).unwrap().unwrap().id;
        let met = before.met(ID, id.as_deref());
        std::fs::remove_dir_all(files).ok();
        assert!(met.as_deref().is_none_or(|said| said == "no"));
        met.is_some()
    }

    #[test]
    fn a_find_the_corpus_held_or_the_library_says_came_from_it_isnt_new() {
        assert!(!met("new", r#","tries":7,"fromCorpus":false"#, &["1/8"]));
        // An edition whose search doesn't say so: the corpus held the same input.
        assert!(met("held", r#","tries":7,"fromCorpus":false"#, &["1/9"]));
        // A shrinker that now gets further than the one that made the entry.
        assert!(met("said", r#","tries":7,"fromCorpus":true"#, &["1/8"]));
        assert!(met("example", r#","example":1"#, &[]));
        assert!(met("saved", r#","tries":0"#, &[]));
    }

    #[test]
    fn an_earlier_runs_event_says_nothing_of_a_find() {
        let (files, before) = before("earlier", r#","tries":7,"fromCorpus":true"#, &[]);
        assert_eq!(before.met(ID, Some("cffffffff")), None);
        assert_eq!(before.met(ID, None), None);
        assert_eq!(before.met("bank::transfers adds", None), None);
        std::fs::remove_dir_all(files).ok();
    }

    #[test]
    fn no_event_or_one_that_isnt_read_says_nothing_of_a_find() {
        let (files, before) = before("unread", r#","tries":0"#, &[]);
        std::fs::write(events::file(&files, ID), "not an event").unwrap();
        assert_eq!(before.met(ID, None), None);
        std::fs::remove_file(events::file(&files, ID)).unwrap();
        assert_eq!(before.met(ID, None), None);
        std::fs::remove_dir_all(files).ok();
    }

    #[test]
    fn a_counterexample_saved_for_another_failure_says_nothing_of_a_find() {
        let (files, before) = before("another", r#","tries":7,"fromCorpus":false"#, &["2/9"]);
        let id = counterexamples::read(&files, ID).unwrap().unwrap().id;
        let other = Choices::parse("2/9").unwrap();
        counterexamples::save(&files, ID, 1, &other, None).unwrap();
        assert_eq!(before.met(ID, id.as_deref()), None);
        std::fs::remove_dir_all(files).ok();
    }
}
