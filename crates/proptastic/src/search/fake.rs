//! Coverage a test makes by hand, for searches run without an instrumented build: a check calls
//! [`hit`] where instrumented code would bump a counter, and [`compared`] where it would compare
//! with a constant; and answers kept for the test to read. All of it is the thread's, as each test
//! runs on a thread of its own.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;

use proptastic_probes::{Compare, Features};

use super::armed::{Answers, Armed, Arming};
use super::probes::Probes;
use crate::identity::Identity;
use crate::settings::Settings;

/// How many counters the hand-made coverage has.
pub(crate) const COUNTERS: usize = 64;

/// How many of the last counters are proptastic's own, as its generic engine's are in an
/// instrumented build: no count of branches has them.
pub(crate) const OWN: usize = 4;

/// How many counters before proptastic's are core's checks of an address, as a debug build's are:
/// counted, but guiding no search.
pub(crate) const ADDRESS_CHECKS: usize = 2;

thread_local! {
    static COUNTS: RefCell<Vec<u8>> = RefCell::new(vec![0; COUNTERS]);
    static COMPARES: RefCell<Vec<Compare>> = const { RefCell::new(Vec::new()) };
    static ARMED: Cell<bool> = const { Cell::new(false) };
    static SAID: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static STOP: Cell<bool> = const { Cell::new(false) };
    static RESETS: Cell<usize> = const { Cell::new(0) };
}

/// Counts the edge `edge` once, wrapping at 256 as the compiler's counters do.
pub(crate) fn hit(edge: usize) {
    COUNTS.with_borrow_mut(|counts| counts[edge] = counts[edge].wrapping_add(1));
}

/// A comparison a byte wide of `value` with the constant `constant`, kept while armed.
pub(crate) fn compared(constant: u64, value: u64) {
    if ARMED.get() {
        COMPARES.with_borrow_mut(|compares| {
            compares.push(Compare {
                width: 1,
                constant: true,
                left: constant,
                right: value,
            });
        });
    }
}

/// The answers said so far, taken.
pub(crate) fn said() -> Vec<String> {
    SAID.take()
}

/// Tells the search to stop, or not.
pub(crate) fn stop(stopping: bool) {
    STOP.set(stopping);
}

/// How many times the counters were reset.
pub(crate) fn resets() -> usize {
    RESETS.get()
}

/// Hand-made coverage, with `counters` counters: 0 is a build without coverage.
pub(crate) struct Fake {
    pub counters: usize,
}

impl Probes for Fake {
    fn counters(&self) -> usize {
        self.counters
    }

    fn loaded(&self) -> usize {
        self.counters - OWN
    }

    /// The edges reached but the last [`OWN`], which are proptastic's.
    fn edges(&self, features: &Features) -> usize {
        features
            .reached()
            .filter(|&probe| probe < self.counters - OWN)
            .count()
    }

    fn reset(&self) {
        RESETS.set(RESETS.get() + 1);
        COUNTS.with_borrow_mut(|counts| counts.fill(0));
    }

    fn snapshot_into(&self, counts: &mut Vec<u8>) {
        COUNTS.with_borrow(|now| counts.clone_from(now));
    }

    /// The last [`OWN`], proptastic's, and the [`ADDRESS_CHECKS`] before them, at 0.
    fn leave_out_unguiding(&self, counts: &mut [u8]) {
        let guiding = self
            .counters
            .saturating_sub(OWN + ADDRESS_CHECKS)
            .min(counts.len());
        counts[guiding..].fill(0);
    }

    /// As the probes' does: armed or not, the comparisons kept so far are forgotten.
    fn arm_compares(&self, armed: bool) {
        COMPARES.take();
        ARMED.set(armed);
    }

    fn take_compares(&self) -> Vec<Compare> {
        COMPARES.take()
    }
}

/// Answers kept for the test.
pub(crate) struct Said;

impl Answers for Said {
    fn say(&self, fields: &[&str]) {
        SAID.with_borrow_mut(|said| said.push(fields.join("\t")));
    }

    fn stopping(&self) -> bool {
        STOP.get()
    }
}

/// A search armed for `property` under `settings`, from `seed`, reading `counters` hand-made
/// counters, keeping what it kept under `root`.
pub(crate) fn armed(
    property: &str,
    seed: u64,
    settings: &Settings,
    counters: usize,
    root: PathBuf,
) -> Armed {
    let arming = Arming {
        property: property.to_string(),
        seed: Some(seed),
        limit: super::hang::LIMIT,
    };
    Armed {
        root,
        ..Armed::of(
            &arming,
            settings,
            Box::new(Fake { counters }),
            Box::new(Said),
        )
    }
}

/// A search armed, as `fuzz` arms one, for the property `settings` arms, with hand-made
/// coverage, keeping what it kept in `fuzz` beside proptastic's directory.
pub(crate) fn arming(settings: &Settings, identity: &Identity) -> Option<Armed> {
    let arming = settings.fuzz.as_ref()?;
    let seed = arming.seed.unwrap_or(1);
    let root = settings.dir.clone().unwrap_or_default().join("fuzz");
    (arming.property == identity.id).then(|| armed(&identity.id, seed, settings, COUNTERS, root))
}

/// As [`arming`], with a build that has no counters.
pub(crate) fn uncovered(settings: &Settings, identity: &Identity) -> Option<Armed> {
    let root = settings.dir.clone().unwrap_or_default().join("fuzz");
    settings
        .fuzz
        .as_ref()
        .map(|_| armed(&identity.id, 1, settings, 0, root))
}

/// Whether comparisons are armed now.
pub(crate) fn comparing() -> bool {
    ARMED.get()
}
