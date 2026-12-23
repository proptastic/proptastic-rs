//! Where each draw starts and ends in a try's choices, nested as the draws were, as Java keeps them: a
//! list's span holds its elements' spans, a tuple's its fields'. So the shrinker can work on a
//! whole element wherever its choices are, not only on runs of choices it guesses at.
//!
//! Only a replay the shrinker asks for keeps spans, so a random try draws as fast as without them,
//! and no file keeps them: a replay works them out again from the draws that read the choices.

/// What a span holds: one kind of draw, named as Java's spans name it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Label {
    /// The property's draw: every value its check is handed.
    Draw,
    /// A list, from its first choice to the flag that ends it.
    List,
    /// A set, as a list.
    Set,
    /// A map, as a list of entries.
    Map,
    /// A string, as a list of characters.
    String,
    /// A byte string, as a list of bytes, or one of its edges.
    Bytes,
    /// One element of a list, a set, a string or a byte string: its flag, if any, and its value.
    Element,
    /// One entry of a map: its flag, if any, its key and its value.
    Entry,
    /// A value made from several draws, a tuple: its fields.
    Record,
    /// One field of a record.
    Field,
    /// A pick of `one_of` and its value.
    Variant,
    /// An optional value: its flag and the value, if any.
    Optional,
    /// A stateful test's steps, from the first flag to the one that ends them.
    Steps,
    /// One step: its flag, its pick and its arguments.
    Step,
    /// A step's arguments.
    Argument,
    /// A filter: every value it drew.
    Filter,
    /// One value a filter drew, kept or not.
    Attempt,
    /// A recursive value, or a branch of one: all it draws, its own branches among it.
    Branch,
}

impl Label {
    /// The label as the span text writes it: `element`.
    #[cfg(test)]
    fn word(self) -> &'static str {
        match self {
            Label::Draw => "draw",
            Label::List => "list",
            Label::Set => "set",
            Label::Map => "map",
            Label::String => "string",
            Label::Bytes => "bytes",
            Label::Element => "element",
            Label::Entry => "entry",
            Label::Record => "record",
            Label::Field => "field",
            Label::Variant => "variant",
            Label::Optional => "optional",
            Label::Steps => "steps",
            Label::Step => "step",
            Label::Argument => "argument",
            Label::Filter => "filter",
            Label::Attempt => "attempt",
            Label::Branch => "branch",
        }
    }
}

/// One span: its label, its first choice, the place past its last (none while it's open), and
/// the span it's inside.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Span {
    label: Label,
    from: usize,
    to: Option<usize>,
    parent: Option<usize>,
}

/// The spans of a try's draws, in the order they opened, so a span comes before every span inside
/// it. One a draw left open ends past the last choice drawn.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Spans {
    spans: Vec<Span>,
    end: usize,
}

impl Spans {
    pub(crate) fn len(&self) -> usize {
        self.spans.len()
    }

    /// The place of the span's first choice.
    pub(crate) fn from(&self, span: usize) -> usize {
        self.spans[span].from
    }

    /// The place just past the span's last choice: [`from`](Self::from) when it holds none.
    pub(crate) fn to(&self, span: usize) -> usize {
        self.spans[span].to.unwrap_or(self.end)
    }

    /// How many choices the span holds.
    pub(crate) fn length(&self, span: usize) -> usize {
        self.to(span) - self.from(span)
    }

    /// The span `span` was drawn straight inside, none if it's outside any.
    pub(crate) fn parent(&self, span: usize) -> Option<usize> {
        self.spans[span].parent
    }

    /// What kind of draw the span is.
    pub(crate) fn label(&self, span: usize) -> Label {
        self.spans[span].label
    }

    /// The spans labelled one of `kinds` drawn straight inside `parent`, or outside any span where
    /// it's none, in the order drawn.
    pub(crate) fn inside(&self, parent: Option<usize>, kinds: &[Label]) -> Vec<usize> {
        (parent.map_or(0, |parent| parent + 1)..self.len())
            .filter(|&span| self.spans[span].parent == parent)
            .filter(|&span| kinds.contains(&self.label(span)))
            .collect()
    }

    /// Whether `span` is `outer` or inside it.
    pub(crate) fn holds(&self, outer: usize, span: usize) -> bool {
        std::iter::successors(Some(span), |&inner| self.parent(inner)).any(|each| each == outer)
    }

    /// How many spans `span` is inside.
    pub(crate) fn depth(&self, span: usize) -> usize {
        std::iter::successors(self.parent(span), |&outer| self.parent(outer)).count()
    }

    /// The innermost span labelled one of `kinds` that holds the choice at `at`.
    pub(crate) fn innermost(&self, at: usize, kinds: &[Label]) -> Option<usize> {
        (0..self.len()).rev().find(|&span| {
            self.from(span) <= at && at < self.to(span) && kinds.contains(&self.spans[span].label)
        })
    }

    /// As Java writes a span tree: each span its label and `[from,to)`, the spans inside
    /// it in braces, siblings apart by one space: `draw[0,5){list[0,5){element[0,2)}}`.
    #[cfg(test)]
    pub(crate) fn text(&self) -> String {
        let mut out = String::new();
        let mut span = 0;
        while span < self.len() {
            if !out.is_empty() {
                out.push(' ');
            }
            span = self.write(&mut out, span);
        }
        out
    }

    /// Writes `span` and the spans inside it, which follow it: the place past them.
    #[cfg(test)]
    fn write(&self, out: &mut String, span: usize) -> usize {
        let label = self.spans[span].label.word();
        out.push_str(&format!("{label}[{},{})", self.from(span), self.to(span)));
        let mut inner = span + 1;
        let inside = |inner: usize| inner < self.len() && self.spans[inner].parent == Some(span);
        while inside(inner) {
            out.push(if inner == span + 1 { '{' } else { ' ' });
            inner = self.write(out, inner);
        }
        if inner > span + 1 {
            out.push('}');
        }
        inner
    }
}

/// The spans a replay records as its draws open and close them.
#[derive(Debug, Default)]
pub(crate) struct Recorder {
    spans: Vec<Span>,
    innermost: Option<usize>,
}

impl Recorder {
    /// Opens a span labelled `label` at the choice `from`, inside the span open now.
    pub(crate) fn open(&mut self, label: Label, from: usize) -> usize {
        self.spans.push(Span {
            label,
            from,
            to: None,
            parent: self.innermost,
        });
        self.innermost = Some(self.spans.len() - 1);
        self.spans.len() - 1
    }

    /// Ends `span` at `at`, the place past the last choice drawn, and any span inside it that a
    /// draw cut short left open.
    pub(crate) fn close(&mut self, span: usize, at: usize) {
        while let Some(open) = self.innermost {
            self.spans[open].to = Some(at);
            self.innermost = self.spans[open].parent;
            if open == span {
                break;
            }
        }
    }

    /// How many spans the span opened next would be inside: those open now.
    pub(crate) fn open_depth(&self) -> usize {
        std::iter::successors(self.innermost, |&open| self.spans[open].parent).count()
    }

    /// Whether `span` has ended.
    pub(crate) fn closed(&self, span: usize) -> bool {
        self.spans[span].to.is_some()
    }

    /// The spans so far, each still open ending at `end`.
    pub(crate) fn spans(&self, end: usize) -> Spans {
        Spans {
            spans: self.spans.clone(),
            end,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spans_nest_as_they_opened_and_closed() {
        let mut recorder = Recorder::default();
        let draw = recorder.open(Label::Draw, 0);
        let list = recorder.open(Label::List, 0);
        let first = recorder.open(Label::Element, 0);
        recorder.close(first, 2);
        let second = recorder.open(Label::Element, 2);
        recorder.close(second, 4);
        recorder.close(list, 5);
        recorder.close(draw, 5);
        let spans = recorder.spans(5);
        assert_eq!(
            spans.text(),
            "draw[0,5){list[0,5){element[0,2) element[2,4)}}"
        );
        assert_eq!((spans.len(), spans.from(3), spans.to(3)), (4, 2, 4));
        assert_eq!(spans.length(1), 5);
    }

    #[test]
    fn a_span_closed_closes_those_left_open_inside_it() {
        let mut recorder = Recorder::default();
        let record = recorder.open(Label::Record, 0);
        recorder.open(Label::Field, 1);
        recorder.open(Label::Filter, 2);
        recorder.close(record, 3);
        let after = recorder.open(Label::Optional, 3);
        assert_eq!(after, 3);
        let inner = recorder.open(Label::Element, 3);
        recorder.close(inner, 4);
        // The optional, left open, ends past the last choice.
        assert_eq!(
            recorder.spans(5).text(),
            "record[0,3){field[1,3){filter[2,3)}} optional[3,5){element[3,4)}"
        );
    }

    #[test]
    fn the_innermost_span_of_a_kind_holds_the_choice() {
        let mut recorder = Recorder::default();
        let list = recorder.open(Label::List, 0);
        let element = recorder.open(Label::Element, 0);
        let entry = recorder.open(Label::Entry, 1);
        recorder.close(entry, 3);
        recorder.close(element, 3);
        recorder.close(list, 4);
        let spans = recorder.spans(4);
        let items = [Label::Element, Label::Entry];
        assert_eq!(spans.innermost(0, &items), Some(1));
        assert_eq!(spans.innermost(1, &items), Some(2));
        assert_eq!(spans.innermost(2, &items), Some(2));
        assert_eq!(spans.innermost(3, &items), None);
        assert_eq!(spans.innermost(3, &[Label::List]), Some(0));
        assert_eq!(Spans::default().text(), "");
    }

    #[test]
    fn every_label_has_java_s_word() {
        let words: Vec<&str> = [
            Label::Draw,
            Label::List,
            Label::Set,
            Label::Map,
            Label::String,
            Label::Element,
            Label::Entry,
            Label::Record,
            Label::Field,
            Label::Variant,
            Label::Optional,
            Label::Steps,
            Label::Step,
            Label::Argument,
            Label::Filter,
            Label::Attempt,
        ]
        .into_iter()
        .map(Label::word)
        .collect();
        assert_eq!(
            words.join(" "),
            "draw list set map string element entry record field variant optional steps step argument filter \
             attempt"
        );
    }
}
