//! A run's coverage-guided search, in place of its random tries when `fuzz` armed it (decision 69):
//! from the inputs the last search of the property kept and the corpus's entries, until its time
//! is up, it's stopped, or an input fails. A failure is shrunk and saved as any other, its header
//! counting the tries of a search; else no pass is claimed and no pass's event written. Either way
//! what it kept goes to the fuzz-only area, `.proptastic/fuzz/<name>/`, for the next search.

use proptastic_files::choices::Choices;
use proptastic_files::corpus::Entry;
use proptastic_files::fuzz::{self, Searched};

use super::{Run, checked};
use crate::Source;
use crate::checker::Checker;
use crate::found::Found;
use crate::report::Showing;
use crate::search::armed::Armed;
use crate::search::{Ended, Search};

impl Run {
    /// Searches for `armed`'s plan, the property's corpus `entries` first after what the last
    /// search kept: what it failed with, if it did, else 0 random tries passed, as a search claims
    /// none.
    pub(crate) async fn search<T>(
        &self,
        armed: &Armed,
        domain: &impl Showing<T>,
        entries: &[Entry],
        check: &mut impl Checker<T>,
    ) -> Result<u32, String> {
        let dir = fuzz::dir(&armed.root, &self.identity.id);
        let mut seeds: Vec<Choices> = fuzz::read(&dir).unwrap_or_default();
        let before = seeds.len() as u64;
        seeds.extend(entries.iter().map(|entry| entry.choices.clone()));
        let each = async |source: &mut Source, watch: &dyn Fn(bool)| {
            checked(source, domain, check, watch).await
        };
        let ended = Search::new(armed).run(&seeds, each).await;
        let searched = Searched {
            kept: &ended.kept,
            reached: &ended.reached,
            found: ended.failed.is_some(),
        };
        // A folder that can't be written never fails the test: the next search starts afresh.
        let _ = fuzz::write(&dir, &searched, armed.keep);
        let Ended {
            failed, progress, ..
        } = ended;
        let Some((choices, failure)) = failed else {
            armed.searched(&progress);
            return Ok(0);
        };
        // A search that finds inside its first second has said no `PROGRESS`, and `FOUND` carries
        // no branches, so it says how far it got before it shrinks: fuzz's summary counts them.
        armed.progress(&progress);
        let from_corpus = known(entries, before, progress.tries, &choices);
        let found = Found {
            choices,
            seed: armed.seed,
            tries: progress.tries,
            discarded: 0,
            from_corpus,
            corpus: true,
            saved: false,
            failure,
            shrink_steps: 0,
            shrunk: false,
            flaky: false,
            searched: true,
            replayed: false,
            saved_under: None,
        };
        let (id, message) = self.saved_found(domain, check, found).await;
        armed.found(&id, progress.tries);
        Err(message)
    }
}

/// Whether the search's failing input is one of the corpus's `entries`, so `fuzz` says a failure
/// it recorded before isn't new: the one the try numbered `tries` ran, the entries coming right
/// after the `before` inputs the last search kept; or one of the same `choices`, kept there too.
fn known(entries: &[Entry], before: u64, tries: u64, choices: &Choices) -> bool {
    let last = before + entries.len() as u64;
    (before + 1..=last).contains(&tries)
        || entries
            .iter()
            .any(|entry| entry.choices.choices() == choices.choices())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choices(text: &str) -> Choices {
        Choices::parse(text).unwrap()
    }

    /// Two inputs kept by the last search run first, tries 1 and 2, then the two entries, tries 3
    /// and 4.
    #[test]
    fn a_failure_is_known_by_the_try_that_ran_an_entry_or_by_the_entrys_choices() {
        let entries = ["1/9", "2/9"].map(|text| Entry {
            hash: String::new(),
            choices: choices(text),
            domain: String::new(),
            input: String::new(),
        });
        let on = |tries| known(&entries, 2, tries, &choices("7/9"));
        assert_eq!([1, 2, 3, 4, 5].map(on), [false, false, true, true, false]);
        assert!(known(&entries, 2, 1, &choices("2/9")), "kept there too");
        assert!(!known(&[], 2, 3, &choices("1/9")));
    }
}
