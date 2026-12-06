//! The threads steps run on, kept for the next schedule once one is over, as starting a thread for
//! each of up to 1,000 schedules a try would be slow. Each thread that runs schedules keeps its own,
//! so a test's threads go when it does. A thread that doesn't come back from a schedule, stuck where
//! proptastic can't see, isn't kept: it can't be stopped from outside, so it's left running, and
//! ends when it next comes back to a point.

use std::cell::RefCell;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::Duration;

/// What a thread runs for one schedule.
pub(crate) type Job = Box<dyn FnOnce() + Send>;

/// A thread waiting for a schedule's job: where to send it, and where it says the job is over.
pub(crate) struct Hand {
    jobs: Sender<Job>,
    over: Receiver<()>,
}

thread_local! {
    /// The threads no schedule run from this thread is using.
    static IDLE: RefCell<Vec<Hand>> = const { RefCell::new(Vec::new()) };
}

impl Hand {
    /// Runs `job` on this thread.
    pub(crate) fn give(&self, job: Job) {
        // A thread whose job unwound past its catch would be gone; then the schedule finds it
        // stuck, as no point is reached.
        let _ = self.jobs.send(job);
    }

    /// Whether the job it was given ended within `wait`.
    fn back(&self, wait: Duration) -> bool {
        self.over.recv_timeout(wait).is_ok()
    }
}

/// `count` threads for a schedule: idle ones, then new ones.
pub(crate) fn hands(count: usize) -> Vec<Hand> {
    let mut hands = IDLE.with(|idle| {
        let mut idle = idle.borrow_mut();
        let kept = idle.len().saturating_sub(count);
        idle.split_off(kept)
    });
    hands.extend((hands.len()..count).map(|_| started()));
    hands
}

/// The threads of a schedule that's over, kept for the next once each one's job has ended, waiting
/// at most `wait` for each; the thread at `stuck` isn't waited for, and none that doesn't come back
/// is kept.
pub(crate) fn kept(hands: Vec<Hand>, stuck: Option<usize>, wait: Duration) {
    let back = hands
        .into_iter()
        .enumerate()
        .filter(|(thread, hand)| Some(*thread) != stuck && hand.back(wait))
        .map(|(_, hand)| hand);
    IDLE.with(|idle| idle.borrow_mut().extend(back));
}

/// How many threads are kept for the next schedule run from this thread.
#[cfg(test)]
pub(crate) fn idle() -> usize {
    IDLE.with(|idle| idle.borrow().len())
}

/// A new thread, waiting for jobs until its hand is dropped.
fn started() -> Hand {
    let (jobs, given) = channel::<Job>();
    let (said, over) = channel();
    thread::spawn(move || {
        while let Ok(job) = given.recv() {
            job();
            if said.send(()).is_err() {
                break;
            }
        }
    });
    Hand { jobs, over }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thread_is_kept_for_the_next_schedule_once_its_job_is_over() {
        let hands = hands(2);
        let (told, heard) = channel();
        for (thread, hand) in hands.iter().enumerate() {
            let told = told.clone();
            hand.give(Box::new(move || {
                told.send((thread, thread::current().id())).unwrap();
            }));
        }
        let mut first: Vec<_> = (0..2).map(|_| heard.recv().unwrap()).collect();
        first.sort_by_key(|(thread, _)| *thread);
        kept(hands, None, Duration::from_secs(5));
        assert_eq!(idle(), 2);
        let again = super::hands(1);
        assert_eq!(idle(), 1);
        again[0].give(Box::new(move || {
            told.send((0, thread::current().id())).unwrap();
        }));
        let (_, id) = heard.recv().unwrap();
        assert_eq!(id, first[1].1);
    }

    #[test]
    fn a_thread_that_doesn_t_come_back_isn_t_kept() {
        let (release, wait) = channel::<()>();
        let stuck = started();
        stuck.give(Box::new(move || {
            let _ = wait.recv();
        }));
        let quick = started();
        quick.give(Box::new(|| {}));
        kept(vec![quick, stuck], None, Duration::from_millis(50));
        assert_eq!(idle(), 1);
        release.send(()).unwrap();
        kept(vec![started()], Some(0), Duration::from_secs(5));
        assert_eq!(idle(), 1);
    }
}
