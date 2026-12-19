//! [`Interleaving`]: what steps run on threads did, in the order they did it (decisions 39, 109 and
//! 111): the steps taken first, numbered, then a column for each thread, its steps numbered, time
//! going down, and under each step the locks it took, let go or waited for, and how it ended. The
//! columns side by side are the interleaving; read down one, they're that thread's steps.
//!
//! ```text
//! thread 1                             thread 2
//! 1. move("London", "NewYork", 1)
//!      locks "London"
//!      paused before it takes "NewYork"
//!                                      1. move("NewYork", "London", 1)
//!                                           locks "NewYork"
//!                                           waits for "London"
//!      waits for "NewYork"
//! ```

use std::collections::{BTreeMap, BTreeSet};

use super::On;
use super::schedule::POISONS;
use crate::form::Form;
use crate::report::Shown;
use crate::steps::Said;

/// Between one column and the next.
const GAP: &str = "   ";

/// A detail, a lock taken or waited for, under its step's text.
const DETAIL: &str = "     ";

/// How a step ended, under its step's text.
const ANSWER: &str = "   ";

/// One thing a thread did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Event {
    /// The thread started its `number`th step, from 1.
    Started { thread: usize, number: usize },
    /// A detail of the step the thread is in: `waits for "London"`.
    Detail { thread: usize, text: String },
    /// The thread took a lock, `locks`, or let it go, `unlocks`, named as the schedule shows it.
    Held {
        thread: usize,
        verb: &'static str,
        lock: String,
    },
    /// How the thread's step ended: `skipped`, `threw TooLittle`.
    Ended { thread: usize, text: String },
}

impl Event {
    fn thread(&self) -> usize {
        match self {
            Self::Started { thread, .. }
            | Self::Detail { thread, .. }
            | Self::Held { thread, .. }
            | Self::Ended { thread, .. } => *thread,
        }
    }
}

/// What a schedule that went wrong did, as its failure shows it: its events, the steps taken
/// first, each thread's steps as its pin replays them, and how many locks it named; and what the
/// failure leads with and is keyed on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Interleaving {
    pub events: Vec<Event>,
    pub first: Vec<Said>,
    pub threads: Vec<Vec<Said>>,
    /// How many locks the schedule named: with one, each column names it the first time it holds
    /// it, and after that it can only be that one.
    pub locks: usize,
    /// The line naming the step whose own failure it was, under its message.
    pub line: Option<String>,
    /// What keys the bug: `deadlock`, `stuck`, `invariant <name>`; none for a step's own failure.
    pub key: Option<String>,
    /// Whether its columns are threads or tasks.
    pub on: On,
}

impl Interleaving {
    /// The interleaving as a failure shows and pins it. Its pin carries no note: steps on threads
    /// are `shared_steps(…)`'s, which `#[step_builder]` doesn't type, so naming a step by its name
    /// is the only pin there is.
    pub(crate) fn shown(&self) -> Shown {
        Shown::stepped(|| self.text(), self.source(), None)
    }

    /// `first` and the steps taken first, numbered, when there are any; then the threads' columns,
    /// unless every step went first.
    pub(crate) fn text(&self) -> String {
        let mut lines = Vec::new();
        if !self.first.is_empty() {
            lines.push("first".to_string());
            for (index, said) in self.first.iter().enumerate() {
                lines.push(format!("{}. {}", index + 1, said.shown.flat()));
            }
            if self.events.is_empty() {
                return lines.join("\n");
            }
        }
        let cells = self.cells();
        let steps = self.threads.len();
        let mut widths: Vec<usize> = (0..self.columns())
            .map(|thread| header(self.on, thread, steps).chars().count())
            .collect();
        for (thread, cell) in &cells {
            widths[*thread] = widths[*thread].max(cell.chars().count());
        }
        lines.push(headers(self.on, &widths, steps));
        for (thread, cell) in cells {
            let before: usize = widths[..thread].iter().map(|width| width + GAP.len()).sum();
            lines.push(format!("{}{cell}", " ".repeat(before)));
        }
        lines.join("\n")
    }

    /// How many columns: one for each thread or task with steps, and one for each task they
    /// spawned that did something.
    fn columns(&self) -> usize {
        let spawned = self.events.iter().map(|event| event.thread() + 1).max();
        spawned.unwrap_or_default().max(self.threads.len())
    }

    /// Each event as its column shows it, after its thread.
    fn cells(&self) -> Vec<(usize, String)> {
        compacted(&self.events, self.locks == 1)
            .into_iter()
            .map(|event| {
                let thread = event.thread();
                let cell = match event {
                    Event::Started { number, .. } => {
                        let said = &self.threads[thread][number - 1];
                        format!("{number}. {}", said.shown.flat())
                    }
                    Event::Detail { text, .. } => format!("{DETAIL}{text}"),
                    Event::Held { verb, lock, .. } => format!("{DETAIL}{verb} {lock}"),
                    Event::Ended { text, .. } => format!("{ANSWER}→ {text}"),
                };
                (thread, cell)
            })
            .collect()
    }

    /// The pin, `[proptastic::first([…]), proptastic::thread([…]), proptastic::thread([…])]`, or a
    /// `proptastic::task(…)` for each task, the `first` only when steps went first; none when a
    /// step's arguments have no source form.
    pub(crate) fn source(&self) -> Option<Form> {
        let mut parts = Vec::new();
        if !self.first.is_empty() {
            parts.push(part("proptastic::first(", &self.first)?);
        }
        let word = format!("proptastic::{}(", self.on.one());
        for steps in &self.threads {
            parts.push(part(&word, steps)?);
        }
        Some(Form::call("[", parts, "]"))
    }
}

/// `thread([step(…), …])`, or none when a step has no source form.
fn part(word: &str, steps: &[Said]) -> Option<Form> {
    let steps = steps
        .iter()
        .map(|said| said.source.clone())
        .collect::<Option<Vec<Form>>>()?;
    Some(Form::call(word, vec![Form::call("[", steps, "]")], ")"))
}

/// The locks in an interleaving, as few lines as say them: a lock taken and let go with nothing
/// between is one line, `locks and unlocks "account"`; and where the schedule named one lock in
/// all, a column names it the first time, then says `locks`, `unlocks`, as it can only be that
/// one (decision 111), but for the lock a panic poisoned. With two or more, every line names its
/// lock.
fn compacted(events: &[Event], one_lock: bool) -> Vec<Event> {
    let mut out = Vec::new();
    let mut named: BTreeMap<usize, BTreeSet<String>> = BTreeMap::new();
    let mut index = 0;
    while index < events.len() {
        let event = &events[index];
        index += 1;
        let Event::Held { thread, verb, lock } = event else {
            out.push(event.clone());
            continue;
        };
        let mut verb = *verb;
        if events.get(index).is_some_and(|next| lets_go(event, next)) {
            verb = "locks and unlocks";
            index += 1;
        }
        let first = named.entry(*thread).or_default().insert(lock.clone());
        // A poisoned lock is always named: a failure says which lock its panic poisoned (D5).
        let text = if !one_lock || first || verb == POISONS {
            format!("{verb} {lock}")
        } else {
            verb.to_string()
        };
        out.push(Event::Detail {
            thread: *thread,
            text,
        });
    }
    out
}

/// Whether `next` lets go at once, on the same thread, the lock `event` took.
fn lets_go(event: &Event, next: &Event) -> bool {
    match (event, next) {
        (
            Event::Held {
                thread,
                verb: "locks",
                lock,
            },
            Event::Held {
                thread: other,
                verb: "unlocks",
                lock: let_go,
            },
        ) => thread == other && lock == let_go,
        _ => false,
    }
}

/// `thread 1`, `task 1`, or past the `steps` threads or tasks that take steps, a task they spawned,
/// `spawned 1`.
pub(crate) fn header(on: On, thread: usize, steps: usize) -> String {
    match thread.checked_sub(steps) {
        Some(spawned) => format!("spawned {}", spawned + 1),
        None => format!("{} {}", on.one(), thread + 1),
    }
}

/// Each thread's header over its column, the first `steps` those that take steps.
fn headers(on: On, widths: &[usize], steps: usize) -> String {
    let mut line = String::new();
    for (thread, width) in widths.iter().enumerate() {
        let header = header(on, thread, steps);
        line.push_str(&header);
        if thread + 1 < widths.len() {
            line.push_str(&" ".repeat(width - header.chars().count()));
            line.push_str(GAP);
        }
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(shown: &str, source: Option<&str>) -> Said {
        Said {
            shown: Form::text(shown),
            source: source.map(Form::text),
            by_name: true,
            uses: None,
            plain: None,
        }
    }

    fn held(thread: usize, verb: &'static str, lock: &str) -> Event {
        Event::Held {
            thread,
            verb,
            lock: lock.into(),
        }
    }

    fn detail(thread: usize, text: &str) -> Event {
        Event::Detail {
            thread,
            text: text.into(),
        }
    }

    fn started(thread: usize, number: usize) -> Event {
        Event::Started { thread, number }
    }

    /// The deadlock the guide shows: two moves that take their books in opposite orders.
    fn deadlock() -> Interleaving {
        Interleaving {
            events: vec![
                started(0, 1),
                held(0, "locks", "\"London\""),
                detail(0, "paused before it takes \"NewYork\""),
                started(1, 1),
                held(1, "locks", "\"NewYork\""),
                detail(1, "waits for \"London\""),
                detail(0, "waits for \"NewYork\""),
            ],
            first: Vec::new(),
            threads: vec![
                vec![said(
                    "move(\"London\", \"NewYork\", 1)",
                    Some("proptastic::step(\"move\", 1)"),
                )],
                vec![said(
                    "move(\"NewYork\", \"London\", 1)",
                    Some("proptastic::step(\"move\", 2)"),
                )],
            ],
            locks: 2,
            line: None,
            key: Some("deadlock".into()),
            on: On::Threads,
        }
    }

    #[test]
    fn each_thread_is_a_column_time_going_down() {
        assert_eq!(
            deadlock().text(),
            "thread 1                                thread 2\n\
             1. move(\"London\", \"NewYork\", 1)\n     \
             locks \"London\"\n     \
             paused before it takes \"NewYork\"\n                                        \
             1. move(\"NewYork\", \"London\", 1)\n                                             \
             locks \"NewYork\"\n                                             \
             waits for \"London\"\n     \
             waits for \"NewYork\""
        );
    }

    #[test]
    fn the_pin_is_a_thread_for_each_thread_after_the_first_steps() {
        let mut interleaving = deadlock();
        assert_eq!(
            interleaving.source().unwrap().flat(),
            "[proptastic::thread([proptastic::step(\"move\", 1)]), proptastic::thread([proptastic::step(\"move\", 2)])]"
        );
        interleaving.first = vec![said("open()", Some("proptastic::step(\"open\", ())"))];
        assert_eq!(
            interleaving.source().unwrap().flat(),
            "[proptastic::first([proptastic::step(\"open\", ())]), proptastic::thread([proptastic::step(\"move\", 1)]), proptastic::thread([proptastic::step(\"move\", 2)])]"
        );
        let shown = interleaving.shown();
        assert_eq!(
            shown.pin(200).unwrap(),
            format!(".example({})", interleaving.source().unwrap().flat())
        );
        let tasks = Interleaving {
            on: On::Tasks,
            ..interleaving.clone()
        };
        assert_eq!(
            tasks.source().unwrap().flat(),
            "[proptastic::first([proptastic::step(\"open\", ())]), proptastic::task([proptastic::step(\"move\", 1)]), proptastic::task([proptastic::step(\"move\", 2)])]"
        );
        assert!(tasks.text().contains("\ntask 1 "), "{}", tasks.text());
        interleaving.threads[1][0].source = None;
        assert_eq!(interleaving.source(), None);
        interleaving.first[0].source = None;
        assert_eq!(interleaving.source(), None);
    }

    #[test]
    fn the_first_steps_are_numbered_above_the_columns() {
        let mut interleaving = deadlock();
        interleaving.first = vec![said("open()", None), said("pay(1)", None)];
        let text = interleaving.text();
        assert!(
            text.starts_with("first\n1. open()\n2. pay(1)\nthread 1 "),
            "{text}"
        );
        interleaving.events.clear();
        assert_eq!(interleaving.text(), "first\n1. open()\n2. pay(1)");
    }

    #[test]
    fn one_lock_is_named_the_first_time_a_column_holds_it() {
        let events = [
            held(0, "locks", "\"a\""),
            held(0, "unlocks", "\"a\""),
            held(1, "locks", "\"a\""),
            detail(1, "paused"),
            held(1, "unlocks", "\"a\""),
            held(0, "locks", "\"a\""),
            held(1, "locks", "\"a\""),
            held(0, "unlocks", "\"a\""),
            held(1, "poisons", "\"a\""),
        ];
        let texts = |one_lock| -> Vec<String> {
            compacted(&events, one_lock)
                .into_iter()
                .map(|event| match event {
                    Event::Detail { thread, text } => format!("{thread}: {text}"),
                    other => panic!("{other:?}"),
                })
                .collect()
        };
        assert_eq!(
            texts(true),
            [
                "0: locks and unlocks \"a\"",
                "1: locks \"a\"",
                "1: paused",
                "1: unlocks",
                "0: locks",
                "1: locks",
                "0: unlocks",
                "1: poisons \"a\""
            ]
        );
        assert_eq!(
            texts(false),
            [
                "0: locks and unlocks \"a\"",
                "1: locks \"a\"",
                "1: paused",
                "1: unlocks \"a\"",
                "0: locks \"a\"",
                "1: locks \"a\"",
                "0: unlocks \"a\"",
                "1: poisons \"a\""
            ]
        );
    }

    #[test]
    fn with_two_locks_every_line_names_its_lock() {
        let interleaving = Interleaving {
            events: vec![
                started(0, 1),
                held(0, "locks", "\"a\""),
                held(0, "locks", "\"b\""),
                held(0, "unlocks", "\"b\""),
                held(0, "unlocks", "\"a\""),
            ],
            threads: vec![vec![said("both()", None)]],
            locks: 2,
            ..deadlock()
        };
        assert_eq!(
            interleaving.text(),
            "thread 1\n1. both()\n     locks \"a\"\n     locks and unlocks \"b\"\n     unlocks \"a\""
        );
        let one = Interleaving {
            events: vec![
                started(0, 1),
                held(0, "locks", "\"a\""),
                detail(0, "paused"),
                held(0, "unlocks", "\"a\""),
            ],
            locks: 1,
            ..interleaving
        };
        assert_eq!(
            one.text(),
            "thread 1\n1. both()\n     locks \"a\"\n     paused\n     unlocks"
        );
    }

    #[test]
    fn a_lock_let_go_is_one_line_only_on_its_own_thread_and_lock() {
        assert!(lets_go(&held(0, "locks", "a"), &held(0, "unlocks", "a")));
        assert!(!lets_go(&held(0, "locks", "a"), &held(1, "unlocks", "a")));
        assert!(!lets_go(&held(0, "locks", "a"), &held(0, "unlocks", "b")));
        assert!(!lets_go(&held(0, "unlocks", "a"), &held(0, "unlocks", "a")));
        assert!(!lets_go(&held(0, "locks", "a"), &held(0, "locks", "a")));
        assert!(!lets_go(&detail(0, "a"), &held(0, "unlocks", "a")));
    }

    #[test]
    fn how_a_step_ended_is_under_it() {
        let interleaving = Interleaving {
            events: vec![
                started(0, 1),
                Event::Ended {
                    thread: 0,
                    text: "skipped".into(),
                },
            ],
            threads: vec![vec![said("pay(1)", None)]],
            locks: 0,
            ..deadlock()
        };
        assert_eq!(interleaving.text(), "thread 1\n1. pay(1)\n   → skipped");
    }

    #[test]
    fn a_task_the_tasks_spawned_has_a_column_after_theirs() {
        let interleaving = Interleaving {
            events: vec![
                started(0, 1),
                detail(2, "spawned by task 1"),
                detail(0, "waits"),
            ],
            threads: vec![vec![said("add()", None)], Vec::new()],
            on: On::Tasks,
            ..deadlock()
        };
        assert_eq!(
            interleaving.text(),
            "task 1       task 2   spawned 1\n\
             1. add()\n                           \
             spawned by task 1\n     \
             waits"
        );
        assert_eq!(header(On::Threads, 1, 2), "thread 2");
        assert_eq!(header(On::Tasks, 3, 2), "spawned 2");
    }
}
