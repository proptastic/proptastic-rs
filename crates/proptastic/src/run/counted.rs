//! What a run counts besides its passes and failures: the labels `classify` and `require` mark, the
//! health checks over its first random draws (decision 46), and whether the shares `require`
//! asked for were met (decisions 45 and 107), each of which can end the run with no
//! counterexample, as no one input is wrong.

use std::rc::Rc;

use proptastic_files::events::Incomplete;

use super::{Count, Ended, Run, Tries, counted, grouped, said};
use crate::attempt::{Outcome, caught};
use crate::checker::{Checker, within};
use crate::coverage::{self, HINT, Judge, MORE, SETTLE, TO_FAIL, Unsure, fact};
use crate::exhaustive;
use crate::health::{self, Drawing, Health, measured};
use crate::report::Showing;
use crate::report::block;
use crate::statistics;
use crate::targeting::{Scores, Scoring};
use crate::visiting::Places;
use crate::{Domain, Source};

impl Run {
    /// The run, with the health checks `allowed` says are fine, each with why.
    pub(crate) fn allowing(mut self, allowed: Vec<(&'static str, String)>) -> Self {
        self.allowed = allowed;
        self
    }

    /// With `.exhaustively()` said or not.
    pub(crate) fn exhaustively(mut self, every: bool) -> Self {
        self.exhaustively = every;
        self
    }

    /// With where its steps' runs end, when `.in_every_state(…)` was said, and the most runs to
    /// visit every state in.
    pub(crate) fn visiting(mut self, places: Option<(Rc<dyn Places>, u32)>) -> Self {
        self.visiting = places;
        self
    }

    /// A stateful test's run or not: its tries are runs of steps, which a pass counts as runs and
    /// never hints to check exhaustively.
    pub(crate) fn stateful(mut self, stateful: bool) -> Self {
        self.stateful = stateful;
        self
    }

    /// Steps on threads or not: a pass counts their runs as runs on threads.
    pub(crate) fn threaded(mut self, threaded: bool) -> Self {
        self.threaded = threaded;
        self
    }

    /// With the command that runs its test alone, without the seed, which every rerun and replay
    /// line starts from; none where it can't be told.
    pub(crate) fn rerunning(mut self, command: Option<String>) -> Self {
        self.command = command;
        self
    }

    /// With its draws' names, one for each draw, none where a draw has none (decision 141): the
    /// failure, `fails for any` and the sizes table name a draw by them.
    pub(crate) fn named(mut self, names: Vec<Option<String>>) -> Self {
        self.sizes.get_mut().named(names.clone());
        self.names = names;
        self
    }

    /// With whether `#[proptastic::property]` read a part of the check's parameters for each
    /// draw, which says how a failure tells the reader to name a draw with none (decision 190).
    pub(crate) fn read_each(mut self, read: bool) -> Self {
        self.read_each = read;
        self
    }

    /// One try of `check` on what `source` draws from `domain`, counting the labels it marks and
    /// keeping the scores it says when it runs and isn't discarded.
    pub(super) async fn one<T>(
        &self,
        source: &mut Source,
        ran: impl Fn(&Source) -> bool,
        domain: &impl Domain<T>,
        check: &mut impl Checker<T>,
    ) -> One {
        source.several(domain.several());
        let mut marking = self.labels.borrow_mut().marking();
        let mut scoring = Scoring::new();
        let tried = async {
            let draw = async { caught(|| domain.draw_for_check(source)) };
            let (drawn, drawing) = measured(draw).await;
            let outcome = match drawn {
                Ok(_) if ran(source) => None,
                Ok(value) => {
                    let lent = source.lent();
                    let outcome = check.attempt(value).await;
                    source.returned(lent);
                    Some(outcome)
                }
                Err(outcome) => Some(outcome),
            };
            (outcome, drawing)
        };
        let (outcome, drawing) = within(&mut marking, within(&mut scoring, tried)).await;
        let mut labels = self.labels.borrow_mut();
        let held = labels.marked(marking);
        let counted = outcome.as_ref().is_some_and(counts);
        if counted {
            labels.add(held);
            self.sizes.borrow_mut().add(source.sizes(), domain.draws());
        }
        One {
            outcome,
            drawing,
            scores: if counted {
                scoring.scores()
            } else {
                Vec::new()
            },
        }
    }

    /// A random draw, for the health checks, judged once their window is full.
    pub(super) fn drew(
        &self,
        health: &mut Health,
        source: &Source,
        (outcome, drawing): (&Outcome, Drawing),
        ended: Ended,
    ) -> Result<(), String> {
        let discarded = !counts(outcome);
        health.count(source.mark(), discarded, drawing);
        if health.full() {
            self.healthy(health, ended)?;
        }
        Ok(())
    }

    /// Judges the health checks once, warning on stderr when drawing was slow, and failing the run
    /// on any check it fails.
    pub(super) fn healthy(&self, health: &mut Health, ended: Ended) -> Result<(), String> {
        let failed = health.judge();
        let seed = self.seeding.seed;
        let property = (self.identity.name.as_str(), seed);
        if let Some(slow) = health.slow(property, self.rerun_fact(seed), self.width) {
            health::warn(&slow);
        }
        if failed.is_empty() {
            return Ok(());
        }
        let header = format!(
            "{} failed a health check (seed {:#x})",
            self.identity.name, self.seeding.seed
        );
        let rerun = self.rerun_fact(self.seeding.seed);
        let message = health::failure(&header, &failed, rerun, self.width);
        let names = failed.iter().map(|fact| fact.key.to_string()).collect();
        self.inconclusive("healthCheck", names, ended, &message);
        Err(self.painted(message))
    }

    /// Whether each label `require` asked for came up often enough: more tries while that's
    /// unsure, doubling up to 64 times those asked; a failure once a label is surely too rare; and
    /// the labels still unsure at the cap, incomplete, as the pass's event records them.
    pub(super) async fn covered<T>(
        &self,
        tries: &mut Tries,
        domain: &impl Showing<T>,
        entries: &[proptastic_files::corpus::Entry],
        check: &mut impl Checker<T>,
    ) -> Result<Option<Vec<Incomplete>>, String> {
        let mut judge = Judge::new(
            self.certainty,
            tries.every.is_some() || tries.visiting.is_some(),
        );
        let most = tries.count.limit.saturating_mul(MORE);
        let mut verdict = judge.look(&self.labels.borrow(), u64::from(tries.count.tried));
        while !verdict.unsure.is_empty()
            && verdict.too_rare.is_empty()
            && tries.count.limit < most
            && self.tries > 0
            && !tries.ran_out
        {
            tries.count.limit = most.min(tries.count.limit.saturating_mul(2));
            self.more(tries, domain, entries, check).await?;
            verdict = judge.look(&self.labels.borrow(), u64::from(tries.count.tried));
        }
        let ran = u64::from(tries.count.tried);
        if !verdict.too_rare.is_empty() {
            let message = self.too_rare(&verdict.too_rare, ran);
            let ended = Ended::of(&tries.count);
            self.inconclusive("coverage", verdict.too_rare, ended, &message);
            return Err(self.painted(message));
        }
        if verdict.unsure.is_empty() {
            return Ok(None);
        }
        let said = self.incomplete(&verdict.unsure, ran).map_err(|message| {
            let labels = verdict.unsure.iter().map(|unsure| unsure.label.clone());
            let ended = Ended::of(&tries.count);
            self.inconclusive("coverage", labels.collect(), ended, &message);
            self.painted(message)
        })?;
        println!("{}", self.painted(said));
        Ok(Some(coverage::recorded(&verdict.unsure, self.certainty)))
    }

    /// The failure for labels surely too rare: a fact for each, the rerun line, what to do, then
    /// the table.
    fn too_rare(&self, labels: &[String], ran: u64) -> String {
        let counted = self.labels.borrow();
        let mut facts: Vec<_> = labels
            .iter()
            .map(|label| {
                let asked = counted
                    .required
                    .iter()
                    .find(|(asked, _)| asked == label)
                    .map_or(0.0, |(_, percent)| *percent);
                let told = coverage::told(label, counted.count(label), ran, asked);
                fact("too rare", told)
            })
            .collect();
        facts.extend(self.rerun_fact(self.seeding.seed));
        let header = format!(
            "{} covered too little in {} tries (seed {:#x})",
            self.identity.name,
            grouped(ran),
            self.seeding.seed
        );
        let report = block(&header, &facts, &[HINT], self.width);
        let sizes = self.sizes_table();
        format!("{report}\n\n{}{sizes}", counted.table(ran))
    }

    /// Labels still unsure at the cap, and the rerun line: what a pass prints, or, with
    /// `PROPTASTIC_INCOMPLETE=fail`, the property's failure with the `classify` table.
    fn incomplete(&self, labels: &[Unsure], ran: u64) -> Result<String, String> {
        let mut facts = coverage::incomplete(labels, self.certainty);
        facts.extend(self.rerun_fact(self.seeding.seed));
        let fails = self.incomplete_fails;
        let header = format!(
            "{} {} incomplete after {} tries (seed {:#x})",
            self.identity.name,
            if fails {
                "failed: its coverage is"
            } else {
                "passed, but its coverage is"
            },
            grouped(ran),
            self.seeding.seed
        );
        let warnings: &[&str] = if fails { &[SETTLE] } else { &[SETTLE, TO_FAIL] };
        let report = block(&header, &facts, warnings, self.width);
        if fails {
            let table = self.labels.borrow().table(ran);
            let sizes = self.sizes_table();
            return Err(format!("{report}\n\n{table}{sizes}"));
        }
        Ok(report)
    }

    /// What a pass says on stdout before its statistics, if anything; and on stderr, that its
    /// budget ran out before its tries did.
    pub(super) fn print_passed<T>(&self, tries: &Tries, domain: &impl Domain<T>) {
        if let Some(said) = self.pass_line(tries, domain) {
            println!("{}", self.painted(said));
        }
        eprint!("{}", self.budget_line(tries));
    }

    /// That a pass ran every value, or, for a random pass over draws with no more values than it
    /// tried, nor than `.exhaustively()` runs, how to check them all (decision 47); nothing when it
    /// tried nothing, or its budget ran out first, as then it tried fewer than it meant to.
    pub(super) fn pass_line<T>(&self, tries: &Tries, domain: &impl Domain<T>) -> Option<String> {
        let ran = u64::from(tries.count.tried);
        let name = &self.identity.name;
        if tries.ran_out {
            return None;
        }
        if let Some(search) = &tries.visiting {
            return Some(search.passed(name));
        }
        if tries.every.is_some() {
            let discarded = u64::from(tries.count.discarded);
            return Some(exhaustive::passed(name, ran, discarded));
        }
        if ran == 0 || self.stateful {
            return None;
        }
        let every = exhaustive::every(domain, exhaustive::MOST.min(tries.count.tried as usize))?;
        Some(exhaustive::hint(name, ran, every.len() as u64))
    }

    /// `proptastic: fee_test passed 40 of 100 tries before its budget of 2s ran out` and a line
    /// break, when it did; else nothing.
    pub(super) fn budget_line(&self, tries: &Tries) -> String {
        let Some(budget) = self.budget.filter(|_| tries.ran_out) else {
            return String::new();
        };
        if let Some(search) = &tries.visiting {
            return format!(
                "proptastic: {} passed in {} so far, before its budget of {} ran out\n",
                self.identity.name,
                counted(search.states() as u64, "state", "states"),
                said(budget)
            );
        }
        let limit = u64::from(tries.count.limit);
        format!(
            "proptastic: {} passed {} of {} before its budget of {} ran out\n",
            self.identity.name,
            grouped(u64::from(tries.count.tried)),
            counted(limit, "try", "tries"),
            said(budget)
        )
    }

    /// A pass's statistics, with `PROPTASTIC_STATISTICS` on and labels or sizes to show: the
    /// header, then the `classify` table and the `sizes` table, each if it has rows, on stdout.
    pub(super) fn print_statistics(&self, count: &Count) {
        if let Some(printed) = self.pass_statistics(count) {
            println!("{printed}");
        }
    }

    /// What [`Run::print_statistics`] prints, if anything.
    fn pass_statistics(&self, count: &Count) -> Option<String> {
        let labels = self.labels.borrow();
        let sizes = self.sizes.borrow();
        if (labels.is_empty() && sizes.is_empty()) || !self.statistics {
            return None;
        }
        let ran = u64::from(count.tried);
        let header = statistics::passed(&self.identity.name, ran, u64::from(count.discarded));
        let mut printed = vec![header];
        if !labels.is_empty() {
            printed.push(labels.table(ran));
        }
        if !sizes.is_empty() {
            printed.push(sizes.table());
        }
        Some(printed.join("\n"))
    }

    /// What a failure after `tries` says of its labels: a blank line and the `classify` table,
    /// then the `sizes` table, or nothing when no try was labelled, so failure output stays short.
    pub(super) fn failure_statistics(&self, tries: u64) -> String {
        let labels = self.labels.borrow();
        if labels.is_empty() {
            return String::new();
        }
        format!("\n\n{}{}", labels.table(tries), self.sizes_table())
    }

    /// A blank line and the `sizes` table, to go under the `classify` table; nothing when no sized
    /// value was drawn.
    fn sizes_table(&self) -> String {
        let sizes = self.sizes.borrow();
        if sizes.is_empty() {
            return String::new();
        }
        format!("\n\n{}", sizes.table())
    }
}

/// One try as it went: none when a corpus entry already drew it, what drawing took, and the
/// scores it said, none unless it counts.
pub(super) struct One {
    pub outcome: Option<Outcome>,
    pub drawing: Drawing,
    pub scores: Scores,
}

/// Whether a try that went this way is counted, as one that ran: not discarded.
fn counts(outcome: &Outcome) -> bool {
    !matches!(outcome, Outcome::Discarded(_))
}

#[cfg(test)]
mod tests;
