//! How a shrunk counterexample's draws relate (decision 193): a later draw of the same type as an
//! earlier one, equal to it, one more or one less, or its negation, said by it on the
//! counterexample line, `a = 7, b = a`, where the failure holds whatever the earlier draw is so
//! long as the later one follows it. The earlier draw is drawn afresh `PROPTASTIC_REDRAWS` times,
//! the later one made to follow it and the rest held as shrinking left them; the relation is said
//! when every counted try fails as the same bug, and at least half are counted.

use proptastic_files::choices::{Choice, Choices};

use super::parts::drawn;
use super::{Checked, enough, seed_at};
use crate::Source;
use crate::attempt::{Outcome, caught};
use crate::bug::Bug;
use crate::checker::Checker;
use crate::form::Form;
use crate::report::Showing;
use crate::run::tried;
use crate::source::{Hole, SplitMix64, mixed};
use crate::spans::{Label, Spans};

/// Mixed into the run's seed for the streams an earlier draw is drawn afresh from.
const RELATIONS: u64 = 0x7265_6C61_7465_7300;

/// The most relations checked in one failure, so a property of many draws of one type costs at
/// most this many relations' redraws.
pub(crate) const MOST_RELATIONS: usize = 4;

/// How far a later draw's last choice is moved from the earlier draw's to make it follow: a
/// number one more, one less or negated is a choice or a few from it.
const NUDGES: [i128; 9] = [0, 1, -1, 2, -2, 3, -3, 4, -4];

/// How a later draw follows an earlier one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Relation {
    /// `b = a`
    Same,
    /// `b = a + 1`
    Next,
    /// `b = a - 1`
    Previous,
    /// `b = -a`
    Negated,
}

impl Relation {
    /// The relation the draw shown `later` holds to the one shown `earlier`, each as an event
    /// writes it, whole numbers in decimal when `whole`; none if it holds none of them.
    pub(crate) fn between(earlier: &str, later: &str, whole: bool) -> Option<Self> {
        if earlier == later {
            return Some(Self::Same);
        }
        if !whole {
            return None;
        }
        [Self::Next, Self::Previous, Self::Negated]
            .into_iter()
            .find(|relation| relation.applied(earlier).as_deref() == Some(later))
    }

    /// What a draw that follows one shown `earlier` this way is shown as; none where no number
    /// of the type is, or the relation says nothing new, as `-0` is `0`.
    pub(crate) fn applied(self, earlier: &str) -> Option<String> {
        if self == Self::Same {
            return Some(earlier.to_string());
        }
        let number: i128 = earlier.parse().ok()?;
        let followed = match self {
            Self::Next => number.checked_add(1),
            Self::Previous => number.checked_sub(1),
            _ => number.checked_neg().filter(|_| number != 0),
        };
        followed.map(|followed| followed.to_string())
    }

    /// The relation as the counterexample says it, by the earlier draw's `name`: `a + 1`.
    pub(crate) fn said(self, name: &str) -> String {
        match self {
            Self::Same => name.to_string(),
            Self::Next => format!("{name} + 1"),
            Self::Previous => format!("{name} - 1"),
            Self::Negated => format!("-{name}"),
        }
    }
}

/// What the check of relations knows of each draw: its name, its type, its value as an event
/// writes it and as the counterexample shows it, and whether it's to be left as it is, as a draw
/// that didn't matter or whose parts are left out is.
pub(crate) struct Draws<'a> {
    pub names: &'a [Option<String>],
    pub kinds: &'a [&'static str],
    pub raws: &'a [String],
    pub forms: &'a [Form],
    pub kept: Vec<bool>,
}

/// Each draw said by an earlier one, where a relation holds, as the counterexample says it,
/// `a + 1`; none for the others. Only a draw with a name can be said, and only by one with a
/// name, of its type.
pub(crate) async fn related<T>(
    property: &mut Checked<'_, impl Showing<T>, impl Checker<T>>,
    shrunk: &Choices,
    (seed, redraws): (u64, u32),
    draws: &Draws<'_>,
) -> Said {
    let count = draws.raws.len();
    let mut said = Said::new(count);
    let Some(fields) = fields(property.domain, shrunk.choices(), count) else {
        return said;
    };
    let mut checked = 0;
    // Each draw against those before it: none before the first.
    for (later, _) in fields.iter().enumerate() {
        for (earlier, &field) in fields.iter().enumerate().take(later) {
            let Some(relation) = draws.relation(earlier, later) else {
                continue;
            };
            if checked == MOST_RELATIONS {
                return said;
            }
            checked += 1;
            let stream = stream(seed, (earlier, later), count);
            let pair = Pair {
                earlier,
                later,
                relation,
                field,
            };
            if holds(property, shrunk.choices(), &pair, stream, redraws).await {
                said.say(&pair, draws.names);
                break;
            }
        }
    }
    said
}

/// The stream the earlier draw of the pair at `(earlier, later)`, of `count` draws, is drawn
/// afresh from, its own, keyed on the run's `seed`.
fn stream(seed: u64, (earlier, later): (usize, usize), count: usize) -> SplitMix64 {
    SplitMix64(mixed(seed ^ RELATIONS).wrapping_add((earlier * count + later) as u64))
}

/// Each draw said by an earlier one, as the counterexample says it, `a + 1`; none for the others.
// A type of proptastic's, and its code not generic, so std's code for it isn't counted as the
// person's branches where the generic engine is compiled into the crate under test (decision 165).
pub(crate) struct Said(Vec<Option<String>>);

impl Said {
    /// None of `count` draws said by another.
    fn new(count: usize) -> Self {
        Self(vec![None; count])
    }

    /// The later draw of `pair` said by the earlier, by its name in `names`.
    fn say(&mut self, pair: &Pair, names: &[Option<String>]) {
        self.0[pair.later] = names[pair.earlier]
            .as_deref()
            .map(|name| pair.relation.said(name));
    }

    /// `general` with each draw said here said so.
    pub(crate) fn into_general(self, general: &mut [Option<Form>]) {
        for (draw, said) in self.0.into_iter().enumerate() {
            if let Some(said) = said {
                general[draw] = Some(Form::text(said));
            }
        }
    }
}

impl Draws<'_> {
    /// The relation the draw at `later` holds to the one at `earlier`, if both have names, share
    /// a type, and neither is kept as it is.
    fn relation(&self, earlier: usize, later: usize) -> Option<Relation> {
        // A property whose draws have no names has none at all, and one whose forms can't be
        // told apart has nothing to say of them, so keeps them all.
        let named = |place: usize| matches!(self.names.get(place), Some(Some(_)));
        let open = |place: usize| !self.kept.get(place).copied().unwrap_or(true) && named(place);
        let kinds = (self.kinds.get(earlier), self.kinds.get(later));
        let same_kind = matches!(kinds, (Some(one), Some(two)) if one == two);
        if !(open(earlier) && open(later) && same_kind) {
            return None;
        }
        let whole = self.forms[earlier].is_whole() && self.forms[later].is_whole();
        Relation::between(&self.raws[earlier], &self.raws[later], whole)
    }
}

/// The property's draws' spans, a field of one record each, as a try draws `choices`; none for
/// fewer than two draws, `count`, which no relation is between.
fn fields<T>(domain: &impl Showing<T>, choices: &[Choice], count: usize) -> Option<Vec<Field>> {
    if count < 2 {
        return None;
    }
    let (_, spans) = drawn(domain, choices)?;
    Field::all(&spans)
}

/// The fields of the record the property's draws are, in order.
fn draw_fields(spans: &Spans) -> Option<Vec<usize>> {
    let record = *spans.inside(Some(0), &[Label::Record]).first()?;
    Some(spans.inside(Some(record), &[Label::Field]))
}

/// Where a draw's choices are, and how deep its span is.
#[derive(Debug, Clone, Copy)]
struct Field {
    from: usize,
    to: usize,
    depth: usize,
}

impl Field {
    /// Each of the property's draws in `spans`, in order.
    fn all(spans: &Spans) -> Option<Vec<Self>> {
        let fields = draw_fields(spans)?;
        Some(
            fields
                .into_iter()
                .map(|span| Self {
                    from: spans.from(span),
                    to: spans.to(span),
                    depth: spans.depth(span),
                })
                .collect(),
        )
    }
}

/// A relation to check: the later draw following the earlier one, whose field is drawn afresh.
struct Pair {
    earlier: usize,
    later: usize,
    relation: Relation,
    field: Field,
}

/// Whether the property fails as its bug every counted time the earlier draw of `pair` is drawn as
/// its simplest value, then afresh `redraws` times, and the later one follows it, at least half of
/// `redraws` counted. A try
/// whose later draw can't be made to follow, or that a filter or an assumption rejects, isn't
/// counted.
async fn holds<T>(
    property: &mut Checked<'_, impl Showing<T>, impl Checker<T>>,
    shrunk: &[Choice],
    pair: &Pair,
    mut stream: SplitMix64,
    redraws: u32,
) -> bool {
    let mut counted = 0;
    // The earlier draw's simplest value first, then fresh ones.
    for at in 0..redraws.saturating_add(1) {
        let seed = seed_at(at, &mut stream);
        let Some(candidate) = following(property.domain, shrunk, pair, seed) else {
            continue;
        };
        let mut source = Source::replay(&Choices::from(candidate));
        match tried(&mut source, property.domain, property.check).await {
            Outcome::Discarded(_) => {}
            Outcome::Failed(failure) if Bug::of(&failure).same(&property.bug) => counted += 1,
            _ => return false,
        }
    }
    enough(counted, redraws)
}

/// The choices of `shrunk` with `pair`'s earlier draw drawn afresh from `seed`, or as its simplest
/// value where there's none, and its later one
/// made to follow it: a copy of the earlier draw's new choices, its last moved by a few, the first
/// that draws the value the relation asks; none if none does.
fn following<T>(
    domain: &impl Showing<T>,
    shrunk: &[Choice],
    pair: &Pair,
    seed: Option<u64>,
) -> Option<Vec<Choice>> {
    let Field { from, to, depth } = pair.field;
    let hole = Hole {
        from,
        to,
        label: Label::Field,
        depth,
        seed,
    };
    let mut source = Source::holed(shrunk, vec![hole]);
    let value = caught(|| source.draw_for_check_in(Label::Draw, domain)).ok()?;
    let want = Raws(domain.showing(&value).raws().to_vec()).wanted(pair);
    let drawn = source.drawn();
    let (want, places) = want.zip(Places::of(&drawn.spans, pair))?;
    let fresh = &drawn.choices[places.earlier.clone()];
    NUDGES.iter().find_map(|&nudge| {
        let copy = nudged(fresh, nudge)?;
        let candidate = [
            &drawn.choices[..places.later.start],
            &copy,
            &drawn.choices[places.later.end..],
        ]
        .concat();
        raws(domain, &candidate)?
            .follows(pair, &want)
            .then_some(candidate)
    })
}

/// Where the two draws of a pair are in a try's choices.
struct Places {
    earlier: std::ops::Range<usize>,
    later: std::ops::Range<usize>,
}

impl Places {
    /// The places of `pair`'s draws, as `spans` hold them; none if either isn't there.
    fn of(spans: &Spans, pair: &Pair) -> Option<Self> {
        let fields = draw_fields(spans)?;
        let span = |place: usize| {
            let field = *fields.get(place)?;
            Some(spans.from(field)..spans.to(field))
        };
        Some(Self {
            earlier: span(pair.earlier)?,
            later: span(pair.later)?,
        })
    }
}

/// What a later draw follows: the earlier one as a try drew it, and what the later one is to be.
struct Want {
    earlier: String,
    later: String,
}

/// Each draw as an event writes it.
struct Raws(Vec<String>);

impl Raws {
    /// What `pair`'s later draw is to be, following its earlier as drawn here; none if no value
    /// is.
    fn wanted(&self, pair: &Pair) -> Option<Want> {
        let earlier = self.0.get(pair.earlier)?.clone();
        let later = pair.relation.applied(&earlier)?;
        Some(Want { earlier, later })
    }

    /// Whether these draws are what `want` says, for `pair`.
    fn follows(&self, pair: &Pair, want: &Want) -> bool {
        self.0.get(pair.later) == Some(&want.later)
            && self.0.get(pair.earlier) == Some(&want.earlier)
    }
}

/// `choices` with the last moved by `nudge`, if it stays within its bound.
fn nudged(choices: &[Choice], nudge: i128) -> Option<Vec<Choice>> {
    let mut copy = choices.to_vec();
    let last = copy.last_mut()?;
    let moved = u64::try_from(i128::from(last.value) + nudge).ok()?;
    last.value = Some(moved).filter(|&moved| moved <= last.bound)?;
    Some(copy)
}

/// Each draw as an event writes it, from the value `choices` draw; none if they don't draw.
fn raws<T>(domain: &impl Showing<T>, choices: &[Choice]) -> Option<Raws> {
    let value = caught(|| Source::replay(&Choices::from(choices.to_vec())).draw(domain)).ok()?;
    Some(Raws(domain.showing(&value).raws().to_vec()))
}

#[cfg(test)]
mod tests;
