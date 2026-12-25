//! [`Form`], a value written out: a literal, or brackets around items that break over lines as
//! rustfmt breaks a call when the value is too wide for its line (decision 15).

use crate::source_form::whole;

/// A value written out, as Rust source for a pin line or as a failure shows it to people: a
/// literal, `50_i64`; brackets around items, `vec![1_i64, 2_i64]`; a struct literal's braces,
/// `Order { held: 0_i64 }`; or a field, `held: 0_i64`.
///
/// Flat when it fits its line. Too wide, it breaks as rustfmt breaks a call: each item on a line
/// of its own, four spaces further in, a comma after each, and the closing bracket on a line of
/// its own; brackets around one item that is itself in brackets stay on the line, as rustfmt keeps
/// `Some(vec![` together. A literal never breaks. It is the same source either way, so a pin line
/// broken over lines still compiles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Form(Node);

#[derive(Debug, Clone, PartialEq, Eq)]
enum Node {
    Text(String),
    /// A whole number as people read it, `u32::MAX`, and as it is, `4294967295`: flat as the one
    /// or the other as it's written, the second while [`crate::source_form::whole::raw`], so a
    /// step drawn before an event is written still reads in decimal in it (decision 188).
    Whole {
        shown: String,
        raw: String,
    },
    /// `open`, the items, `close`; a struct literal's are `spaced` inside its braces when flat.
    Items {
        open: String,
        items: Vec<Form>,
        close: String,
        spaced: bool,
    },
    /// `prefix` then `value`: a field, `held: 0_i64`, or a map's entry, `1: 2`.
    Field {
        prefix: Box<Form>,
        value: Box<Form>,
    },
}

impl Form {
    /// A literal, written as it is: `50_i64`, `"alice".to_string()`, `Side::Buy`.
    pub fn text(text: impl Into<String>) -> Self {
        Self(Node::Text(text.into()))
    }

    /// A whole number, `shown` as people read it and `raw` as it is: see [`Node::Whole`].
    pub(crate) fn whole(shown: String, raw: String) -> Self {
        Self(Node::Whole { shown, raw })
    }

    /// `open`, the items, then `close`: `vec![` and `]`, `Some(` and `)`, `(` and `)`. A tuple of
    /// one closes with `,)`, which keeps its comma flat.
    pub fn call(open: impl Into<String>, items: Vec<Form>, close: impl Into<String>) -> Self {
        Self(Node::Items {
            open: open.into(),
            items,
            close: close.into(),
            spaced: false,
        })
    }

    /// A struct literal: `name {`, the fields, `}`, flat as `Order { held: 0_i64 }`.
    pub fn fields(name: impl Into<String>, fields: Vec<Form>) -> Self {
        Self(Node::Items {
            open: format!("{} {{", name.into()),
            items: fields,
            close: "}".to_string(),
            spaced: true,
        })
    }

    /// `prefix` then `value`: a field, `held: 0_i64`, whose value breaks as it would alone.
    pub fn field(prefix: impl Into<String>, value: Form) -> Self {
        Self(Node::Field {
            prefix: Box::new(Self::text(prefix)),
            value: Box::new(value),
        })
    }

    /// A map's entry, `key: value`, the key written as itself, so a whole number in it is
    /// written as it is while raw, as any other (decision 188).
    pub(crate) fn entry(key: Form, value: Form) -> Self {
        Self(Node::Field {
            prefix: Box::new(key.followed_by(": ")),
            value: Box::new(value),
        })
    }

    /// What opens brackets around items, and the items, each on one line: `deposit(` and
    /// `["\"alice\"", "1"]` for a step as a failure shows it; none for anything else.
    pub(crate) fn called(&self) -> Option<(&str, Vec<String>)> {
        match &self.0 {
            Node::Items { open, items, .. } => Some((open, items.iter().map(Form::flat).collect())),
            Node::Text(_) | Node::Whole { .. } | Node::Field { .. } => None,
        }
    }

    /// This call's items in a call that opens with `open` in its place, `(a, b)` as
    /// `.example(a, b)`; anything else as the one item of that call.
    pub(crate) fn reopened(self, open: &str) -> Self {
        match self.0 {
            Node::Items { items, close, .. } => Self::call(open, items, close),
            node => Self::call(open, vec![Self(node)], ")"),
        }
    }

    /// This, then `suffix` after its last bracket, as a comment follows a call: `open()  //
    /// keeps account1, account2`.
    pub(crate) fn followed_by(self, suffix: &str) -> Self {
        match self.0 {
            Node::Text(text) => Self::text(text + suffix),
            Node::Whole { shown, raw } => Self::whole(shown + suffix, raw + suffix),
            Node::Items {
                open,
                items,
                close,
                spaced,
            } => Self(Node::Items {
                open,
                items,
                close: close + suffix,
                spaced,
            }),
            Node::Field { prefix, value } => Self(Node::Field {
                prefix,
                value: Box::new(value.followed_by(suffix)),
            }),
        }
    }

    /// This tuple, each item after the comment `comment` gives for its place, if any: a pin
    /// line's draws named, `(/* amount */ 100_u32, 1_u8)`. Anything but brackets around items is
    /// returned as it is.
    pub(crate) fn commented(self, comment: impl Fn(usize) -> Option<String>) -> Self {
        match self.0 {
            Node::Items {
                open,
                items,
                close,
                spaced,
            } => {
                let items =
                    items
                        .into_iter()
                        .enumerate()
                        .map(|(place, item)| match comment(place) {
                            Some(comment) => Self::field(comment, item),
                            None => item,
                        });
                Self(Node::Items {
                    open,
                    items: items.collect(),
                    close,
                    spaced,
                })
            }
            node => Self(node),
        }
    }

    /// Whether this is a whole number, a fixed-width integer's.
    pub(crate) fn is_whole(&self) -> bool {
        matches!(self.0, Node::Whole { .. })
    }

    /// Where `other` differs from this: the way, item by item, to the innermost part that holds
    /// every difference, empty when it's the whole; none when they're the same. An item is a
    /// bracketed item, or a field's value, its only item.
    pub(crate) fn differs(&self, other: &Form) -> Option<Vec<usize>> {
        let children = match (&self.0, &other.0) {
            (Node::Text(one), Node::Text(two)) => return (one != two).then(Vec::new),
            (Node::Whole { raw: one, .. }, Node::Whole { raw: two, .. }) => {
                return (one != two).then(Vec::new);
            }
            (
                Node::Field { prefix, value },
                Node::Field {
                    prefix: other,
                    value: two,
                },
            ) => {
                if prefix != other {
                    return Some(Vec::new());
                }
                vec![(value.as_ref(), two.as_ref())]
            }
            // Brackets of the same kind, `vec![` and `]`, around as many items.
            (
                Node::Items {
                    open,
                    close,
                    spaced,
                    items,
                },
                Node::Items {
                    open: other_open,
                    close: other_close,
                    spaced: other_spaced,
                    items: others,
                },
            ) if (open, close, spaced) == (other_open, other_close, other_spaced)
                && items.len() == others.len() =>
            {
                items.iter().zip(others).collect()
            }
            _ => return Some(Vec::new()),
        };
        let mut differing = children
            .into_iter()
            .enumerate()
            .filter_map(|(place, (one, two))| Some((place, one.differs(two)?)));
        let (place, inner) = differing.next()?;
        if differing.next().is_some() {
            return Some(Vec::new());
        }
        Some([vec![place], inner].concat())
    }

    /// The part `way` leads to, item by item, as [`differs`](Self::differs) says a way.
    pub(crate) fn part(&self, way: &[usize]) -> Option<&Form> {
        let Some((&first, rest)) = way.split_first() else {
            return Some(self);
        };
        let inner = match &self.0 {
            Node::Items { items, .. } => items.get(first)?,
            Node::Field { value, .. } if first == 0 => value,
            _ => return None,
        };
        inner.part(rest)
    }

    /// The part at `way` as an item that can be left out: an item in brackets, as it is, or the
    /// field a field's value is in; none for the whole, or anything else.
    pub(crate) fn elidable(&self, way: &[usize]) -> Option<Vec<usize>> {
        let (_, outer) = way.split_last()?;
        self.part(way)?;
        match self.part(outer)?.0 {
            Node::Items { .. } => Some(way.to_vec()),
            Node::Field { .. } => {
                let (_, around) = outer.split_last()?;
                matches!(self.part(around)?.0, Node::Items { .. }).then(|| outer.to_vec())
            }
            Node::Text(_) | Node::Whole { .. } => None,
        }
    }

    /// This with the parts at `ways` left out, as a pattern leaves them out: an item as `_`, and a
    /// struct's fields as one `..` after the rest, `Order { quantity: 11, .. }` (decision 192).
    pub(crate) fn elided(&self, ways: &[Vec<usize>]) -> Form {
        if ways.is_empty() {
            return self.clone();
        }
        let inside = |place: usize| -> Vec<Vec<usize>> {
            ways.iter()
                .filter_map(|way| way.split_first())
                .filter(|(first, rest)| **first == place && !rest.is_empty())
                .map(|(_, rest)| rest.to_vec())
                .collect()
        };
        match &self.0 {
            Node::Items {
                open,
                items,
                close,
                spaced,
            } => {
                let mut kept = Vec::new();
                let mut rest = false;
                for (place, item) in items.iter().enumerate() {
                    let left_out = ways.iter().any(|way| way.as_slice() == [place]);
                    match (left_out, &item.0) {
                        (true, Node::Field { .. }) => rest = true,
                        (true, _) => kept.push(Self::text("_")),
                        (false, _) => kept.push(item.elided(&inside(place))),
                    }
                }
                if rest {
                    kept.push(Self::text(".."));
                }
                Self(Node::Items {
                    open: open.clone(),
                    items: kept,
                    close: close.clone(),
                    spaced: *spaced,
                })
            }
            Node::Field { prefix, value } => Self(Node::Field {
                prefix: prefix.clone(),
                value: Box::new(value.elided(&inside(0))),
            }),
            Node::Text(_) | Node::Whole { .. } => self.clone(),
        }
    }

    /// On one line, however long.
    pub fn flat(&self) -> String {
        match &self.0 {
            Node::Text(text) => text.clone(),
            Node::Whole { shown, raw } => {
                if whole::is_raw() {
                    raw.clone()
                } else {
                    shown.clone()
                }
            }
            Node::Items {
                open,
                items,
                close,
                spaced,
            } => {
                let joined: Vec<String> = items.iter().map(Form::flat).collect();
                if *spaced && !items.is_empty() {
                    format!("{open} {} {close}", joined.join(", "))
                } else {
                    format!("{open}{}{close}", joined.join(", "))
                }
            }
            Node::Field { prefix, value } => format!("{}{}", prefix.flat(), value.flat()),
        }
    }

    /// Written from `column` of a line indented `indent`: flat if it fits in `width`, else broken
    /// as rustfmt breaks it.
    pub(crate) fn render(&self, column: usize, indent: usize, width: usize) -> String {
        let flat = self.flat();
        if column + flat.chars().count() <= width {
            return flat;
        }
        match &self.0 {
            Node::Text(_) | Node::Whole { .. } => flat,
            Node::Field { prefix, value } => {
                let prefix = prefix.flat();
                let column = column + prefix.chars().count();
                format!("{prefix}{}", value.render(column, indent, width))
            }
            Node::Items {
                open, items, close, ..
            } => match items.as_slice() {
                [] | [Form(Node::Text(_) | Node::Whole { .. })] => flat,
                [only @ Form(Node::Items { .. })] => {
                    let column = column + open.chars().count();
                    format!("{open}{}{close}", only.render(column, indent, width))
                }
                _ => broken(open, items, close, indent, width),
            },
        }
    }
}

/// `open`, each item on a line of its own four spaces in from `indent` with a comma after it, then
/// `close` on a line of its own: a tuple of one's `,)` loses its comma, as each item has one.
fn broken(open: &str, items: &[Form], close: &str, indent: usize, width: usize) -> String {
    let inner = indent + 4;
    let pad = " ".repeat(inner);
    let lines: String = items
        .iter()
        .map(|item| format!("\n{pad}{},", item.render(inner, inner, width)))
        .collect();
    let close = close.strip_prefix(',').unwrap_or(close);
    format!("{open}{lines}\n{}{close}", " ".repeat(indent))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn numbers(count: usize) -> Vec<Form> {
        (0..count)
            .map(|n| Form::text(format!("{}_i64", 1_000_000_000_000_u64 + n as u64)))
            .collect()
    }

    fn vec_of(items: Vec<Form>) -> Form {
        Form::call("vec![", items, "]")
    }

    #[test]
    fn a_whole_number_is_written_as_it_is_while_raw_however_long_after_it_was_shown() {
        let most = Form::whole("u32::MAX".into(), "4294967295".into());
        let step = Form::call("add(", vec![most.clone()], ")");
        let kept = most.clone().followed_by("  // most");
        assert_eq!(step.render(0, 0, 4), "add(u32::MAX)");
        assert_eq!(kept.flat(), "u32::MAX  // most");
        assert_eq!(whole::raw(|| step.flat()), "add(4294967295)");
        assert_eq!(whole::raw(|| kept.flat()), "4294967295  // most");
        assert_eq!(step.called(), Some(("add(", vec!["u32::MAX".to_string()])));
        let entry = Form::call("{", vec![Form::entry(most, Form::text("1"))], "}");
        assert_eq!(entry.render(0, 0, 40), "{u32::MAX: 1}");
        assert_eq!(whole::raw(|| entry.flat()), "{4294967295: 1}");
    }

    #[test]
    fn values_differ_where_one_item_does_or_whole_where_their_brackets_do() {
        let one = |text: &str| Form::text(text);
        let list = vec_of(vec![one("1"), one("2")]);
        assert_eq!(
            list.differs(&vec_of(vec![one("1"), one("3")])),
            Some(vec![1])
        );
        assert_eq!(list.differs(&list.clone()), None);
        // Other brackets, or another count of items, differ whole.
        for other in [
            Form::call("vec![", vec![one("1"), one("2")], ")"),
            Form::call("[", vec![one("1"), one("2")], "]"),
            Form::fields("vec!", vec![one("1"), one("2")]),
            vec_of(vec![one("1")]),
        ] {
            assert_eq!(list.differs(&other), Some(Vec::new()), "{}", other.flat());
        }
        // The same brackets, one spaced.
        let order = Form::fields("Order", vec![one("1")]);
        let unspaced = Form::call("Order {", vec![one("1")], "}");
        assert_eq!(order.differs(&unspaced), Some(Vec::new()));
    }

    #[test]
    fn a_value_that_fits_stays_flat() {
        let order = Form::fields("Order", vec![Form::field("held: ", Form::text("0_i64"))]);
        assert_eq!(order.flat(), "Order { held: 0_i64 }");
        assert_eq!(order.render(0, 0, 21), "Order { held: 0_i64 }");
        assert_eq!(Form::fields("Unit", Vec::new()).flat(), "Unit {}");
        assert_eq!(vec_of(Vec::new()).flat(), "vec![]");
        let one = Form::call("(", vec![Form::text("1_i64")], ",)");
        assert_eq!(one.flat(), "(1_i64,)");
    }

    #[test]
    fn too_wide_each_item_takes_a_line_with_a_comma() {
        let numbers = vec_of(numbers(3));
        assert_eq!(
            numbers.render(0, 0, 20),
            "vec![\n    1000000000000_i64,\n    1000000000001_i64,\n    1000000000002_i64,\n]"
        );
        assert_eq!(
            numbers.render(4, 4, 20),
            "vec![\n        1000000000000_i64,\n        1000000000001_i64,\n        \
             1000000000002_i64,\n    ]"
        );
    }

    #[test]
    fn brackets_around_one_bracketed_item_stay_on_its_line() {
        let wrapped = Form::call(
            ".example(",
            vec![Form::call("Some(", vec![vec_of(numbers(2))], ")")],
            ")",
        );
        assert_eq!(
            wrapped.render(0, 0, 30),
            ".example(Some(vec![\n    1000000000000_i64,\n    1000000000001_i64,\n]))"
        );
        let one = Form::call("(", vec![vec_of(numbers(2))], ",)");
        assert_eq!(
            one.render(0, 0, 30),
            "(vec![\n    1000000000000_i64,\n    1000000000001_i64,\n],)"
        );
    }

    #[test]
    fn a_literal_alone_never_breaks() {
        let long = Form::text(format!("\"{}\".to_string()", "a".repeat(40)));
        let some = Form::call("Some(", vec![long.clone()], ")");
        assert_eq!(some.render(0, 0, 20), some.flat());
        assert_eq!(long.render(0, 0, 20), long.flat());
        assert_eq!(vec_of(Vec::new()).render(10, 0, 5), "vec![]");
    }

    #[test]
    fn a_tuple_of_one_broken_loses_its_comma_s_double() {
        let one = Form::call("(", vec![Form::text("1_i64"), Form::text("2_i64")], ",)");
        assert_eq!(one.render(0, 0, 5), "(\n    1_i64,\n    2_i64,\n)");
    }

    #[test]
    fn a_field_breaks_its_value_after_its_name() {
        let order = Form::fields(
            "Order",
            vec![
                Form::field("held: ", vec_of(numbers(2))),
                Form::field("limit: ", Form::text("1_i64")),
            ],
        );
        assert_eq!(
            order.render(0, 0, 30),
            "Order {\n    held: vec![\n        1000000000000_i64,\n        1000000000001_i64,\n    \
             ],\n    limit: 1_i64,\n}"
        );
        let entry = Form::field("held: ", vec_of(numbers(2)));
        assert_eq!(
            entry.render(0, 0, 30),
            "held: vec![\n    1000000000000_i64,\n    1000000000001_i64,\n]"
        );
    }

    #[test]
    fn a_line_s_width_counts_characters_not_bytes() {
        let wide = vec_of(vec![Form::text("\"é\""), Form::text("\"ü\"")]);
        assert_eq!(wide.render(0, 0, 14), "vec![\"é\", \"ü\"]");
        assert_eq!(wide.render(1, 0, 14), "vec![\n    \"é\",\n    \"ü\",\n]");
    }

    #[test]
    fn a_comment_follows_a_form_s_last_bracket() {
        let keeps = "  // keeps account1, account2";
        let call = Form::call("open(", vec![Form::text("1")], ")").followed_by(keeps);
        assert_eq!(call.flat(), "open(1)  // keeps account1, account2");
        let order = Form::fields("Order", vec![Form::field("held: ", Form::text("0"))]);
        assert_eq!(order.followed_by(" // x").flat(), "Order { held: 0 } // x");
        assert_eq!(
            Form::text("Op::Pay").followed_by(" // x").flat(),
            "Op::Pay // x"
        );
        let field = Form::field("let a1 = ", Form::call("open(", vec![], ")"));
        assert_eq!(field.followed_by(" // x").flat(), "let a1 = open() // x");
    }

    /// `Order { id: 1, quantity: 15, note: "" }`, its quantity `quantity`.
    fn order(quantity: &str) -> Form {
        Form::fields(
            "Order",
            vec![
                Form::field("id: ", Form::text("1")),
                Form::field("quantity: ", Form::text(quantity)),
                Form::field("note: ", Form::text("\"\"")),
            ],
        )
    }

    #[test]
    fn a_difference_is_found_at_the_innermost_part_that_holds_it() {
        let three = vec_of(vec![Form::text("0"), Form::text("1"), Form::text("2")]);
        assert_eq!(three.differs(&three), None);
        let middle = vec_of(vec![Form::text("0"), Form::text("9"), Form::text("2")]);
        assert_eq!(three.differs(&middle), Some(vec![1]));
        let both = vec_of(vec![Form::text("9"), Form::text("9"), Form::text("2")]);
        assert_eq!(three.differs(&both), Some(vec![]));
        let longer = vec_of(vec![
            Form::text("0"),
            Form::text("1"),
            Form::text("2"),
            Form::text("3"),
        ]);
        assert_eq!(three.differs(&longer), Some(vec![]));
        let other_brackets = Form::call(
            "(",
            vec![Form::text("0"), Form::text("1"), Form::text("2")],
            ")",
        );
        assert_eq!(three.differs(&other_brackets), Some(vec![]));
        assert_eq!(three.differs(&Form::text("0")), Some(vec![]));
        // A field's value is its only item, so the way goes through it.
        assert_eq!(order("15").differs(&order("16")), Some(vec![1, 0]));
        let renamed = Form::fields(
            "Order",
            vec![
                Form::field("id: ", Form::text("1")),
                Form::field("count: ", Form::text("15")),
                Form::field("note: ", Form::text("\"\"")),
            ],
        );
        assert_eq!(order("15").differs(&renamed), Some(vec![1]));
        let most = |raw: &str| Form::whole("u32::MAX".into(), raw.into());
        assert_eq!(most("4294967295").differs(&most("4294967295")), None);
        assert_eq!(
            most("4294967295").differs(&most("4294967294")),
            Some(vec![])
        );
    }

    #[test]
    fn only_an_item_in_brackets_or_a_field_in_them_can_be_left_out() {
        let nested = vec_of(vec![Form::text("0"), order("15")]);
        assert_eq!(nested.elidable(&[0]), Some(vec![0]));
        assert_eq!(nested.elidable(&[1, 1]), Some(vec![1, 1]));
        // A field's value is left out as its field.
        assert_eq!(nested.elidable(&[1, 1, 0]), Some(vec![1, 1]));
        assert_eq!(nested.elidable(&[]), None);
        assert_eq!(nested.elidable(&[2]), None);
        assert_eq!(nested.elidable(&[0, 0]), None);
        // A field not in brackets, as a map's entry alone, isn't an item.
        let entry = Form::entry(Form::text("1"), Form::text("2"));
        assert_eq!(entry.elidable(&[0]), None);
        assert_eq!(
            nested.part(&[1, 1, 0]).map(Form::flat),
            Some("15".to_string())
        );
        assert_eq!(nested.part(&[1, 1, 1]), None);
        assert_eq!(nested.part(&[0, 0]), None);
    }

    #[test]
    fn parts_left_out_read_as_a_pattern() {
        let nested = vec_of(vec![Form::text("0"), order("15"), Form::text("2")]);
        assert_eq!(nested.elided(&[]).flat(), nested.flat());
        assert_eq!(
            nested.elided(&[vec![0], vec![1, 0], vec![1, 2]]).flat(),
            "vec![_, Order { quantity: 15, .. }, 2]"
        );
        assert_eq!(
            nested.elided(&[vec![2]]).flat(),
            "vec![0, Order { id: 1, quantity: 15, note: \"\" }, _]"
        );
        let held = Form::field("order: ", order("15"));
        assert_eq!(
            held.elided(&[vec![0, 1]]).flat(),
            "order: Order { id: 1, note: \"\", .. }"
        );
        assert_eq!(Form::text("7").elided(&[vec![0]]).flat(), "7");
    }
}
