//! Why the threads' answers fit no order of their steps, one at a time (decision 111): what each
//! thread saw, the orders tried and where each stopped fitting, and which steps overlapped, so
//! could have taken effect either way round.
//!
//! ```text
//! no order of the threads' steps, one at a time, gives what they saw
//!   they saw:       thread 1: withdraw(1) → true
//!                   thread 2: withdraw(100) → true
//!   one at a time:  withdraw(100) → true, then withdraw(1) → false
//!                   withdraw(1) → true,   then withdraw(100) → false
//!   thread 1's withdraw(1) → true began before thread 2's withdraw(100) and ended after it
//! ```
//!
//! Past four orders, it shows those that got furthest and says how many more it tried.

use std::collections::BTreeMap;

use super::linearizer::{Closest, Linearizer, Tried};
use crate::run::grouped;

/// The most orders shown. Two threads of a step each, the shape shrinking leaves most races in,
/// have two orders, and three such threads up to six; past four, the ones that got furthest are
/// where the threads' answers part from every order, and more would push the interleaving, the
/// evidence, off the first screen.
const SHOWN: usize = 4;

const THEY_SAW: &str = "they saw:";
const ONE_AT_A_TIME: &str = "one at a time:";
const THREADS_LEFT: &str = "the threads left:";

/// The reason, its lines no wider than `width` where they can break: every order the search tried,
/// or the closest alone when it can't say them.
pub(crate) fn said<S: 'static>(
    linearizer: &mut Linearizer<'_, S>,
    closest: &Closest,
    width: usize,
) -> Result<String, String> {
    let mut orders = linearizer.tried()?;
    if orders.is_empty() {
        orders.push(as_tried(linearizer, closest));
    }
    Ok(lines(linearizer, &orders, closest.call, width))
}

/// The closest order the search came to, as one it tried.
fn as_tried<S: 'static>(linearizer: &Linearizer<'_, S>, closest: &Closest) -> Tried {
    let stopped = match closest.call {
        Some(call) => format!("{} → {}", linearizer.shown(call), closest.got),
        None => closest.got.clone(),
    };
    Tried {
        fitted: closest.fitted.clone(),
        stopped,
        ended: closest.call.is_none(),
    }
}

fn lines<S: 'static>(
    linearizer: &Linearizer<'_, S>,
    orders: &[Tried],
    focus: Option<usize>,
    width: usize,
) -> String {
    let shown = furthest(orders);
    let ended = shown.iter().any(|order| order.ended);
    let key = if ended { THREADS_LEFT } else { ONE_AT_A_TIME }
        .chars()
        .count()
        + 2;
    let mut lines =
        vec!["no order of the threads' steps, one at a time, gives what they saw".to_string()];
    lines.extend(keyed(THEY_SAW, &saw_by_thread(linearizer), key));
    let room = width.saturating_sub(2 + key);
    lines.extend(keyed(
        ONE_AT_A_TIME,
        &listed(&shown, orders.len(), room),
        key,
    ));
    if ended {
        lines.extend(keyed(THREADS_LEFT, &[linearizer.shared()], key));
    }
    lines.extend(wrapped(&overlap(linearizer, focus), width));
    lines.join("\n")
}

/// `values` under `label`: the first beside it, the rest below, lined up `key` in.
fn keyed(label: &str, values: &[String], key: usize) -> Vec<String> {
    values
        .iter()
        .enumerate()
        .map(|(index, value)| {
            let before = if index == 0 { label } else { "" };
            let pad = key - before.chars().count();
            format!("  {before}{}{value}", " ".repeat(pad))
        })
        .collect()
}

/// `thread 1: withdraw(1) → true`: each thread's steps as they ended, in its order.
fn saw_by_thread<S: 'static>(linearizer: &Linearizer<'_, S>) -> Vec<String> {
    let mut by_thread: BTreeMap<usize, Vec<(u32, String)>> = BTreeMap::new();
    for (index, call) in linearizer.calls.iter().enumerate() {
        let said = linearizer.said(index);
        by_thread
            .entry(call.thread)
            .or_default()
            .push((call.start, said));
    }
    by_thread
        .into_iter()
        .map(|(thread, mut steps)| {
            steps.sort();
            let steps: Vec<String> = steps.into_iter().map(|(_, said)| said).collect();
            format!("thread {}: {}", thread + 1, steps.join(", "))
        })
        .collect()
}

/// The orders shown: those that got furthest first, as the search tried them among equals.
fn furthest(orders: &[Tried]) -> Vec<Tried> {
    let mut sorted = orders.to_vec();
    sorted.sort_by_key(|order| std::cmp::Reverse(order.fitted.len()));
    sorted.truncate(SHOWN);
    sorted
}

/// A part of an order's line, and what goes before it: ` then `, or a space.
struct Piece {
    before: &'static str,
    text: String,
}

/// Each order shown on a line, its steps joined by `then` and lined up in columns, then how many
/// more were tried, of `tried`, when some aren't shown. When a line passes `room`, none is lined
/// up, and each breaks before a `then`, its next lines two spaces further in.
fn listed(shown: &[Tried], tried: usize, room: usize) -> Vec<String> {
    let rows: Vec<Vec<Piece>> = shown.iter().map(pieces).collect();
    let mut lines = aligned(&rows);
    if lines.iter().any(|line| line.chars().count() > room) {
        lines = rows.iter().flat_map(|row| broken(row, room)).collect();
    }
    let more = tried - rows.len();
    if more > 0 {
        let orders = if more == 1 { "order" } else { "orders" };
        lines.push(format!(
            "{} more {orders} tried, none further",
            grouped(more as u64)
        ));
    }
    lines
}

/// An order's parts: each step that fitted as it ended, then the step that didn't, or how the state
/// ended when every step fitted.
fn pieces(order: &Tried) -> Vec<Piece> {
    let then = |index: usize| if index == 0 { "" } else { " then " };
    let mut pieces: Vec<Piece> = order
        .fitted
        .iter()
        .enumerate()
        .map(|(index, fitted)| Piece {
            before: then(index),
            text: format!("{fitted},"),
        })
        .collect();
    let last = match (order.ended, order.fitted.is_empty()) {
        (false, _) => Piece {
            before: then(order.fitted.len()),
            text: order.stopped.clone(),
        },
        (true, true) => Piece {
            before: "",
            text: format!("the state ends as {}", order.stopped),
        },
        (true, false) => Piece {
            before: " ",
            text: format!("and the state ends as {}", order.stopped),
        },
    };
    pieces.push(last);
    pieces
}

/// Each row on a line, a part padded to the widest in its column of those with more after.
fn aligned(rows: &[Vec<Piece>]) -> Vec<String> {
    let mut widths: Vec<usize> = Vec::new();
    for row in rows {
        for (column, piece) in row.iter().take(row.len() - 1).enumerate() {
            let width = piece.text.chars().count();
            match widths.get_mut(column) {
                Some(widest) => *widest = (*widest).max(width),
                None => widths.push(width),
            }
        }
    }
    rows.iter()
        .map(|row| {
            let mut line = String::new();
            for (column, piece) in row.iter().enumerate() {
                line.push_str(piece.before);
                line.push_str(&piece.text);
                if column + 1 < row.len() {
                    line.push_str(&" ".repeat(widths[column] - piece.text.chars().count()));
                }
            }
            line
        })
        .collect()
}

/// A row broken into lines of at most `room`, where it can be: before a part.
fn broken(row: &[Piece], room: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for piece in row {
        let length =
            line.chars().count() + piece.before.chars().count() + piece.text.chars().count();
        if !line.is_empty() && length > room {
            lines.push(std::mem::take(&mut line));
            let word = piece.before.trim();
            line.push_str("  ");
            if !word.is_empty() {
                line.push_str(word);
                line.push(' ');
            }
        } else {
            line.push_str(piece.before);
        }
        line.push_str(&piece.text);
    }
    lines.push(line);
    lines
}

/// Which steps overlapped: one that began before another and ended after it, else one that began
/// first and ended while the other ran; the step that stopped fitting first, when there is one.
fn overlap<S: 'static>(linearizer: &Linearizer<'_, S>, focus: Option<usize>) -> String {
    let count = linearizer.calls.len();
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    if let Some(focus) = focus {
        pairs.extend((0..count).map(|other| (focus, other)));
    }
    pairs.extend((0..count).flat_map(|one| (0..count).map(move |other| (one, other))));
    let calls = linearizer.calls;
    let around = |(outer, inner): (usize, usize)| {
        calls[outer].start < calls[inner].start && calls[inner].end < calls[outer].end
    };
    let across = |(first, second): (usize, usize)| {
        calls[first].start < calls[second].start && calls[second].start < calls[first].end
    };
    let either = |pair: (usize, usize), test: &dyn Fn((usize, usize)) -> bool| {
        [pair, (pair.1, pair.0)]
            .into_iter()
            .find(|&pair| test(pair))
    };
    if let Some(pair) = pairs.iter().find_map(|&pair| either(pair, &around)) {
        return sentence(linearizer, pair, "ended after it");
    }
    if let Some(pair) = pairs.iter().find_map(|&pair| either(pair, &across)) {
        return sentence(linearizer, pair, "ended while it ran");
    }
    "no two of the threads' steps overlapped".to_string()
}

/// `thread 1's withdraw(1) → true began before thread 2's withdraw(100) and …`.
fn sentence<S: 'static>(
    linearizer: &Linearizer<'_, S>,
    (first, second): (usize, usize),
    how: &str,
) -> String {
    let calls = linearizer.calls;
    format!(
        "thread {}'s {} began before thread {}'s {} and {how}",
        calls[first].thread + 1,
        numbered(linearizer, first, linearizer.said(first)),
        calls[second].thread + 1,
        numbered(linearizer, second, linearizer.shown(second)),
    )
}

/// `shown`, then which of its thread's steps the step at `index` is, when the thread took more.
fn numbered<S: 'static>(linearizer: &Linearizer<'_, S>, index: usize, shown: String) -> String {
    let thread = linearizer.calls[index].thread;
    let own = linearizer
        .calls
        .iter()
        .filter(|call| call.thread == thread)
        .count();
    if own == 1 {
        shown
    } else {
        format!("{shown} (step {})", linearizer.calls[index].number)
    }
}

/// `sentence` two spaces in, broken before its last `and ended` when it's too wide.
fn wrapped(sentence: &str, width: usize) -> Vec<String> {
    match sentence.rfind(" and ended ") {
        Some(and) if 2 + sentence.chars().count() > width => {
            vec![
                format!("  {}", &sentence[..and]),
                format!("  {}", &sentence[and + 1..]),
            ]
        }
        _ => vec![format!("  {sentence}")],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tried(fitted: &[&str], stopped: &str, ended: bool) -> Tried {
        Tried {
            fitted: fitted.iter().map(|said| (*said).to_string()).collect(),
            stopped: stopped.to_string(),
            ended,
        }
    }

    #[test]
    fn the_orders_line_up_in_columns() {
        let orders = [
            tried(&["withdraw(100) → true"], "withdraw(1) → false", false),
            tried(&["withdraw(1) → true"], "withdraw(100) → false", false),
        ];
        assert_eq!(
            listed(&orders, 2, 80),
            [
                "withdraw(100) → true, then withdraw(1) → false",
                "withdraw(1) → true,   then withdraw(100) → false"
            ]
        );
    }

    #[test]
    fn orders_too_wide_break_before_each_then() {
        let orders = [tried(
            &["withdraw(100) → true", "withdraw(2) → true"],
            "withdraw(1) → false",
            false,
        )];
        assert_eq!(
            listed(&orders, 1, 30),
            [
                "withdraw(100) → true,",
                "  then withdraw(2) → true,",
                "  then withdraw(1) → false"
            ]
        );
        let ended = [tried(&["pay(1)"], "Purse(2)", true)];
        assert_eq!(
            listed(&ended, 1, 10),
            ["pay(1),", "  and the state ends as Purse(2)"]
        );
    }

    #[test]
    fn past_four_orders_the_furthest_are_shown_and_the_rest_counted() {
        let orders: Vec<Tried> = (0..6)
            .map(|fitted| tried(&vec!["a"; fitted % 3], "b", false))
            .collect();
        let shown = furthest(&orders);
        let lengths: Vec<usize> = shown.iter().map(|order| order.fitted.len()).collect();
        assert_eq!(lengths, [2, 2, 1, 1]);
        let lines = listed(&shown, orders.len(), 200);
        assert_eq!(lines.last().unwrap(), "2 more orders tried, none further");
        let lines = listed(&shown, 5, 200);
        assert_eq!(lines.last().unwrap(), "1 more order tried, none further");
    }

    #[test]
    fn how_an_order_ended_reads_after_its_steps() {
        let text = |order: &Tried| -> String {
            pieces(order)
                .iter()
                .map(|piece| format!("{}{}", piece.before, piece.text))
                .collect()
        };
        assert_eq!(
            text(&tried(&[], "Purse(2)", true)),
            "the state ends as Purse(2)"
        );
        assert_eq!(
            text(&tried(&["pay(1)"], "Purse(2)", true)),
            "pay(1), and the state ends as Purse(2)"
        );
        assert_eq!(text(&tried(&[], "pay(1) → false", false)), "pay(1) → false");
    }

    #[test]
    fn a_label_s_values_line_up_under_its_first() {
        assert_eq!(
            keyed("they saw:", &["a".into(), "b".into()], 16),
            ["  they saw:       a", "                  b"]
        );
    }

    #[test]
    fn a_sentence_too_wide_breaks_before_its_ending() {
        let sentence = "thread 1's a began before thread 2's b and ended after it";
        assert_eq!(wrapped(sentence, 100), [format!("  {sentence}")]);
        assert_eq!(
            wrapped(sentence, 40),
            [
                "  thread 1's a began before thread 2's b",
                "  and ended after it"
            ]
        );
        assert_eq!(wrapped("no two overlapped", 5), ["  no two overlapped"]);
    }
}
