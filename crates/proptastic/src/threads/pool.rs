//! The threads steps run on, kept for the next schedule once one is over, as starting a thread for
//! each of up to 1,000 schedules a try would be slow. A thread that doesn't come back from a
//! schedule, stuck where proptastic can't see, isn't kept: it can't be stopped from outside, so it's
//! left running, and ends when it next comes back to a point.

use std::sync::Mutex;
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

/// The threads no schedule is using.
static IDLE: Mutex<Vec<Hand>> = Mutex::new(Vec::new());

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
pub(crate) fn hands(count: usize) -> Result<Vec<Hand>, String> {
    let mut hands: Vec<Hand> = {
        let mut idle = IDLE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let kept = idle.len().saturating_sub(count);
        idle.split_off(kept)
    };
    while hands.len() < count {
        hands.push(started()?);
    }
    Ok(hands)
}

/// The threads of a schedule that's over, kept for the next once each one's job has ended, waiting
/// at most `wait` for each; the thread at `stuck` isn't waited for, and none that doesn't come back
/// is kept: how many were.
pub(crate) fn kept(hands: Vec<Hand>, stuck: Option<usize>, wait: Duration) -> usize {
    let back: Vec<Hand> = hands
        .into_iter()
        .enumerate()
        .filter(|(thread, hand)| Some(*thread) != stuck && hand.back(wait))
        .map(|(_, hand)| hand)
        .collect();
    let count = back.len();
    IDLE.lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .extend(back);
    count
}

/// A new thread, waiting for jobs until its hand is dropped.
fn started() -> Result<Hand, String> {
    let (jobs, given) = channel::<Job>();
    let (said, over) = channel();
    thread::Builder::new()
        .name("proptastic steps".to_string())
        .spawn(move || {
            while let Ok(job) = given.recv() {
                job();
                if said.send(()).is_err() {
                    break;
                }
            }
        })
        .map_err(|error| {
            format!("proptastic: couldn't start a thread to take steps on: {error}")
        })?;
    Ok(Hand { jobs, over })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thread_is_kept_for_the_next_schedule_once_its_job_is_over() {
        let hands = hands(2).unwrap();
        let (told, heard) = channel();
        for (thread, hand) in hands.iter().enumerate() {
            let told = told.clone();
            hand.give(Box::new(move || told.send(thread).unwrap()));
        }
        let mut heard: Vec<usize> = (0..2).map(|_| heard.recv().unwrap()).collect();
        heard.sort_unstable();
        assert_eq!(heard, [0, 1]);
        assert_eq!(kept(hands, None, Duration::from_secs(5)), 2);
    }

    #[test]
    fn a_thread_that_doesn_t_come_back_isn_t_kept() {
        let (release, wait) = channel::<()>();
        let stuck = started().unwrap();
        stuck.give(Box::new(move || {
            let _ = wait.recv();
        }));
        let quick = started().unwrap();
        quick.give(Box::new(|| {}));
        assert_eq!(kept(vec![quick, stuck], None, Duration::from_millis(50)), 1);
        release.send(()).unwrap();
        let skipped = started().unwrap();
        assert_eq!(kept(vec![skipped], Some(0), Duration::from_secs(5)), 0);
    }
}
