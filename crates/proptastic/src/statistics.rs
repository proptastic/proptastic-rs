//! What `classify` and `require` count (decisions 23 and 45): each try the run counts, a corpus
//! entry's or a random one that wasn't discarded, under each label it marked, in the order the
//! property first used them, so two runs compare line for line. Printed under a failure, or on a
//! pass with `PROPTASTIC_STATISTICS` on, never on a pass otherwise, as aligned bars:
//!
//! ```text
//!   classify    tries
//!   empty           6    6.0%  █▎
//!   1 to 9         71   71.0%  ██████████████▎
//! ```

use std::cell::RefCell;
use std::collections::BTreeMap;

use crate::checker::Scope;
use crate::shares::{grouped, one_place};

pub(crate) mod sizes;

/// The most cells a bar takes, at 100%.
const CELLS: f64 = 20.0;

/// A bar's last cell, in eighths: none, then one to seven.
const EIGHTHS: [&str; 8] = ["", "▏", "▎", "▍", "▌", "▋", "▊", "▉"];

/// The labels a try marked, each with whether it held, in the order first marked.
pub(crate) type Held = Vec<(String, bool)>;

/// What the try that's running marks, and the shares `require` has asked of the run so far.
struct Counting {
    held: Held,
    required: Vec<(String, f64)>,
}

thread_local! {
    /// What the try running on this thread counts, if one the run counts is running.
    static COUNTING: RefCell<Option<Counting>> = const { RefCell::new(None) };
}

/// What one try marks while it runs, swapped into the thread for the try: none outside it.
pub(crate) struct Marking(Option<Counting>);

impl Scope for Marking {
    fn swap(&mut self) {
        COUNTING.with(|counting| std::mem::swap(&mut *counting.borrow_mut(), &mut self.0));
    }
}

/// Counts this try under `label` if `condition` holds: a failure prints the shares under it, and a
/// passing run prints them with `PROPTASTIC_STATISTICS=on`. Outside a property's try it does
/// nothing.
///
/// # Examples
///
/// ```
/// use proptastic::{classify, for_all, lists};
///
/// for_all(lists(0..=9_u8)).id("sorting_keeps_the_size").check(|list| {
///     classify(list.is_empty(), "empty");
///     classify(list.len() > 5, "long");
///     let mut sorted = list.clone();
///     sorted.sort();
///     assert_eq!(sorted.len(), list.len());
/// });
/// ```
pub fn classify(condition: bool, label: &str) {
    COUNTING.with(|counting| {
        if let Some(counting) = counting.borrow_mut().as_mut() {
            mark(&mut counting.held, label, condition);
        }
    });
}

/// Counts this try under `label` if `condition` holds, as [`classify`] does, and asks that at least
/// `percent` of the tries hold it: `require(10, basket.len() >= 20, "a full basket")`. The run
/// draws more tries while it can't tell, up to 64 times as many; fails, with no counterexample,
/// once the label is surely rarer; and says the coverage is incomplete when it still can't tell.
///
/// `percent` is above 0 and at most 100, and one label asks for one share.
///
/// # Panics
///
/// When `percent` isn't above 0 and at most 100.
///
/// # Examples
///
/// ```
/// use proptastic::{for_all, lists, require};
///
/// for_all(lists(0..=9_u8))
///     .id("a_sorted_list_starts_with_its_least")
///     .check(|list| {
///         require(10, list.len() >= 2, "two or more");
///         let mut sorted = list.clone();
///         sorted.sort();
///         assert_eq!(sorted.first(), list.iter().min());
///     });
/// ```
#[track_caller]
pub fn require(percent: impl Into<f64>, condition: bool, label: &str) {
    let percent = percent.into();
    if !(percent > 0.0 && percent <= 100.0) {
        panic!("proptastic: require(…) needs a percent above 0 and at most 100, not {percent}");
    }
    let asked_before = COUNTING.with(|counting| {
        let mut counting = counting.borrow_mut();
        let counting = counting.as_mut()?;
        mark(&mut counting.held, label, condition);
        let before = counting.required.iter().find(|(asked, _)| asked == label);
        match before {
            Some((_, before)) => (*before != percent).then_some(*before),
            None => {
                counting.required.push((label.to_string(), percent));
                None
            }
        }
    });
    if let Some(before) = asked_before {
        panic!(
            "proptastic: require(…) asked for \"{label}\" at {before}% and at {percent}%: one \
             share for each label"
        );
    }
}

/// What `of` gives, the labels it marks not this try's.
pub(crate) fn unmarked<T>(of: impl FnOnce() -> T) -> T {
    let mut none = Marking(None);
    none.swap();
    let given = of();
    none.swap();
    given
}

/// Whether the try running on this thread has marked a label.
pub(crate) fn marked() -> bool {
    COUNTING.with(|counting| {
        let counting = counting.borrow();
        counting
            .as_ref()
            .is_some_and(|counting| !counting.held.is_empty())
    })
}

/// `label` marked in `held`, held if it held at any mark this try.
fn mark(held: &mut Held, label: &str, condition: bool) {
    match held.iter_mut().find(|(marked, _)| marked == label) {
        Some((_, was)) => *was |= condition,
        None => held.push((label.to_string(), condition)),
    }
}

/// What a run's counted tries marked: each label and how many tries it held on, in the order the
/// property first used them; and the share `require` asked of each label, in the order asked.
#[derive(Debug, Default, Clone, PartialEq)]
pub(crate) struct Labels {
    counts: Vec<(String, u64)>,
    pub required: Vec<(String, f64)>,
}

impl Labels {
    /// What the next try `classify` and `require` count marks, as it runs: a [`Scope`] the run
    /// enters around the try, carrying the shares asked so far.
    pub(crate) fn marking(&mut self) -> Marking {
        Marking(Some(Counting {
            held: Vec::new(),
            required: std::mem::take(&mut self.required),
        }))
    }

    /// The labels `marking`'s try marked, which [`Labels::add`] counts once the run knows the try
    /// counts; the shares it asked are kept for the next.
    pub(crate) fn marked(&mut self, marking: Marking) -> Held {
        let Counting { held, required } = marking.0.unwrap_or(Counting {
            held: Vec::new(),
            required: Vec::new(),
        });
        self.required = required;
        held
    }

    /// Counts a try that marked `held`: each label it held one more, and each it marked but didn't
    /// hold listed.
    pub(crate) fn add(&mut self, held: Held) {
        for (label, was) in held {
            let more = u64::from(was);
            match self
                .counts
                .iter_mut()
                .find(|(counted, _)| *counted == label)
            {
                Some((_, count)) => *count += more,
                None => self.counts.push((label, more)),
            }
        }
    }

    /// How many counted tries held `label`.
    pub(crate) fn count(&self, label: &str) -> u64 {
        self.counts
            .iter()
            .find(|(counted, _)| counted == label)
            .map_or(0, |(_, count)| *count)
    }

    /// Whether no try marked any label.
    pub(crate) fn is_empty(&self) -> bool {
        self.counts.is_empty()
    }

    /// The counts as an event records them, under `statistics`.
    pub(crate) fn recorded(&self) -> BTreeMap<String, u64> {
        self.counts.iter().cloned().collect()
    }

    /// The table, each line indented two spaces, each share of `tries`, at least 1.
    pub(crate) fn table(&self, tries: u64) -> String {
        let tries = tries.max(1);
        let longest = self.counts.iter().map(|(label, _)| width(label)).max();
        let column = longest.unwrap_or(0).max("classify".len()) + 4;
        let mut out = format!("  {}tries", padded("classify", column));
        for (label, count) in &self.counts {
            let share = 100.0 * *count as f64 / tries as f64;
            let line = format!(
                "{:>5} {:>6}%  {}",
                grouped(&count.to_string()),
                one_place(share),
                bar(share)
            );
            out.push_str(&format!("\n  {}{}", padded(label, column), line.trim_end()));
        }
        out
    }
}

/// The header a pass's table goes under: `money_is_conserved passed 100 tries · 4 discarded`.
pub(crate) fn passed(name: &str, tries: u64, discarded: u64) -> String {
    let word = if tries == 1 { "try" } else { "tries" };
    let discarded = if discarded == 0 {
        String::new()
    } else {
        format!(" · {} discarded", grouped(&discarded.to_string()))
    };
    format!(
        "{name} passed {} {word}{discarded}",
        grouped(&tries.to_string())
    )
}

/// A share as a bar of up to 20 cells, to the nearest eighth of one.
fn bar(share: f64) -> String {
    let eighths = (share / 100.0 * CELLS * 8.0 + 0.5).floor() as usize;
    format!("{}{}", "█".repeat(eighths / 8), EIGHTHS[eighths % 8])
}

/// How wide `text` is, as Java counts a string's length: in UTF-16 units.
fn width(text: &str) -> usize {
    text.encode_utf16().count()
}

/// `text`, then spaces to `column`, at least one.
fn padded(text: &str, column: usize) -> String {
    let pad = column.saturating_sub(width(text)).max(1);
    format!("{text}{}", " ".repeat(pad))
}

#[cfg(test)]
mod tests;
