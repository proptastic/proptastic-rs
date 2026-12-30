//! A run given a replay token (decision 226): the one input it holds and nothing else, no pinned
//! example, saved counterexample, corpus entry or random try. It fails the property as any
//! counterexample does, but isn't shrunk, or passes, claiming nothing of what a run's tries reach.
//! A token this property didn't draw is refused, whatever the check made of it.

use std::collections::BTreeMap;

use proptastic_files::events::{Event, Passed};
use proptastic_files::token::Token;

use super::{Run, hex, profile};
use crate::Source;
use crate::attempt::{Outcome, caught};
use crate::checker::{Checker, within};
use crate::found::Found;
use crate::report::{self, Showing, Shown, block};
use crate::rerun;
use crate::source_form::written::Writing;
use crate::spans::Label;

/// The longest replay token a failure's `replay:` line shows unless `PROPTASTIC_TOKENS` is on; an
/// event has any.
const SHOWN_AT_MOST: usize = 1_000;

impl Run {
    /// The one input `token` holds, in place of every other: what the property fails with on it;
    /// or, once it has said how the input went, 0 random tries passed.
    pub(crate) async fn replay<T>(
        &self,
        token: &Token,
        domain: &impl Showing<T>,
        check: &mut impl Checker<T>,
    ) -> Result<u32, String> {
        self.manifest();
        self.judging(false);
        let mut ended = self.replaying(token, domain, check).await?;
        if self.failed_later()? {
            // Judged as it runs, this time.
            ended = self.replaying(token, domain, check).await?;
        }
        let (source, outcome) = ended;
        let by = match outcome {
            Outcome::Passed => None,
            Outcome::Discarded(by) => Some(by),
            Outcome::Failed(failure) => {
                let found = Found {
                    choices: source.choices(),
                    seed: self.seeding.seed,
                    tries: 0,
                    discarded: 0,
                    from_corpus: false,
                    corpus: false,
                    saved: false,
                    failure,
                    shrink_steps: 0,
                    shrunk: false,
                    flaky: false,
                    searched: false,
                    replayed: true,
                    saved_under: token.tzdb().map(String::from),
                };
                return Err(self.found(domain, check, found).await);
            }
        };
        let versions = token.tzdb().zip(report::tzdb());
        let said = went(&self.identity.name, by, versions, self.width);
        println!("{}", self.painted(said));
        let _ = self.files.event(&self.replayed(by.is_some()), Some(token));
        Ok(0)
    }

    /// The try `token` replays, and what it drew; refused if that isn't what this property draws:
    /// before the check runs, but for steps drawn as they're taken, whose choices are only known
    /// once they ran.
    async fn replaying<T>(
        &self,
        token: &Token,
        domain: &impl Showing<T>,
        check: &mut impl Checker<T>,
    ) -> Result<(Source, Outcome), String> {
        let mut source = Source::replay(&token.choices());
        let outcome = match caught(|| source.draw_for_check_in(Label::Draw, domain)) {
            Ok(value) => {
                if !self.may_fit(token, &source) {
                    return Err(self.misfit(token));
                }
                let lent = source.lent();
                // Writing, as a stateful test's failure shows its steps from this run.
                let outcome = within(&mut Writing::new(), check.attempt(value)).await;
                source.returned(lent);
                outcome
            }
            Err(outcome) => outcome,
        };
        if token.fits(&self.identity.id, source.so_far()) {
            Ok((source, outcome))
        } else {
            Err(self.misfit(token))
        }
    }

    /// Whether what `source` drew before the check runs can be `token`'s: all of it, or steps that
    /// are drawn as they're taken, so none yet.
    fn may_fit(&self, token: &Token, source: &Source) -> bool {
        let drawn = source.so_far();
        source.lends() || (drawn.len() == token.len() && token.fits(&self.identity.id, drawn))
    }

    fn misfit(&self, token: &Token) -> String {
        format!(
            "proptastic: the replay token {} doesn't fit {}: it's from another test, or this \
             one's domains have changed since",
            token.shown(),
            self.identity.name
        )
    }

    /// The event of a replay that didn't fail: a pass of one try, or of none when it was
    /// `discarded`.
    fn replayed(&self, discarded: bool) -> Event {
        Event::Passed(Box::new(Passed {
            stamp: self.stamp(),
            tries: u64::from(!discarded),
            discarded: u64::from(discarded),
            seed: hex(self.seeding.seed),
            corpus: 0,
            profile: profile(self.profile),
            budget: None,
            statistics: BTreeMap::new(),
            sizes: None,
            targets: None,
            duration_ms: self.milliseconds(),
            how_sure: None,
            model: None,
            outcomes: None,
            incomplete: None,
        }))
    }

    /// The rerun line of `found`; none for a replay token's input, which no seed drew.
    pub(super) fn rerun_of(&self, found: &Found) -> Option<String> {
        self.rerun_line(found.seed).filter(|_| !found.replayed)
    }

    /// The line that runs `found` alone, from its `token`, where the pin or the seed can't bring it
    /// back: it has no source form, or came from what this machine kept, a search or a token; or on
    /// every failure, whatever the token's length, with `PROPTASTIC_TOKENS`.
    pub(super) fn replay_line(
        &self,
        found: &Found,
        shown: &Shown,
        token: Option<&Token>,
    ) -> Option<String> {
        let token = token
            .map(Token::to_string)
            .filter(|token| self.tokens || token.len() <= SHOWN_AT_MOST)?;
        let brought_back = found.seeded() && shown.pin(usize::MAX).is_some();
        (self.tokens || !brought_back).then(|| rerun::replay(self.command.as_deref(), &token))
    }
}

/// What a replay of `name`'s input that didn't fail says: that it passed, or what discarded the
/// input, `by`; and, of `versions`, the token's tz database and this run's, that another may have
/// drawn another value.
pub(super) fn went(
    name: &str,
    by: Option<&str>,
    versions: Option<(&str, &str)>,
    width: usize,
) -> String {
    let said = match by {
        Some(by) => format!("{name} discarded the replayed input: {by}"),
        None => format!("{name} passed on the replayed input"),
    };
    let warning = versions
        .filter(|(made, now)| made != now)
        .map(|(made, now)| report::other_tzdb_of_token(made, now));
    let warnings: Vec<&str> = warning.iter().map(String::as_str).collect();
    block(&said, &[], &warnings, width)
}

/// Prints what a pass claims.
pub(crate) fn say(claim: &str) {
    print!("{}", line(claim));
}

/// The line that says what a pass claims: nothing after a replay token's input, which has said how
/// it went and has an empty claim.
pub(super) fn line(claim: &str) -> String {
    if claim.is_empty() {
        String::new()
    } else {
        format!("{claim}\n")
    }
}
