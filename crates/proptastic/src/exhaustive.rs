//! Every value a small domain draws, for `.exhaustively()` (decision 47): each runs once, in place
//! of random tries, so a pass has checked them all. The values are found by counting through the
//! choices that draw them, each choice's bound found as it's drawn: all 0 first, the simplest, then
//! the last choice below its bound raised by 1 and the ones after it dropped, as an odometer
//! turns, until every choice is at its bound. Each sequence draws one value, as the Java edition's
//! `Exhaustive` counts them.

use proptastic_files::choices::{Choice, Choices};

use crate::attempt::caught;
use crate::run::grouped;
use crate::{Domain, Source};

/// The most values `.exhaustively()` runs.
pub(crate) const MOST: usize = 100_000;

/// The most choices one of a small domain's draws takes. A domain whose values go on growing, a
/// set that a repeated element leaves the same size, has sequences each longer than the last, so
/// counting n of them reads about n² choices. Past this, the domain isn't small, whatever its
/// count.
const LONGEST: usize = 1_000;

/// Each choice sequence `domain` draws from, simplest first, if there are at most `most` and none
/// takes more than [`LONGEST`] choices; else none. A draw that a filter or an assumption rejects,
/// or that panics, is still a sequence, so a domain that filters most of what it draws isn't small.
pub(crate) fn every<T>(domain: &impl Domain<T>, most: usize) -> Option<Vec<Choices>> {
    let mut found = Vec::new();
    let mut prefix = Vec::new();
    loop {
        let mut source = Source::replay(&Choices::from(prefix));
        let _ = caught(|| source.draw(domain));
        let drawn = source.choices();
        if drawn.len() > LONGEST || at_least(found.len() + 1, drawn.choices()) > most as u64 {
            return None;
        }
        let next = next(drawn.choices());
        found.push(drawn);
        match next {
            None => return Some(found),
            Some(next) => prefix = next,
        }
    }
}

/// The fewest sequences there can be, `found` of them so far, `drawn` the last: each choice still
/// takes the values up to its bound in turn, each at least one sequence of its own, so a domain
/// with too many is told by its first few draws, not after counting them.
fn at_least(found: usize, drawn: &[Choice]) -> u64 {
    drawn.iter().fold(found as u64, |least, choice| {
        least.saturating_add(choice.bound - choice.value)
    })
}

/// The sequence after `drawn`: its last choice below its bound raised by 1, those after it
/// dropped, each read back under whatever bound it's drawn under then; none after the last.
pub(crate) fn next(drawn: &[Choice]) -> Option<Vec<Choice>> {
    let at = drawn
        .iter()
        .rposition(|choice| choice.value < choice.bound)?;
    let mut next: Vec<Choice> = drawn[..=at].to_vec();
    next[at].value += 1;
    Some(next)
}

/// `sides_agree passed all 24 ways it draws · 2 discarded`: what a pass of every value checked,
/// the discarded ones those a filter or an assumption rejected. It counts ways, as the hint does,
/// since two can draw one value (decision 198).
pub(crate) fn passed(property: &str, ran: u64, discarded: u64) -> String {
    let discarded = if discarded == 0 {
        String::new()
    } else {
        format!(" · {} discarded", grouped(discarded))
    };
    let ways = if ran == 1 {
        "the 1 way it draws".to_owned()
    } else {
        format!("all {} ways it draws", grouped(ran))
    };
    format!("{property} passed {ways}{discarded}")
}

/// `fee_test passed 100 tries · this draws 40 ways: .exhaustively() checks them all`: the hint a
/// random pass gives when its draws have no more ways to go than it tried. A way is a sequence of
/// choices, one try of `.exhaustively()`, and two can draw one value, so it never says values
/// (decision 196).
pub(crate) fn hint(property: &str, tried: u64, ways: u64) -> String {
    format!(
        "{property} passed {} · this draws {}: .exhaustively() checks them all",
        crate::run::counted(tried, "try", "tries"),
        crate::run::counted(ways, "way", "ways"),
    )
}

#[cfg(test)]
mod tests;
