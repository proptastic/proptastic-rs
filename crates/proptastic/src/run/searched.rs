//! A run's coverage-guided search, in place of its random tries when `fuzz` armed it (decision 69):
//! from the inputs the last search of the property kept and the corpus's entries, until its time
//! is up, it's stopped, or an input fails. A failure is shrunk and saved as any other, its header
//! counting the tries of a search; else no pass is claimed and no pass's event written. Either way
//! what it kept goes to the fuzz-only area, `.proptastic/fuzz/<name>/`, for the next search.

use proptastic_files::choices::Choices;
use proptastic_files::corpus::Entry;
use proptastic_files::fuzz::{self, Searched};

use super::{Run, checked};
use crate::Domain;
use crate::attempt::CheckResult;
use crate::found::Found;
use crate::report::Shows;
use crate::search::armed::Armed;
use crate::search::{Ended, Search};

impl Run {
    /// Searches for `armed`'s plan, the property's corpus `entries` first after what the last
    /// search kept: what it failed with, if it did, else 0 random tries passed, as a search claims
    /// none.
    pub(crate) fn search<T: Shows, R: CheckResult>(
        &self,
        armed: &Armed,
        domain: &impl Domain<T>,
        entries: &[Entry],
        check: &mut impl FnMut(T) -> R,
    ) -> Result<u32, String> {
        let dir = fuzz::dir(&armed.root, &self.identity.id);
        let mut seeds: Vec<Choices> = fuzz::read(&dir).unwrap_or_default();
        seeds.extend(entries.iter().map(|entry| entry.choices.clone()));
        let ended = Search::new(armed).run(&seeds, |source, before| {
            checked(source, domain, check, before)
        });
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
        let found = Found {
            choices,
            seed: armed.seed,
            tries: progress.tries,
            discarded: 0,
            from_corpus: false,
            corpus: true,
            saved: false,
            failure,
            shrink_steps: 0,
            shrunk: false,
            flaky: false,
            searched: true,
        };
        let (id, message) = self.saved_found(domain, check, found);
        armed.found(&id, progress.tries);
        Err(message)
    }
}
