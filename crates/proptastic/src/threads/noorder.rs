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

use super::linearizer::{Linearizer, Tried};
use crate::run::grouped;

/// The most orders shown. Two threads of a step each, the shape shrinking leaves most races in,
/// have two orders, and three such threads up to six; past four, the ones that got furthest are
/// where the threads' answers part from every order, and more would push the interleaving, the
/// evidence, off the first screen.
const SHOWN: usize = 4;

const THEY_SAW: &str = "they saw:";
const ONE_AT_A_TIME: &str = "one at a time:";
const ON_THE_MODEL: &str = "on the model:";

/// Why a failure on the model is no race: the threads' answers fit an order of the steps on the
/// code, and no order on the model gives them, so that order differs from the model with no thread
/// but one.
const NOT_A_RACE: &str =
    "not a race: one at a time, the code gives these answers too, and the model doesn't";

/// The reason, its lines no wider than `width` where they can break: every order the search tried,
/// and an overlap of `focus`, the step that stopped fitting first, when there's one.
pub(crate) async fn said<S: 'static>(
    linearizer: &mut Linearizer<'_, S>,
    focus: Option<usize>,
    width: usize,
) -> Result<String, String> {
    let orders = linearizer.tried().await?;
    Ok(lines(linearizer, &orders, focus, width))
}

fn lines<S: 'static>(
    linearizer: &Linearizer<'_, S>,
    orders: &[Tried],
    focus: Option<usize>,
    width: usize,
) -> String {
    let shown = furthest(orders);
    let ended = shown.iter().any(|order| order.ended);
    let many = linearizer.on.many();
    let left = format!("the {many} left:");
    let key = key(ended.then_some(left.as_str()));
    let (heading, taken) = if linearizer.on_model {
        let heading = "no order of the steps, one at a time on the model, gives what they saw";
        (heading.to_string(), ON_THE_MODEL)
    } else {
        let heading = format!("no order of the {many}' steps, one at a time, gives what they saw");
        (heading, ONE_AT_A_TIME)
    };
    let mut lines = vec![heading];
    lines.extend(keyed(THEY_SAW, &saw_by_thread(linearizer), key));
    let room = width.saturating_sub(2 + key);
    lines.extend(keyed(taken, &listed(&shown, orders.len(), room), key));
    if ended {
        lines.extend(keyed(&left, &[linearizer.shared()], key));
    }
    if linearizer.on_model {
        lines.push(format!("  {NOT_A_RACE}"));
    } else {
        lines.extend(wrapped(&overlap(linearizer, focus), width));
    }
    lines.join("\n")
}

/// Where the values start after the labels: past the longest label, and two spaces; `the threads
/// left:` is one only when an order ended with every step fitted, so is `left`.
fn key(left: Option<&str>) -> usize {
    let longest = left.unwrap_or(ONE_AT_A_TIME);
    longest.chars().count() + 2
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

/// `thread 1: withdraw(1) → true`: each thread's steps as they ended, in its order; and before
/// them, where they're searched too, the first steps', `first: withdraw(1) → true`.
fn saw_by_thread<S: 'static>(linearizer: &Linearizer<'_, S>) -> Vec<String> {
    // A thread's steps return in the order it takes them, as it takes one at a time.
    let mut by_part: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    for (index, call) in linearizer.calls.iter().enumerate() {
        let said = linearizer.said(index);
        by_part.entry(call.part()).or_default().push(said);
    }
    let one = linearizer.on.one();
    by_part
        .into_iter()
        .map(|(part, steps)| match part {
            0 => format!("first: {}", steps.join(", ")),
            thread => format!("{one} {thread}: {}", steps.join(", ")),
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
    let none = format!("no two of the {}' steps overlapped", linearizer.on.many());
    // The threads' invariants are checked only once every step is done, so one broken partway
    // needs nothing else to have differed.
    if linearizer.broke_an_invariant() {
        return none;
    }
    // They ran in one of the orders tried, so what differed the second time isn't the order.
    format!(
        "{none}, yet run again in that order they ended otherwise: they use something outside \
         their state, such as what every run shares, a clock, a random number or the {} they run on",
        linearizer.on.one(),
    )
}

/// `thread 1's withdraw(1) → true began before thread 2's withdraw(100) and …`.
fn sentence<S: 'static>(
    linearizer: &Linearizer<'_, S>,
    (first, second): (usize, usize),
    how: &str,
) -> String {
    let calls = linearizer.calls;
    let one = linearizer.on.one();
    format!(
        "{one} {}'s {} began before {one} {}'s {} and {how}",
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

/// `sentence` two spaces in: broken before its last `and ended` when it's too wide, or between
/// words where it has none.
fn wrapped(sentence: &str, width: usize) -> Vec<String> {
    if 2 + sentence.chars().count() <= width {
        return vec![format!("  {sentence}")];
    }
    match sentence.rfind(" and ended ") {
        Some(and) => vec![
            format!("  {}", &sentence[..and]),
            format!("  {}", &sentence[and + 1..]),
        ],
        None => folded(sentence, width),
    }
}

/// `sentence` in lines of at most `width`, two spaces in; a word wider than that has its own.
fn folded(sentence: &str, width: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in sentence.split(' ') {
        match lines.last_mut() {
            Some(line) if line.chars().count() + 1 + word.chars().count() <= width => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(format!("  {word}")),
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checker::now;

    fn tried(fitted: &[&str], stopped: &str, ended: bool) -> Tried {
        Tried {
            fitted: fitted.iter().map(|said| (*said).to_string()).collect(),
            stopped: stopped.to_string(),
            ended,
        }
    }

    use crate::threads::linearizer::tests::{adds, call, left, run};

    /// The overlap sentence for calls of one `add` a thread, each from its start to its end and
    /// recording 1, its focus on `focus`.
    fn overlapped(times: &[(u32, u32)], focus: Option<usize>) -> String {
        let steps = adds();
        let run = run(&steps, times.len());
        let calls: Vec<_> = times
            .iter()
            .enumerate()
            .map(|(thread, &time)| call(thread, time, 1))
            .collect();
        let state = left(1);
        let linearizer = Linearizer::new(&steps, &run, &[], &calls, &state);
        overlap(&linearizer, focus)
    }

    const NONE_OVERLAPPED: &str = "no two of the threads' steps overlapped, yet run again in that \
                                   order they ended otherwise: they use something outside their \
                                   state, such as what every run shares, a clock, a random number \
                                   or the thread they run on";

    #[test]
    fn an_invariant_broken_partway_needs_nothing_outside_the_state() {
        let steps = adds().invariant("not one", |count| count.value() != 1);
        let run = run(&steps, 2);
        let calls = [call(0, (0, 1), 1), call(1, (2, 3), 2)];
        let state = left(2);
        let mut linearizer = Linearizer::new(&steps, &run, &[], &calls, &state);
        let said = now(said(&mut linearizer, Some(0), 100)).unwrap();
        assert!(said.contains("broke invariant \"not one\""), "{said}");
        assert_eq!(
            said.lines().last(),
            Some("  no two of the threads' steps overlapped")
        );
    }

    #[test]
    fn a_sentence_with_no_and_to_break_at_folds_between_words() {
        let whole = [format!("  {NONE_OVERLAPPED}")];
        let wide = NONE_OVERLAPPED.len() + 2;
        assert_eq!(wrapped(NONE_OVERLAPPED, wide), whole);
        assert_eq!(wrapped(NONE_OVERLAPPED, wide - 1).len(), 2);
        assert_eq!(
            wrapped(NONE_OVERLAPPED, 82),
            [
                "  no two of the threads' steps overlapped, yet run again in that order they ended",
                "  otherwise: they use something outside their state, such as what every run",
                "  shares, a clock, a random number or the thread they run on",
            ]
        );
        assert_eq!(wrapped("a thread ran", 5), ["  a", "  thread", "  ran"]);
        assert_eq!(wrapped("a b c", 5), ["  a b", "  c"]);
    }

    #[test]
    fn the_overlap_named_is_one_step_inside_another_else_one_across_it() {
        assert_eq!(
            overlapped(&[(0, 5), (1, 2), (3, 4)], None),
            "thread 1's add() → 1 began before thread 2's add() and ended after it"
        );
        assert_eq!(
            overlapped(&[(0, 5), (1, 2), (3, 4)], Some(2)),
            "thread 1's add() → 1 began before thread 3's add() and ended after it"
        );
        assert_eq!(
            overlapped(&[(1, 2), (0, 5)], None),
            "thread 2's add() → 1 began before thread 1's add() and ended after it"
        );
        assert_eq!(
            overlapped(&[(0, 2), (1, 3)], None),
            "thread 1's add() → 1 began before thread 2's add() and ended while it ran"
        );
        assert_eq!(
            overlapped(&[(1, 3), (0, 2)], None),
            "thread 2's add() → 1 began before thread 1's add() and ended while it ran"
        );
        assert_eq!(overlapped(&[(0, 1), (2, 3)], None), NONE_OVERLAPPED);
        assert_eq!(overlapped(&[(0, 1), (2, 3)], Some(1)), NONE_OVERLAPPED);
    }

    #[test]
    fn each_thread_s_steps_are_said_in_its_order_with_their_numbers() {
        let steps = adds();
        let parts = vec![
            crate::threads::thread([crate::step("add", ()), crate::step("add", ())]),
            crate::threads::thread([crate::step("add", ())]),
        ];
        let run = crate::threads::Threads::new(steps.clone(), 2)
            .unwrap()
            .pinned(parts);
        let mut second = call(0, (4, 5), 3);
        second.number = 2;
        let calls = [call(1, (1, 2), 1), call(0, (0, 3), 2), second];
        let state = left(3);
        let linearizer = Linearizer::new(&steps, &run, &[], &calls, &state);
        assert_eq!(
            saw_by_thread(&linearizer),
            ["thread 1: add() → 2, add() → 3", "thread 2: add() → 1"]
        );
        assert_eq!(
            overlap(&linearizer, None),
            "thread 1's add() → 2 (step 1) began before thread 2's add() and ended after it"
        );
    }

    #[test]
    fn the_threads_left_widens_the_labels_only_when_an_order_ended() {
        assert_eq!(key(None), 16);
        assert_eq!(key(Some("the threads left:")), 19);
        let steps = adds().compared();
        let run = run(&steps, 1);
        let calls = [call(0, (0, 1), 1)];
        let state = left(0);
        let mut linearizer = Linearizer::new(&steps, &run, &[], &calls, &state);
        assert_eq!(
            now(said(&mut linearizer, None, 100)).unwrap(),
            "no order of the threads' steps, one at a time, gives what they saw\n  \
             they saw:          thread 1: add() → 1\n  \
             one at a time:     add() → 1, and the state ends as count 1\n  \
             the threads left:  count 0\n  \
             no two of the threads' steps overlapped, yet run again in that order they ended \
             otherwise: they\n  \
             use something outside their state, such as what every run shares, a clock, a random \
             number or the\n  \
             thread they run on"
        );
        let orders = [tried(&["a"], "b", false), tried(&["a"], "count 2", true)];
        let lines = lines(&linearizer, &orders, None, 100);
        assert!(
            lines.contains("\n  the threads left:  count 0\n"),
            "{lines}"
        );
    }

    #[test]
    fn a_search_past_its_budget_says_so_in_place_of_why() {
        let steps = adds();
        let run = run(&steps, 2);
        let calls = [call(0, (0, 3), 1), call(1, (1, 2), 1)];
        let state = left(2);
        let mut linearizer = Linearizer::new(&steps, &run, &[], &calls, &state);
        linearizer.budget = 0;
        assert_eq!(
            now(said(&mut linearizer, None, 100)),
            Err(super::super::linearizer::TOO_MANY.to_string())
        );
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
    fn a_line_as_wide_as_the_room_isn_t_broken() {
        let orders = [tried(&["ab"], "cd", false)];
        assert_eq!(listed(&orders, 1, 12), ["ab, then cd"]);
        assert_eq!(listed(&orders, 1, 11), ["ab, then cd"]);
        assert_eq!(listed(&orders, 1, 10), ["ab,", "  then cd"]);
        let padded = [tried(&["a"], "x", false), tried(&["bbb"], "y", false)];
        assert_eq!(listed(&padded, 2, 11), ["a,   then x", "bbb, then y"]);
        assert_eq!(listed(&padded, 2, 10), ["a, then x", "bbb,", "  then y"]);
        let row = pieces(&tried(&["ab", "cd"], "ef", false));
        assert_eq!(broken(&row, 12), ["ab, then cd,", "  then ef"]);
        let wide = pieces(&tried(&["a wide step"], "x", false));
        assert_eq!(broken(&wide, 3), ["a wide step,", "  then x"]);
        assert_eq!(broken(&row, 16), ["ab, then cd,", "  then ef"]);
        assert_eq!(broken(&row, 15), ["ab, then cd,", "  then ef"]);
        assert_eq!(broken(&row, 11), ["ab,", "  then cd,", "  then ef"]);
    }

    #[test]
    fn a_column_is_as_wide_as_its_widest_part_with_more_after() {
        let rows = [
            pieces(&tried(&["a"], "a long ending", false)),
            pieces(&tried(&["bb", "c"], "d", false)),
        ];
        assert_eq!(
            aligned(&rows),
            ["a,  then a long ending", "bb, then c, then d"]
        );
    }

    #[test]
    fn a_sentence_too_wide_breaks_before_its_ending() {
        let sentence = "thread 1's a began before thread 2's b and ended after it";
        assert_eq!(wrapped(sentence, 100), [format!("  {sentence}")]);
        let exact = sentence.chars().count() + 2;
        assert_eq!(wrapped(sentence, exact), [format!("  {sentence}")]);
        assert_eq!(wrapped(sentence, exact - 1).len(), 2);
        assert_eq!(
            wrapped(sentence, 40),
            [
                "  thread 1's a began before thread 2's b",
                "  and ended after it"
            ]
        );
        assert_eq!(
            wrapped("no two overlapped", 5),
            ["  no", "  two", "  overlapped"]
        );
    }
}
