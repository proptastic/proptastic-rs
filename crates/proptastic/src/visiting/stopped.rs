//! Why a search over every state can't say it visited them all, and what the property then fails
//! with.

use crate::report::{Fact, block};
use crate::run::{counted, grouped};
use crate::steps::LONGEST;

/// Why a search can't say it visited every state.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Stopped {
    /// Two runs of no steps end in states that aren't equal.
    NeverEqual { first: String, again: String },
    /// It ran out of runs, or of steps when `steps`, with states left to go on from.
    TooMany {
        states: usize,
        furthest: usize,
        most: usize,
        steps: bool,
    },
    /// Two runs reach a state, and go on from it differently: each as a failure shows it.
    Unlike { state: String, runs: [String; 2] },
}

impl Stopped {
    /// What the property `name` fails with, `width` wide.
    pub(crate) fn message(&self, name: &str, width: usize) -> String {
        let (header, facts, hint) = match self {
            Self::NeverEqual { first, again } => (
                format!("{name} failed: its state at the start isn't equal to itself"),
                vec![
                    Fact::new("one run", first.clone()),
                    Fact::new("another", again.clone()),
                ],
                "a run of no steps must always end in one state: give .in_every_state(…) what the \
                 next step depends on, and start each run the same"
                    .to_string(),
            ),
            Self::TooMany {
                states,
                furthest,
                most,
                steps,
            } => {
                let (limit, more) = if *steps {
                    (format!("the {LONGEST} steps a run may take"), "")
                } else {
                    let runs = format!("{} runs", grouped(*most as u64));
                    (runs, "allow more with .limit(…), ")
                };
                (
                    format!("{name} failed: {limit} didn't reach every state"),
                    vec![
                        Fact::new("states so far", grouped(*states as u64)),
                        Fact::new(
                            "the furthest",
                            counted(*furthest as u64, "step in", "steps in"),
                        ),
                    ],
                    format!(
                        "bound what the steps draw or how far the state can go, leave out of \
                         .in_every_state(…) what no step depends on, {more}or take it off to \
                         sample runs"
                    ),
                )
            }
            Self::Unlike { state, runs } => (
                format!("{name} failed: two runs reach one state, then go on differently"),
                vec![
                    Fact::new("state", state.clone()),
                    Fact::new("one run", runs[0].clone()),
                    Fact::new("another", runs[1].clone()),
                ],
                "the next step depends on something .in_every_state(…) leaves out: add it"
                    .to_string(),
            ),
        };
        block(&header, &facts, &[&hint], width)
    }
}
