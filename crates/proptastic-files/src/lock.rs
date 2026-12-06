//! A lock between processes, and between threads of one, on a file that every test process shares:
//! the manifest, which nextest's processes, and libtest's threads, write at once (the `files`
//! binding, E4).
//!
//! The lock is a file of its own, made with `create_new`, which the system makes for one caller
//! only, and removed when the lock is dropped. std's `File::lock` would be a system lock that a
//! process's end releases, but it is Rust 1.89's, past the library's 1.85; a lock in a crate would
//! be unsafe code or a dependency for one call. So the one thing a lock file can't do by itself,
//! go away when its process is killed while holding it, is done by age: a lock older than
//! [`STALE`] is a dead process's, and is removed. Holding it is reading and writing one small
//! file, a few milliseconds, so a live holder is never that old.

use std::fs::OpenOptions;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use crate::Error;

/// How old a lock is when its holder must have died.
pub(crate) const STALE: Duration = Duration::from_secs(10);

/// How long to wait for a lock before giving up on it: longer than a stale lock takes to go.
const PATIENCE: Duration = Duration::from_secs(30);

/// The pause between two tries.
const PAUSE: Duration = Duration::from_millis(1);

/// A lock held, released when dropped.
#[derive(Debug)]
pub(crate) struct Lock {
    file: PathBuf,
}

impl Lock {
    /// Takes the lock `file`, waiting while another holds it, and removing it once it's stale.
    pub(crate) fn take(file: &Path) -> Result<Self, Error> {
        Self::take_within(file, STALE, PATIENCE)
    }

    /// [`Lock::take`], a lock `stale` old taken as a dead process's, giving up after `patience`.
    pub(crate) fn take_within(
        file: &Path,
        stale: Duration,
        patience: Duration,
    ) -> Result<Self, Error> {
        let began = Instant::now();
        loop {
            match OpenOptions::new().write(true).create_new(true).open(file) {
                Ok(_) => {
                    return Ok(Self {
                        file: file.to_path_buf(),
                    });
                }
                Err(error) if held(error.kind(), cfg!(windows)) => {}
                Err(error) => return Err(Error::new(file, error.to_string())),
            }
            if older_than(file, stale) {
                // Its holder died: a removal that fails, as when another waiter removed it first,
                // just means trying again.
                let _ = std::fs::remove_file(file);
                continue;
            }
            if began.elapsed() > patience {
                return Err(Error::new(
                    file,
                    format!("is held, and has been for over {}s", patience.as_secs()),
                ));
            }
            std::thread::sleep(PAUSE);
        }
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        // A lock that can't be removed is removed as stale by the next process that wants it.
        let _ = std::fs::remove_file(&self.file);
    }
}

/// Whether making the lock failed with `kind` because another holds it. On Windows, a lock its
/// holder has just removed lingers until the last handle on it closes, and making it again then is
/// refused as access denied, not as there already: so there that's held too.
fn held(kind: ErrorKind, windows: bool) -> bool {
    kind == ErrorKind::AlreadyExists || (windows && kind == ErrorKind::PermissionDenied)
}

/// Whether `file` was last written more than `age` ago; not when it's gone, or its time can't be
/// read.
fn older_than(file: &Path, age: Duration) -> bool {
    std::fs::metadata(file)
        .and_then(|metadata| metadata.modified())
        .ok()
        .and_then(|written| SystemTime::now().duration_since(written).ok())
        .is_some_and(|since| since > age)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("proptastic-lock-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_lock_is_a_file_while_it_is_held() {
        let dir = scratch("held");
        let file = dir.join("properties.lock");
        let lock = Lock::take(&file).unwrap();
        assert!(file.is_file());
        drop(lock);
        assert!(!file.exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Holds the lock a moment, counting the holders inside it and the most there have been.
    fn hold(file: &Path, inside: &AtomicUsize, most: &AtomicUsize) {
        let _lock = Lock::take(file).unwrap();
        let now = inside.fetch_add(1, Ordering::SeqCst) + 1;
        most.fetch_max(now, Ordering::SeqCst);
        std::thread::sleep(Duration::from_micros(100));
        inside.fetch_sub(1, Ordering::SeqCst);
    }

    #[test]
    fn one_holder_at_a_time() {
        let dir = scratch("turns");
        let file = Arc::new(dir.join("properties.lock"));
        let inside = Arc::new(AtomicUsize::new(0));
        let most = Arc::new(AtomicUsize::new(0));
        let threads: Vec<_> = (0..8)
            .map(|_| {
                let (file, inside, most) = (file.clone(), inside.clone(), most.clone());
                std::thread::spawn(move || (0..20).for_each(|_| hold(&file, &inside, &most)))
            })
            .collect();
        for thread in threads {
            thread.join().unwrap();
        }
        assert_eq!(most.load(Ordering::SeqCst), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_stale_lock_is_a_dead_holder_s_and_is_taken() {
        let dir = scratch("stale");
        let file = dir.join("properties.lock");
        std::fs::write(&file, "").unwrap();
        std::thread::sleep(Duration::from_millis(30));
        let lock = Lock::take_within(&file, Duration::from_millis(20), Duration::from_secs(5));
        assert!(lock.is_ok());
        drop(lock);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_fresh_lock_is_waited_for_then_given_up_on() {
        let dir = scratch("patience");
        let file = dir.join("properties.lock");
        let held = Lock::take(&file).unwrap();
        let began = Instant::now();
        let error = Lock::take_within(&file, Duration::from_secs(60), Duration::from_millis(50))
            .unwrap_err();
        assert!(began.elapsed() >= Duration::from_millis(50));
        assert!(began.elapsed() < Duration::from_secs(5));
        assert_eq!(error.file, file);
        assert_eq!(error.problem, "is held, and has been for over 0s");
        drop(held);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_lock_where_none_can_be_made_is_an_error() {
        let dir = scratch("nowhere");
        let error = Lock::take(&dir.join("no-such-dir").join("properties.lock")).unwrap_err();
        assert_eq!(error.file, dir.join("no-such-dir").join("properties.lock"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_lock_is_held_when_it_is_there_or_on_windows_going() {
        assert!(held(ErrorKind::AlreadyExists, false));
        assert!(held(ErrorKind::AlreadyExists, true));
        assert!(held(ErrorKind::PermissionDenied, true));
        assert!(!held(ErrorKind::PermissionDenied, false));
        assert!(!held(ErrorKind::NotFound, true));
    }

    #[test]
    fn only_a_file_written_long_enough_ago_is_older() {
        let dir = scratch("age");
        let file = dir.join("a");
        assert!(!older_than(&file, Duration::ZERO));
        std::fs::write(&file, "").unwrap();
        assert!(!older_than(&file, Duration::from_secs(60)));
        std::thread::sleep(Duration::from_millis(5));
        assert!(older_than(&file, Duration::from_millis(1)));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
