//! Where a search reads what an input reached: the counters and comparisons `proptastic-probes`
//! keeps for the instrumented code (RL19), through one interface a test can stand in for.

use proptastic_probes::{Compare, Features};

/// The coverage a search reads, the process's: each input runs between a [`reset`](Self::reset)
/// and a [`snapshot_into`](Self::snapshot_into), through one call site in this uninstrumented
/// library, so the counts are the input's own.
pub(crate) trait Probes {
    /// The counters the binary has: 0 when it was built without coverage.
    fn counters(&self) -> usize;
    /// The edges loaded: the counters, less those whose code the linker dropped, and those of
    /// proptastic's own code (decision 165).
    fn loaded(&self) -> usize;
    /// The edges `features` has reached, of those loaded: proptastic's own left out.
    fn edges(&self, features: &Features) -> usize;
    /// Every count back to 0.
    fn reset(&self);
    /// The counts since the last reset, into `counts`.
    fn snapshot_into(&self, counts: &mut Vec<u8>);
    /// `counts` with those of the branches that don't guide a search at 0: proptastic's own code's,
    /// and core's checks of an address, which branch on where memory falls.
    fn leave_out_unguiding(&self, counts: &mut [u8]);
    /// Whether the comparisons the code makes are kept, up to 64 an input.
    fn arm_compares(&self, armed: bool);
    /// The comparisons kept since they were armed, taken.
    fn take_compares(&self) -> Vec<Compare>;
}

/// The compiler's sanitizer coverage, as `proptastic-probes` reads it.
pub(crate) struct Sancov;

impl Probes for Sancov {
    fn counters(&self) -> usize {
        proptastic_probes::counters()
    }

    fn loaded(&self) -> usize {
        proptastic_probes::loaded()
    }

    fn edges(&self, features: &Features) -> usize {
        proptastic_probes::edges(features)
    }

    fn reset(&self) {
        proptastic_probes::reset();
    }

    fn snapshot_into(&self, counts: &mut Vec<u8>) {
        proptastic_probes::snapshot_into(counts);
    }

    fn leave_out_unguiding(&self, counts: &mut [u8]) {
        proptastic_probes::leave_out_unguiding(counts);
    }

    fn arm_compares(&self, armed: bool) {
        proptastic_probes::arm_compares(armed);
    }

    fn take_compares(&self) -> Vec<Compare> {
        proptastic_probes::take_compares()
    }
}
