//! How sure a pass is (decisions 37, 40 and 41): the `how sure:` line under a pass's claim, its
//! long form under `PROPTASTIC_EXPLAIN`, and, the first time a process prints one, the `why:` line
//! pointing to the docs' guide. Word for word as the Java edition prints them, and as the CLI's
//! `explain` works them out from a pass's event.
//!
//! With no failure in `n` independent random draws, the share of inputs drawn the same way that
//! fail is below `1 - 0.05^(1/n)` at 95% confidence, about `3/n`, the rule of three. It's a bound
//! on the domains' distribution only, so the line says "drawn this way".

use std::sync::atomic::{AtomicBool, Ordering};

use crate::run::{counted, grouped};
use crate::shares;

/// The docs' guide "How sure is a pass?", which the `why:` line points to.
pub(crate) const GUIDE: &str = "https://docs.proptastic.io/concepts/how-sure-is-a-pass/";

/// Whether this process has pointed to the guide yet: a run is the process the tests run in.
pub(crate) static POINTED: Pointed = Pointed::new();

/// The fewest draws from which 3/n is within a tenth of the exact bound.
const RULE_OF_THREE_FROM: u32 = 20;

/// The widest a line of the long form is, so it reads in a terminal without wrapping.
const WIDTH: usize = 80;

/// Whether the `why:` line has been said: once, whichever thread says it first.
pub(crate) struct Pointed(AtomicBool);

impl Pointed {
    /// Not yet said.
    pub(crate) const fn new() -> Self {
        Self(AtomicBool::new(false))
    }

    /// `       why: <guide>`, its label right-aligned under `how sure:`, the first time; none after.
    fn once(&self) -> Option<String> {
        let said = self.0.swap(true, Ordering::Relaxed);
        (!said).then(|| format!("       why: {GUIDE}"))
    }
}

/// What a pass counted: a property's tries, a stateful test's runs, or runs on threads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unit {
    Tries,
    Runs,
    ThreadedRuns,
}

impl Unit {
    /// Its name in an event's `howSure`.
    pub(crate) fn json(self) -> &'static str {
        match self {
            Unit::Tries => "tries",
            Unit::Runs => "runs",
            Unit::ThreadedRuns => "threadedRuns",
        }
    }

    fn one(self) -> &'static str {
        match self {
            Unit::Tries => "try",
            Unit::Runs | Unit::ThreadedRuns => "run",
        }
    }

    fn many(self) -> &'static str {
        match self {
            Unit::Tries => "tries",
            Unit::Runs | Unit::ThreadedRuns => "runs",
        }
    }

    /// What was drawn: inputs, or runs of steps.
    fn drawn(self) -> &'static str {
        match self {
            Unit::Tries => "inputs",
            Unit::Runs | Unit::ThreadedRuns => "runs",
        }
    }

    /// `1 try`, `1,000 runs`.
    fn counted(self, passed: u32) -> String {
        counted(u64::from(passed), self.one(), self.many())
    }
}

/// The upper bound on the failing share, after `passed` draws with no failure, at 95% confidence.
pub(crate) fn bound(passed: u32) -> f64 {
    1.0 - 0.05_f64.powf(1.0 / f64::from(passed))
}

/// `  how sure: 0 of 100 tries failed, so under 3% of inputs drawn this way fail it (95%
/// confidence)`, or none when no random try ran, as with examples alone.
pub(crate) fn line(passed: u32, unit: Unit) -> Option<String> {
    (passed > 0).then(|| {
        format!(
            "  how sure: 0 of {} failed, so under {}% of {} drawn this way fail it (95% \
             confidence)",
            unit.counted(passed),
            shares::under(bound(passed)),
            unit.drawn()
        )
    })
}

/// What a pass prints of how sure it is, each line after a line break, to follow its claim: the
/// [`line`], the long form under it when `explain`, and the `why:` line the first time `pointed`
/// is asked; nothing when no random try ran.
pub(crate) fn told(passed: u32, unit: Unit, explain: bool, pointed: &Pointed) -> String {
    let Some(line) = line(passed, unit) else {
        return String::new();
    };
    let mut lines = vec![line];
    if explain {
        lines.extend(explained(passed, unit));
    }
    lines.extend(pointed.once());
    format!("\n{}", lines.join("\n"))
}

/// The long form, `PROPTASTIC_EXPLAIN`'s: what was counted, on threads what was searched, how the
/// bound is worked out, what "drawn this way" covers and doesn't, and why shrinking has no part in
/// it, each fact four spaces in and wrapped at 80 columns.
pub(crate) fn explained(passed: u32, unit: Unit) -> Vec<String> {
    let mut lines = what_was_counted(passed, unit);
    if unit == Unit::ThreadedRuns {
        lines.extend(fact(
            "the schedules",
            "every schedule the first line names was run, in a fixed order, not drawn: that part \
             is a search, not a sample, so it needs no bound. The bound is over the runs.",
        ));
    }
    lines.extend(the_bound(passed, unit));
    let inputs = unit == Unit::Tries;
    lines.extend(fact(
        "drawn this way",
        if inputs { DRAWN_INPUTS } else { DRAWN_STEPS },
    ));
    lines.extend(fact(
        "edge cases",
        if inputs { INPUT_EDGES } else { STEP_EDGES },
    ));
    lines.extend(fact(
        "shrinking",
        "only runs after a failure, so it has no part in a pass.",
    ));
    lines
}

/// What the bound counts, and what it leaves out.
fn what_was_counted(passed: u32, unit: Unit) -> Vec<String> {
    let each = match unit {
        Unit::Tries => "",
        Unit::Runs => " each a whole sequence of steps,",
        Unit::ThreadedRuns => " each a sequence of steps for every thread,",
    };
    fact(
        &format!("the {}", unit.many()),
        &format!(
            "{}, drawn at random,{each} and none failed. Examples and corpus entries were \
             chosen, not drawn, so they aren't counted.",
            grouped(u64::from(passed))
        ),
    )
}

/// The bound, worked out: the exact share, and the rule of three it's close to.
fn the_bound(passed: u32, unit: Unit) -> Vec<String> {
    let exact = shares::exact(bound(passed));
    let all = if passed == 1 {
        format!("the one {}", unit.one())
    } else {
        format!("all {}", unit.counted(passed))
    };
    // A non-breaking space keeps the formula on one line.
    let formula = format!("1\u{a0}-\u{a0}0.05^(1/{passed})");
    let rule = if passed < RULE_OF_THREE_FROM {
        String::new()
    } else {
        format!(", about 3/{passed}: the rule of three")
    };
    fact(
        "the bound",
        &format!(
            "if {exact}% of {} drawn this way failed, {all} would pass only 5% of the time, and \
             less often if more failed. So, at 95% confidence, under {exact}% fail, shown \
             rounded up as {}%. That's {formula}{rule}.",
            unit.drawn(),
            shares::under(bound(passed))
        ),
    )
}

const DRAWN_INPUTS: &str = "from this property's domains, which draw small values and each \
     domain's edges most often. The bound says nothing of inputs they never draw, nor of how \
     often real use meets any input.";

const INPUT_EDGES: &str = "a value outside the domains, or one they seldom draw, may never have \
     been tried: widen them, or add it with .edges(…) or .example(…).";

const DRAWN_STEPS: &str = "steps and their arguments as this property draws them. The bound says \
     nothing of sequences it never draws, nor of how often real use takes any.";

const STEP_EDGES: &str = "a step or an argument the steps never draw was never tried: the counts \
     on the first line say which came up.";

/// `key: text`, four spaces in and wrapped at 80 columns, each line after the first six in: a
/// word goes to the next line when it and the space before it don't fit.
fn fact(key: &str, text: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = format!("    {key}:");
    for word in text.split(' ') {
        if line.chars().count() + 1 + word.chars().count() > WIDTH {
            lines.push(std::mem::replace(&mut line, "     ".to_string()));
        }
        line.push(' ');
        line.push_str(&word.replace('\u{a0}', " "));
    }
    lines.push(line);
    lines
}

#[cfg(test)]
mod tests;
