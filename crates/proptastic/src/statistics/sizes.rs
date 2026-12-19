//! How big a run's sized values came out (decision 100): a list's, set's or map's elements, a byte
//! string's bytes, a string's characters. A draw that is itself sized is a row named by the draw,
//! `the value`; sized values inside one, at any depth, a row each kind, `strings in the value`.
//! Each row is the 50th, 90th and 99th percentiles of every such value the counted tries drew, by
//! nearest rank, in the order of the draws, each draw's own row first, so two runs compare line for
//! line:
//!
//! ```text
//!   sizes                        p50   p90   p99
//!   value 1 of 2                   5    15    30
//!   strings in value 1 of 2        6    16    33
//! ```

use std::collections::BTreeMap;

use proptastic_files::events;

use super::padded;
use crate::explain::named;
use crate::shares::grouped;

/// The kinds of sized value, as a row names those inside a draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    List,
    Set,
    Map,
    Bytes,
    String,
}

impl Kind {
    /// The kind in the plural, as a row names those inside a draw: `strings in the value`.
    fn plural(self) -> &'static str {
        match self {
            Kind::List => "lists",
            Kind::Set => "sets",
            Kind::Map => "maps",
            Kind::Bytes => "byte strings",
            Kind::String => "strings",
        }
    }
}

/// One value's size: in which of the property's draws, whether it was the draw itself, its kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Drawn {
    draw: usize,
    itself: bool,
    kind: Kind,
    size: usize,
}

/// The sizes one try draws, as its domains draw them: which draw is drawing now, and how many sized
/// values the one drawing now is inside.
#[derive(Debug, Default)]
pub(crate) struct Drawing {
    /// Whether the parts of the tuple drawn next are the property's draws, one each.
    parts_are_draws: bool,
    draw: usize,
    inside: usize,
    drawn: Vec<Drawn>,
}

impl Drawing {
    /// Says the domain drawn next is a tuple of the property's draws, so each part is named apart.
    pub(crate) fn several(&mut self, several: bool) {
        self.parts_are_draws = several;
    }

    /// Whether this tuple's parts are the property's draws: true once, for the first tuple drawn
    /// after [`several`](Self::several) said so.
    pub(crate) fn parts_are_draws(&mut self) -> bool {
        std::mem::take(&mut self.parts_are_draws)
    }

    /// Says the property's draw at `place` draws next, so its sizes are counted under it.
    pub(crate) fn drawing(&mut self, place: usize) {
        self.draw = place;
        self.inside = 0;
    }

    /// Starts a sized value: the depth it's at, for [`sized`](Self::sized) once its size is known.
    pub(crate) fn sizing(&mut self) -> usize {
        let depth = self.inside;
        self.inside += 1;
        depth
    }

    /// Says a sized value of `kind` that [`sizing`](Self::sizing) started at `depth` has `size`
    /// elements.
    pub(crate) fn sized(&mut self, depth: usize, kind: Kind, size: usize) {
        self.inside = depth;
        self.drawn.push(Drawn {
            draw: self.draw,
            itself: depth == 0,
            kind,
            size,
        });
    }

    /// The sizes drawn so far.
    pub(crate) fn drawn(&self) -> &[Drawn] {
        &self.drawn
    }
}

/// Where a row's sizes come from: a draw itself, or a kind of value inside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Key {
    draw: usize,
    inside: Option<Kind>,
}

/// The 50th, 90th and 99th percentiles a row says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Percentiles {
    pub p50: u64,
    pub p90: u64,
    pub p99: u64,
}

/// The sizes a run's counted tries drew: each row's count of values of each size, the rows in the
/// order first drawn, and how many draws the property has, which names them.
#[derive(Debug, Default)]
pub(crate) struct Sizes {
    counts: Vec<(Key, BTreeMap<usize, u64>)>,
    draws: usize,
    /// Each draw's name, where it has one.
    names: Vec<Option<String>>,
}

impl Sizes {
    /// Counts the sizes a try that the run counts drew, from a property of `draws` draws.
    pub(crate) fn add(&mut self, drawn: &[Drawn], draws: usize) {
        self.draws = draws;
        for value in drawn {
            let key = Key {
                draw: value.draw,
                inside: (!value.itself).then_some(value.kind),
            };
            let row = match self.counts.iter().position(|(counted, _)| *counted == key) {
                Some(row) => row,
                None => {
                    self.counts.push((key, BTreeMap::new()));
                    self.counts.len() - 1
                }
            };
            *self.counts[row].1.entry(value.size).or_default() += 1;
        }
    }

    /// With the draws' names, which name their rows.
    pub(crate) fn named(&mut self, names: Vec<Option<String>>) {
        self.names = names;
    }

    /// Whether no sized value was drawn.
    pub(crate) fn is_empty(&self) -> bool {
        self.counts.is_empty()
    }

    /// Each row by its label, by draw, each draw's own row first, then the kinds inside it as they
    /// first came.
    pub(crate) fn rows(&self) -> Vec<(String, Percentiles)> {
        let mut in_order: Vec<_> = self.counts.iter().collect();
        in_order.sort_by_key(|(key, _)| (key.draw, key.inside.is_some()));
        in_order
            .into_iter()
            .map(|(key, row)| (self.label(key), percentiles(row)))
            .collect()
    }

    /// A row's label: its draw's name, `amount`, `value 2 of 3` or `the value`, after the kind inside
    /// it, if any.
    fn label(&self, key: &Key) -> String {
        let draw = named(&[key.draw], &self.names, self.draws).concat();
        match key.inside {
            Some(kind) => format!("{} in {draw}", kind.plural()),
            None => draw,
        }
    }

    /// The table, each line indented two spaces: each row and its percentiles.
    pub(crate) fn table(&self) -> String {
        let rows = self.rows();
        let longest = rows.iter().map(|(label, _)| super::width(label)).max();
        let column = longest.unwrap_or(0).max("sizes".len()) + 4;
        let mut out = format!("  {}  p50   p90   p99", padded("sizes", column));
        for (label, said) in &rows {
            let [p50, p90, p99] = [said.p50, said.p90, said.p99].map(|p| grouped(&p.to_string()));
            out.push_str(&format!(
                "\n  {}{p50:>5} {p90:>5} {p99:>5}",
                padded(label, column)
            ));
        }
        out
    }

    /// The rows as an event records them, under `sizes`: none when nothing sized was drawn.
    pub(crate) fn recorded(&self) -> Option<BTreeMap<String, events::Sizes>> {
        if self.is_empty() {
            return None;
        }
        let rows = self.rows().into_iter().map(|(label, said)| {
            let sizes = events::Sizes {
                p50: said.p50,
                p90: said.p90,
                p99: said.p99,
            };
            (label, sizes)
        });
        Some(rows.collect())
    }
}

/// A row's 50th, 90th and 99th percentiles.
fn percentiles(row: &BTreeMap<usize, u64>) -> Percentiles {
    Percentiles {
        p50: at(row, 50),
        p90: at(row, 90),
        p99: at(row, 99),
    }
}

/// The `percent`th percentile of `row`, by nearest rank: the least size with that share of the
/// values at or below it.
fn at(row: &BTreeMap<usize, u64>, percent: u64) -> u64 {
    let all: u64 = row.values().sum();
    let rank = (all * percent).div_ceil(100).max(1);
    let mut seen = 0;
    let reached = row.iter().find(|(_, count)| {
        seen += **count;
        seen >= rank
    });
    reached.map_or(0, |(size, _)| *size as u64)
}

#[cfg(test)]
mod tests;
