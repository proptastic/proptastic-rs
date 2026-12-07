//! The tests here that start a process or wait on the clock: the end-to-end tier, which the
//! unit tier skips (`cargo xtask tiers`).

use super::*;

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
    let error =
        Lock::take_within(&file, Duration::from_secs(60), Duration::from_millis(50)).unwrap_err();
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
