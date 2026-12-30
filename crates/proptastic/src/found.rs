//! [`Found`], a failing input as the run hands it to the report: where the search and shrinking
//! meet what a failure says ([`crate::report`]).

use proptastic_files::choices::Choices;

use crate::attempt::Failure;

/// A failing input the run found, as shrinking left it: what draws it, how it was found, and what
/// the check said on it.
pub(crate) struct Found {
    /// The choices that draw the input, which a failure draws again to show it.
    pub choices: Choices,
    pub seed: u64,
    /// The tries up to the failing one, that one included; 0 for the saved counterexample.
    pub tries: u64,
    pub discarded: u32,
    pub from_corpus: bool,
    /// Whether the input goes into the corpus, when failing inputs are recorded: not a saved
    /// counterexample replayed, as Java keeps it out.
    pub corpus: bool,
    /// Whether it's the counterexample the last run saved, failing again before any try.
    pub saved: bool,
    /// What the check said on these choices.
    pub failure: Failure,
    /// The smaller failing inputs shrinking went through.
    pub shrink_steps: u64,
    /// Whether shrinking ran and kept the same failure, however few steps it took: the report's
    /// `shrunk counterexample`.
    pub shrunk: bool,
    /// Whether the input passed when it ran again, so it wasn't shrunk.
    pub flaky: bool,
    /// Whether it's the input of the replay token the run was given (decision 226).
    pub replayed: bool,
    /// Whether a coverage-guided search found it, so its tries are a search's (decision 69).
    pub searched: bool,
    /// The tz database's version the saved counterexample, or the replay token, was made under, when
    /// it's that one replayed and it drew a value in a region zone (decision 91).
    pub saved_under: Option<String>,
}

impl Found {
    /// Whether its seed draws it again: not what this machine kept, a search or a replay token.
    pub(crate) fn seeded(&self) -> bool {
        !(self.saved || self.from_corpus || self.searched || self.replayed)
    }
}
