//! A Rust pin laid out as rustfmt lays it (decision 126), so `cargo fmt` leaves it be: the failure's
//! pin line, flat, read back into the brackets it's made of and broken as rustfmt breaks a call,
//! then `.via(…)` on a line of its own, as rustfmt puts each call of a chain broken over lines on
//! one.
//!
//! A value is flat when it fits within rustfmt's 100 columns and within its widths for what's in
//! brackets: 60 for a call's arguments, an array's items or a tuple's, 18 for a struct literal's
//! fields; a call of one plain argument, `"…".to_string()`, stays flat to the 100. Broken, a call
//! of one bracketed argument keeps it on its line, `.example(Some(vec![`, and breaks that; items
//! no wider than 10, `1_i64`, fill lines four spaces in; any others take a line each, a comma
//! after each, and a struct literal's fields always do.

use super::pieces;

/// The columns rustfmt fills.
const WIDTH: usize = 100;
/// The widest a call's arguments, an array's or a tuple's items, may be on one line.
const ITEMS_WIDTH: usize = 60;
/// The widest a struct literal's fields may be on one line.
const FIELDS_WIDTH: usize = 18;
/// The widest an item may be for items to fill lines, as numbers do.
const SHORT: usize = 10;

/// The lines of the pin `pin`, `.example(…)` as the failure printed it, then `.via(…)` with
/// `via`'s text, laid out as rustfmt lays them on a chain's line indented `indent`.
pub(crate) fn laid_out(pin: &str, via: &str, indent: &str) -> Vec<String> {
    let column = indent.chars().count();
    let example = read(pin.trim()).render(column, column, true);
    let mut lines: Vec<String> = example
        .lines()
        .enumerate()
        .map(|(index, line)| match index {
            0 => format!("{indent}{line}"),
            _ => line.to_string(),
        })
        .collect();
    lines.push(format!("{indent}.via(\"{via}\")"));
    lines
}

/// A value as a pin writes it: a literal, brackets around items, or a struct literal's field.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Node {
    Text(String),
    /// `open`, the items, `close`: `vec![` and `]`, `Order {` and `}`, `(` and `,)`.
    Items {
        open: String,
        items: Vec<Node>,
        close: String,
    },
    /// `prefix` then `value`: `held: 0_i64`.
    Field {
        prefix: String,
        value: Box<Node>,
    },
}

/// What brackets hold, which sets how wide they may be on one line and how they break.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Held {
    /// A function's or a method's arguments, `Some(…)`.
    Arguments,
    /// A tuple's items, or an array's, `(…)` or `vec![…]`, which may fill lines.
    Items,
    /// A struct literal's fields, `Order { … }`.
    Fields,
}

/// `text`, a value written flat, read as the brackets it's made of. A value with brackets after
/// its brackets, `a(1).b(2)`, or none, is a literal, which never breaks.
fn read(text: &str) -> Node {
    if let Some((prefix, value)) = field(text) {
        return Node::Field {
            prefix: prefix.to_string(),
            value: Box::new(read(value)),
        };
    }
    let groups = groups(text);
    let [(open, close)] = groups.as_slice() else {
        return Node::Text(text.to_string());
    };
    let inner = &text[open + 1..*close];
    let one_tuple = text[..=*open].ends_with('(') && inner.trim_end().ends_with(',');
    let items: Vec<Node> = split(inner).into_iter().map(read).collect();
    let close = &text[*close..];
    Node::Items {
        open: text[..=*open].to_string(),
        close: if one_tuple && items.len() == 1 {
            format!(",{close}")
        } else {
            close.to_string()
        },
        items,
    }
}

/// A struct literal's field, `held: 0_i64`, as its name and colon, then its value.
fn field(text: &str) -> Option<(&str, &str)> {
    let name = text
        .find(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter(|end| *end > 0)?;
    let value = text[name..].strip_prefix(": ")?;
    Some((&text[..text.len() - value.len()], value))
}

/// Where each bracket at the top of `text` opens and closes, strings and characters skipped.
fn groups(text: &str) -> Vec<(usize, usize)> {
    let mut groups = Vec::new();
    let mut depth = 0usize;
    let mut opened = 0;
    for (at, piece) in pieces(text, 0) {
        match piece {
            "(" | "[" | "{" => {
                if depth == 0 {
                    opened = at;
                }
                depth += 1;
            }
            ")" | "]" | "}" => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    groups.push((opened, at));
                }
            }
            _ => {}
        }
    }
    groups
}

/// The items `inner` holds, split at its top commas, a trailing comma's empty item left out.
fn split(inner: &str) -> Vec<&str> {
    let mut items = Vec::new();
    let mut depth = 0usize;
    let mut start = 0;
    for (at, piece) in pieces(inner, 0) {
        match piece {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" => depth = depth.saturating_sub(1),
            "," if depth == 0 => {
                items.push(inner[start..at].trim());
                start = at + 1;
            }
            _ => {}
        }
    }
    items.push(inner[start..].trim());
    items.retain(|item| !item.is_empty());
    items
}

impl Node {
    /// On one line.
    fn flat(&self) -> String {
        match self {
            Node::Text(text) => text.clone(),
            Node::Field { prefix, value } => format!("{prefix}{}", value.flat()),
            Node::Items { open, items, close } => {
                let inner = joined(items);
                if self.held() == Held::Fields && !items.is_empty() {
                    format!("{open} {inner} {close}")
                } else {
                    format!("{open}{inner}{close}")
                }
            }
        }
    }

    /// What its brackets hold.
    fn held(&self) -> Held {
        match self {
            Node::Items { open, .. } if open.ends_with('{') => Held::Fields,
            Node::Items { open, .. } if open.ends_with('[') || open == "(" => Held::Items,
            _ => Held::Arguments,
        }
    }

    /// Whether it may be flat as far as rustfmt's widths for brackets go, its own and those
    /// inside it.
    fn narrow(&self) -> bool {
        match self {
            Node::Text(_) => true,
            Node::Field { value, .. } => value.narrow(),
            Node::Items { items, .. } => {
                let limit = match self.held() {
                    Held::Fields => FIELDS_WIDTH,
                    Held::Arguments | Held::Items => ITEMS_WIDTH,
                };
                let plain = matches!(items.as_slice(), [only] if !only.breaks());
                (plain || width(&joined(items)) <= limit) && items.iter().all(Node::narrow)
            }
        }
    }

    /// Whether it has brackets with items in them to break.
    fn breaks(&self) -> bool {
        match self {
            Node::Text(_) => false,
            Node::Field { value, .. } => value.breaks(),
            Node::Items { items, .. } => !items.is_empty(),
        }
    }

    /// Written from `column` of a line indented `indent`: flat, if `flat` allows it and it fits,
    /// else broken as rustfmt breaks it.
    fn render(&self, column: usize, indent: usize, flat: bool) -> String {
        let one_line = self.flat();
        if flat && column + width(&one_line) <= WIDTH && self.narrow() {
            return one_line;
        }
        match self {
            Node::Text(_) => one_line,
            Node::Field { prefix, value } => {
                let column = column + width(prefix);
                format!("{prefix}{}", value.render(column, indent, flat))
            }
            Node::Items { open, items, close } => match items.as_slice() {
                [] => one_line,
                [only] if self.held() != Held::Fields && only.breaks() => {
                    let column = column + width(open);
                    format!("{open}{}{close}", only.render(column, indent, false))
                }
                _ if self.held() != Held::Fields && items.iter().all(short) => {
                    filled(open, items, close, indent)
                }
                _ => stacked(open, items, close, indent),
            },
        }
    }
}

/// `items` flat, a comma between each.
fn joined(items: &[Node]) -> String {
    let flat: Vec<String> = items.iter().map(Node::flat).collect();
    flat.join(", ")
}

/// How many columns `text` takes.
fn width(text: &str) -> usize {
    text.chars().count()
}

/// Whether `item` is a literal narrow enough to share a line with others.
fn short(item: &Node) -> bool {
    matches!(item, Node::Text(text) if width(text) <= SHORT)
}

/// `open`, each item on a line of its own four spaces in from `indent` with a comma after it, then
/// `close` on a line of its own: a tuple of one's `,)` loses its comma, as its item has one.
fn stacked(open: &str, items: &[Node], close: &str, indent: usize) -> String {
    let inner = indent + 4;
    let pad = " ".repeat(inner);
    let lines: String = items
        .iter()
        .map(|item| format!("\n{pad}{},", item.render(inner, inner, true)))
        .collect();
    let close = close.strip_prefix(',').unwrap_or(close);
    format!("{open}{lines}\n{}{close}", " ".repeat(indent))
}

/// `open`, then the items as many to a line as fit, four spaces in from `indent`, a comma after
/// each, then `close` on a line of its own.
fn filled(open: &str, items: &[Node], close: &str, indent: usize) -> String {
    let pad = " ".repeat(indent + 4);
    let mut lines: Vec<String> = Vec::new();
    for item in items {
        let item = format!("{},", item.flat());
        match lines.last_mut() {
            Some(line) if width(line) + 1 + width(&item) <= WIDTH => {
                line.push(' ');
                line.push_str(&item);
            }
            _ => lines.push(format!("{pad}{item}")),
        }
    }
    let close = close.strip_prefix(',').unwrap_or(close);
    format!(
        "{open}\n{}\n{}{close}",
        lines.join("\n"),
        " ".repeat(indent)
    )
}

#[cfg(test)]
mod tests;
