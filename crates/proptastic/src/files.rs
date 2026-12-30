//! What a property leaves for the CLI and the next run, written through `proptastic-files`, the
//! crate the CLI reads them with (D12): its line in the manifest, its event, the counterexample it
//! saved, and its corpus (the `files` binding, E4; decisions 29, 51, 52, 58, 61 and 67).
//!
//! The settings say which: `PROPTASTIC_EVENTS=false`, as on a mutant's run, writes no event and no
//! manifest line (decision 25); `PROPTASTIC_REPLAY=false` neither replays nor saves a
//! counterexample; `PROPTASTIC_CORPUS=off` keeps no corpus, and `PROPTASTIC_CORPUS_RECORD` adds
//! each failing input to it. A file that can't be written never fails a test: the failure's message
//! already says all a person needs, and the files are a tool's convenience.

use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::SystemTime;

use proptastic_files::choices::Choices;
use proptastic_files::corpus::{self, Against, Entry};
use proptastic_files::counterexamples::{self, Counterexample};
use proptastic_files::events::{self, Event};
use proptastic_files::manifest::{self, Edition};
use proptastic_files::time::Instant;
use proptastic_files::token::Token;

use crate::identity::Identity;
use crate::place::proptastic_dir;
use crate::settings::Settings;

/// Where one property's files go, and which it writes.
pub(crate) struct Files {
    /// proptastic's directory: the manifest, the events and the counterexamples.
    pub dir: PathBuf,
    /// The property's exact id, which names its files.
    id: String,
    events: bool,
    replay: bool,
    record: bool,
    rekey: bool,
    corpus: Option<Kept>,
    /// mutastic's record, and the mutant this run tests, on a mutant's run that asks for it.
    matrix: Option<(PathBuf, String)>,
}

/// The property's corpus: its directory, its key, and its domains' shape and fingerprint.
pub(crate) struct Kept {
    dir: PathBuf,
    key: String,
    shape: String,
    fingerprint: String,
}

impl Files {
    /// The files of the property `identity` names, whose domains are of `shape`, under `settings`.
    pub(crate) fn of(settings: &Settings, identity: &Identity, shape: &str) -> Self {
        let key = identity.key();
        let corpus = settings.corpus.as_ref().map(|root| Kept {
            dir: corpus::dir(root, &key),
            key,
            shape: shape.to_string(),
            fingerprint: corpus::fingerprint(shape),
        });
        let matrix = settings.corpus_matrix.clone().zip(settings.mutant.clone());
        Self {
            dir: proptastic_dir(settings.dir.as_deref()),
            id: identity.id.clone(),
            events: settings.events,
            replay: settings.replay,
            record: settings.corpus_record,
            rekey: settings.corpus_rekey,
            corpus,
            matrix,
        }
    }

    /// The counterexample the last run saved, to replay first; none when replay is off, or the
    /// file is refused, which counts as none saved (decision 67).
    pub(crate) fn saved(&self) -> Option<Counterexample> {
        if !self.replay {
            return None;
        }
        counterexamples::read(&self.dir, &self.id).ok().flatten()
    }

    /// Saves `choices`, found from `seed`, when replay is on, with `tzdb`, the tz database's
    /// version, when they draw a value in a region zone; either way the counterexample's id: the
    /// saved file's, kept when its choices are these, else a new one (decisions 52, 67 and 91).
    pub(crate) fn save(&self, seed: u64, choices: &Choices, tzdb: Option<&str>) -> String {
        let saved = self
            .replay
            .then(|| counterexamples::save(&self.dir, &self.id, seed, choices, tzdb).ok())
            .flatten()
            .and_then(|saved| saved.id);
        saved.unwrap_or_else(|| counterexamples::id_for(&self.dir, &self.id, choices))
    }

    /// Deletes the saved counterexample, which passed.
    pub(crate) fn passed_saved(&self) {
        let _ = counterexamples::delete(&self.dir, &self.id);
    }

    /// Records the property's line in the manifest.
    pub(crate) fn manifest(&self, property: &manifest::Property) {
        if self.events {
            let _ = manifest::record(&self.dir, Edition::Rust, property);
        }
    }

    /// Writes the property's event, over the last, with its input's replay token, if it has one;
    /// whether it was written.
    pub(crate) fn event(&self, event: &Event, token: Option<&Token>) -> bool {
        self.events && events::write_with_token(&self.dir, &self.id, event, token).is_ok()
    }

    /// Writes the event of a property that failed with no counterexample, over the last.
    pub(crate) fn inconclusive(&self, event: &events::Inconclusive) {
        if self.events {
            let _ = events::write_inconclusive(&self.dir, &self.id, event);
        }
    }

    /// The file the property's event goes to, when events are written.
    pub(crate) fn event_file(&self) -> Option<PathBuf> {
        self.events.then(|| events::file(&self.dir, &self.id))
    }

    /// The corpus's entries, fewer choices first, then smaller, once the directory says its
    /// property; none without a corpus.
    pub(crate) fn entries(&self) -> Vec<Entry> {
        let Some(kept) = &self.corpus else {
            return Vec::new();
        };
        let _ = corpus::describe(&kept.dir, &kept.key, &kept.fingerprint, &kept.shape);
        corpus::read_kept(&kept.dir).map_or_else(|_| Vec::new(), |read| read.entries)
    }

    /// With `PROPTASTIC_CORPUS_REKEY` on, the stale entries, to be written again under the domains
    /// as they are now if their choices still decode the same.
    pub(crate) fn stale(&self) -> Vec<Entry> {
        match &self.corpus {
            Some(kept) if self.rekey => self
                .entries()
                .into_iter()
                .filter(|entry| entry.stale_under(&kept.fingerprint))
                .collect(),
            _ => Vec::new(),
        }
    }

    /// How many of `entries` are stale: found under other domains than these.
    pub(crate) fn stale_among(&self, entries: &[Entry]) -> usize {
        self.corpus.as_ref().map_or(0, |kept| {
            let stale = |entry: &&Entry| entry.stale_under(&kept.fingerprint);
            entries.iter().filter(stale).count()
        })
    }

    /// Writes `entry` again under the domains' fingerprint now.
    pub(crate) fn rekey(&self, entry: &Entry) {
        if let Some(kept) = &self.corpus {
            let _ = corpus::rekey(&kept.dir, entry, &kept.fingerprint);
        }
    }

    /// Adds a failing input to the corpus, with `input`, as the failure shows it, when each one
    /// is recorded.
    pub(crate) fn add(&self, choices: &Choices, input: &str) {
        match &self.corpus {
            Some(kept) if self.record => {
                let _ = corpus::add(&kept.dir, choices, input, &kept.fingerprint);
            }
            _ => {}
        }
    }

    /// Whether this is a mutant's run that keeps mutastic's record of what each entry caught: it
    /// names the record's file and the mutant, and there's a corpus.
    pub(crate) fn measures(&self) -> bool {
        self.matrix.is_some() && self.corpus.is_some()
    }

    /// Appends to mutastic's record how the mutant fared against each entry.
    pub(crate) fn measured(&self, outcomes: &[(&Entry, Against)]) {
        let (Some((file, mutant)), Some(kept)) = (&self.matrix, &self.corpus) else {
            return;
        };
        let lines: String = outcomes
            .iter()
            .map(|(entry, against)| {
                corpus::measured(&kept.key, entry, mutant, *against, &kept.fingerprint)
            })
            .collect();
        let _ = corpus::append(file, &lines);
    }
}

/// The run's stamp: 16 hex digits drawn once in a test process, the same in every event it writes,
/// so a reader can tell which properties ran together (decision 61).
pub(crate) fn run_stamp() -> &'static str {
    static RUN: OnceLock<String> = OnceLock::new();
    RUN.get_or_init(|| format!("{:016x}", crate::property::fresh_seed()))
}

/// When a property started, as its events say it: in UTC to the millisecond.
pub(crate) fn written(time: SystemTime) -> String {
    Instant::from_system(time).map_or_else(String::new, Instant::written)
}

#[cfg(test)]
mod tests;
