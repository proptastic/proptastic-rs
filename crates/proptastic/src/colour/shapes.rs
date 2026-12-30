//! The lines proptastic prints, each shape as [`super`] paints it, read by hand as Java's are by
//! its patterns: a shape gives the parts of its line to paint, as byte ranges, and a line of no
//! shape here is left as it is.

use super::{BOLD, CYAN, DIM, GREEN, RED, code};

/// The facts' keys, a longer one before any it starts with.
const KEYS: [&str; 10] = [
    "shrunk counterexample",
    "counterexample",
    "shrunk steps",
    "steps",
    "fails for any",
    "pin it",
    "replay",
    "rerun",
    "saved",
    "failed at",
];

/// What a lock does under a thread's step, a longer one before any it starts with.
const LOCK_EVENTS: [&str; 4] = ["locks and unlocks", "locks", "unlocks", "waits for"];

/// The facts of the long form under `how sure:`, with `PROPTASTIC_EXPLAIN` on (decision 41).
const EXPLAINED_KEYS: [&str; 7] = [
    "the tries:",
    "the runs:",
    "the schedules:",
    "the bound:",
    "drawn this way:",
    "edge cases:",
    "shrinking:",
];

/// The lines under a thread failure's first that say what the threads saw.
const ORDER_KEYS: [&str; 3] = ["they saw:", "one at a time:", "the threads left:"];

/// A part of a line to paint: where it starts and ends, and its code.
type Part = (usize, usize, &'static str);

/// A shape: the parts of a line to paint, if the line is of it.
type Shape = fn(&str) -> Option<Vec<Part>>;

/// A fact under the header, `  shrunk counterexample: [0, 0]`: its indent of two spaces or more,
/// its key, and what follows the colon.
pub(super) fn fact(line: &str) -> Option<(&str, &'static str, &str)> {
    let rest = line.trim_start_matches(' ');
    let indent = &line[..line.len() - rest.len()];
    if indent.len() < 2 {
        return None;
    }
    KEYS.into_iter().find_map(|key| {
        let value = rest.strip_prefix(key)?.strip_prefix(':')?;
        Some((indent, key, value))
    })
}

/// A `!` warning, at the start of a line or two spaces in.
pub(super) fn is_warning(line: &str) -> bool {
    line.strip_prefix("  ").unwrap_or(line).starts_with("! ")
}

/// A line of any shape this knows that isn't a fact, painted; any other as it is.
pub(super) fn line(line: &str) -> String {
    let shapes: [Shape; 11] = [
        header,
        exhaustible,
        passed_on_threads,
        how_sure,
        why,
        explained,
        invariant,
        step_failed,
        deadlock,
        no_order,
        order_line,
    ];
    let parts = shapes.into_iter().find_map(|shape| shape(line));
    parts.map_or_else(|| line.to_string(), |parts| painted(line, &parts))
}

/// A line under a stacked `shrunk steps:`: a step, its number dim, the step bold and the state
/// after it dim; on threads, the columns' headings bold, and a lock's event dim and its name bold.
pub(super) fn step(line: &str) -> String {
    let parts = numbered(line)
        .or_else(|| columns(line))
        .or_else(|| lock_event(line));
    parts.map_or_else(|| line.to_string(), |parts| painted(line, &parts))
}

/// `line` with each part painted in its code, in order, and the text between them as it is.
fn painted(line: &str, parts: &[Part]) -> String {
    let mut out = String::new();
    let mut at = 0;
    for &(start, end, sgr) in parts {
        out.push_str(&line[at..start]);
        out.push_str(&code(sgr, &line[start..end]));
        at = end;
    }
    out.push_str(&line[at..]);
    out
}

/// Where `rest`, a tail of `line`, starts in it.
fn offset(line: &str, rest: &str) -> usize {
    line.len() - rest.len()
}

/// A failure's header, `sort failed after 2 tries (seed 0x1b)`, or one that ends in its seed, as
/// `too_rare covered too little in 400 tries (seed 0x5eed)` does; or a pinned example's, `sort
/// failed on example 2 of 2`, which has none: the name bold, `failed` red and the seed cyan.
fn header(line: &str) -> Option<Vec<Part>> {
    let (name, rest) = line.split_once(' ')?;
    let seed = seed_at_end(line);
    let example = rest.starts_with("failed on example ");
    if name.is_empty() || (seed.is_none() && !example) {
        return None;
    }
    let mut parts = vec![(0, name.len(), BOLD)];
    let failed = rest
        .strip_prefix("failed")
        .is_some_and(|after| after.starts_with([' ', ':']));
    if failed {
        let start = offset(line, rest);
        parts.push((start, start + "failed".len(), RED));
    }
    parts.extend(seed.map(|start| (start, line.len() - 1, CYAN)));
    Some(parts)
}

/// Where the seed starts in a line that ends with `(seed 0x…)`.
fn seed_at_end(line: &str) -> Option<usize> {
    let inside = line.strip_suffix(')')?;
    let start = inside.rfind(" (seed 0x")? + " (seed ".len();
    let digits = &inside[start + 2..];
    let hex = !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_hexdigit());
    hex.then_some(start)
}

/// `few passed 100 tries · this draws 40 ways: .exhaustively() checks them all`: a pass whose
/// draws have no more ways to go than its tries, and the word that runs them all.
fn exhaustible(line: &str) -> Option<Vec<Part>> {
    let (name, rest) = line.split_once(' ')?;
    let tries = rest.strip_prefix("passed ")?;
    let (counted, hint) = tries.split_once(" · ")?;
    let drawn = hint.strip_suffix(" .exhaustively() checks them all")?;
    let ways = drawn.strip_prefix("this draws ")?.strip_suffix(':')?;
    if name.is_empty() || !is_count(counted, "try", "tries") || !is_count(ways, "way", "ways") {
        return None;
    }
    let passed = offset(line, rest);
    let hint = offset(line, hint);
    let word = hint + drawn.len() + 1;
    let rest = word + ".exhaustively()".len() + 1;
    Some(vec![
        (0, name.len(), BOLD),
        (passed, passed + "passed".len(), GREEN),
        (hint, hint + drawn.len(), DIM),
        (word, rest - 1, CYAN),
        (rest, line.len(), DIM),
    ])
}

/// `passed on 2 threads, 101 runs (every schedule …: 2,811) · …`: `passed` green, the threads and
/// what was searched bold.
fn passed_on_threads(line: &str) -> Option<Vec<Part>> {
    let rest = line.strip_prefix("passed on ")?;
    let (threads, rest) = rest.split_once(", ")?;
    let (runs, rest) = rest.split_once(" (")?;
    let (searched, _) = rest.split_once(") · ")?;
    if !is_count(threads, "thread", "threads") || !is_count(runs, "run", "runs") {
        return None;
    }
    let threads_at = "passed on ".len();
    let searched_at = offset(line, rest);
    Some(vec![
        (0, "passed".len(), GREEN),
        (threads_at, threads_at + threads.len(), BOLD),
        (searched_at, searched_at + searched.len(), BOLD),
    ])
}

/// `  how sure: 0 of 100 runs failed, so under 3% of …`: the key dim, the bound bold.
fn how_sure(line: &str) -> Option<Vec<Part>> {
    let rest = line.strip_prefix("  how sure: 0 of ")?;
    let (_, after) = rest.split_once(" so under ")?;
    let (bound, _) = after.split_once(' ')?;
    let number = bound.strip_suffix('%')?;
    let plain = !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit() || b == b'.');
    let start = offset(line, after);
    plain.then(|| {
        vec![
            (2, "  how sure:".len(), DIM),
            (start, start + bound.len(), BOLD),
        ]
    })
}

/// `       why: https://…`, under the first `how sure:` line a process prints: the key dim, the
/// guide's address cyan, as what to follow.
fn why(line: &str) -> Option<Vec<Part>> {
    let rest = line.trim_start_matches(' ');
    let guide = rest.strip_prefix("why: ")?;
    let start = offset(line, rest);
    let address = start > 0 && !guide.is_empty() && !guide.contains(char::is_whitespace);
    let guide_at = offset(line, guide);
    address.then(|| {
        vec![
            (start, start + "why:".len(), DIM),
            (guide_at, line.len(), CYAN),
        ]
    })
}

/// `    the bound: if 2.95% of inputs …`: a fact of the long form under `how sure:`, its key dim.
fn explained(line: &str) -> Option<Vec<Part>> {
    let rest = line.strip_prefix("    ")?;
    let key = EXPLAINED_KEYS.into_iter().find(|key| {
        rest.strip_prefix(key)
            .is_some_and(|after| after.starts_with(' '))
    })?;
    Some(vec![(4, 4 + key.len(), DIM)])
}

/// `invariant "never overdrawn" broke after step 3: …`, `… after the threads' steps` or `… at the
/// start`: the name bold, `broke` red.
fn invariant(line: &str) -> Option<Vec<Part>> {
    let rest = line.strip_prefix("invariant \"")?;
    let (at, _) = rest.rmatch_indices("\" broke ").find(|(at, said)| {
        let after = &rest[at + said.len()..];
        let step = after
            .strip_prefix("after step ")
            .is_some_and(|number| number.starts_with(|c: char| c.is_ascii_digit()));
        step || after.starts_with("after the threads' steps") || after.starts_with("at the start")
    })?;
    let name_end = "invariant \"".len() + at + 1;
    let broke = name_end + 1;
    Some(vec![
        ("invariant ".len(), name_end, BOLD),
        (broke, broke + "broke".len(), RED),
    ])
}

/// `step 3 failed: withdraw("alice", 1)`, `step 1 of thread 2 failed: …`, or `threw`: the word red.
fn step_failed(line: &str) -> Option<Vec<Part>> {
    let rest = after_number(line.strip_prefix("step ")?)?;
    let rest = match rest.strip_prefix(" of thread ") {
        Some(thread) => after_number(thread)?,
        None => rest,
    };
    let rest = rest.strip_prefix(' ')?;
    let word = ["failed", "threw"].into_iter().find(|word| {
        rest.strip_prefix(word)
            .is_some_and(|after| after.starts_with(": "))
    })?;
    let start = offset(line, rest);
    Some(vec![(start, start + word.len(), RED)])
}

/// `deadlock: thread 1 holds "London", …`: `deadlock` red.
fn deadlock(line: &str) -> Option<Vec<Part>> {
    leading_word(line, "deadlock", ": ")
}

/// `no order of the threads' steps, one at a time, …`: `no order` red.
fn no_order(line: &str) -> Option<Vec<Part>> {
    leading_word(line, "no order", " of the threads' steps, ")
}

/// A line that starts with `word` and then `after`, the word red.
fn leading_word(line: &str, word: &str, after: &str) -> Option<Vec<Part>> {
    let rest = line.strip_prefix(word)?;
    rest.starts_with(after).then(|| vec![(0, word.len(), RED)])
}

/// `  they saw: …`, `  one at a time: …` or `  the threads left: …`: the key dim.
fn order_line(line: &str) -> Option<Vec<Part>> {
    let rest = line.strip_prefix("  ")?;
    let key = ORDER_KEYS.into_iter().find(|key| {
        rest.strip_prefix(key)
            .is_some_and(|after| after.starts_with(' '))
    })?;
    Some(vec![(2, 2 + key.len(), DIM)])
}

/// `2. reserve("B")    ← position 80`, indented: the number dim, the step bold, the state dim.
fn numbered(line: &str) -> Option<Vec<Part>> {
    let rest = line.trim_start_matches(' ');
    let number_at = offset(line, rest);
    let step = after_number(rest)?.strip_prefix('.')?.strip_prefix(' ')?;
    let step_at = offset(line, step);
    let state = step
        .match_indices("← ")
        .map(|(at, _)| at)
        .find(|&at| step[..at].ends_with(' '))
        .map(|arrow| step[..arrow].trim_end_matches(' ').len());
    let step_end = step_at + state.unwrap_or(step.len());
    // With no state, its part is empty, and nothing is painted.
    Some(vec![
        (number_at, step_at - 1, DIM),
        (step_at, step_end, BOLD),
        (step_end, line.len(), DIM),
    ])
}

/// `    thread 1        thread 2`: the interleaving's columns' headings, bold.
fn columns(line: &str) -> Option<Vec<Part>> {
    let mut rest = line.trim_start_matches(' ');
    let mut parts = Vec::new();
    loop {
        let start = offset(line, rest);
        rest = after_number(rest.strip_prefix("thread ")?)?;
        parts.push((start, offset(line, rest), BOLD));
        if rest.is_empty() {
            return Some(parts);
        }
        let next = rest.trim_start_matches(' ');
        if next.len() == rest.len() {
            return None;
        }
        rest = next;
    }
}

/// `locks "London"`, `unlocks …`, `waits for …`, `locks and unlocks …`, or one with no name, under
/// a thread's step: the event dim, the lock's name bold.
fn lock_event(line: &str) -> Option<Vec<Part>> {
    let rest = line.trim_start_matches(' ');
    let start = offset(line, rest);
    LOCK_EVENTS.into_iter().find_map(|event| {
        let after = rest.strip_prefix(event)?;
        let end = start + event.len();
        if after.is_empty() {
            return Some(vec![(start, end, DIM)]);
        }
        let lock = after.strip_prefix(' ').filter(|lock| is_lock(lock))?;
        Some(vec![
            (start, end, DIM),
            (end + 1, end + 1 + lock.len(), BOLD),
        ])
    })
}

/// A lock's name as a step's line shows it: quoted, `"London"`, a `\` escaping the character
/// after it.
fn is_lock(text: &str) -> bool {
    let Some(inside) = text.strip_prefix('"') else {
        return false;
    };
    let mut chars = inside.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.next().is_none() => return false,
            '"' => return chars.as_str().is_empty(),
            _ => {}
        }
    }
    false
}

/// `rest` after the ASCII digits it starts with, if it starts with any.
fn after_number(rest: &str) -> Option<&str> {
    let after = rest.trim_start_matches(|c: char| c.is_ascii_digit());
    (after.len() < rest.len()).then_some(after)
}

/// `count` is a number, its thousands grouped, then `one` or `many`: `1 try`, `1,000 tries`.
fn is_count(count: &str, one: &str, many: &str) -> bool {
    count.split_once(' ').is_some_and(|(number, word)| {
        let digits = number.starts_with(|c: char| c.is_ascii_digit())
            && number.bytes().all(|b| b.is_ascii_digit() || b == b',');
        digits && (word == one || word == many)
    })
}
