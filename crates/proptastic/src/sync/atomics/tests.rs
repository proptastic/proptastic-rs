use super::*;
use crate::threads::schedule::alone;

#[test]
fn off_a_schedule_a_number_is_std_s() {
    let count = AtomicU64::new(5);
    assert_eq!(count.load(Ordering::SeqCst), 5);
    count.store(6, Ordering::SeqCst);
    assert_eq!(count.swap(7, Ordering::SeqCst), 6);
    let swapped = count.compare_exchange(7, 8, Ordering::SeqCst, Ordering::SeqCst);
    assert_eq!(swapped, Ok(7));
    let refused = count.compare_exchange(7, 9, Ordering::SeqCst, Ordering::SeqCst);
    assert_eq!(refused, Err(8));
    let mut weak = count.compare_exchange_weak(8, 9, Ordering::SeqCst, Ordering::SeqCst);
    while weak.is_err() {
        weak = count.compare_exchange_weak(8, 9, Ordering::SeqCst, Ordering::SeqCst);
    }
    assert_eq!(count.fetch_add(3, Ordering::SeqCst), 9);
    assert_eq!(count.fetch_sub(2, Ordering::SeqCst), 12);
    assert_eq!(count.fetch_max(20, Ordering::SeqCst), 10);
    assert_eq!(count.fetch_min(4, Ordering::SeqCst), 20);
    assert_eq!(count.fetch_and(6, Ordering::SeqCst), 4);
    assert_eq!(count.fetch_or(3, Ordering::SeqCst), 4);
    assert_eq!(count.fetch_xor(1, Ordering::SeqCst), 7);
    assert_eq!(count.fetch_nand(3, Ordering::SeqCst), 6);
    let halved = count.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |n| Some(n / 2));
    assert_eq!(halved, Ok(!2));
    let refused = count.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |_| None);
    assert_eq!(refused, Err(!2 / 2));
    assert_eq!(format!("{count:?}"), format!("{}", !2_u64 / 2));
    let mut count = AtomicU64::from(1);
    *count.get_mut() += 1;
    assert_eq!(count.into_inner(), 2);
    assert_eq!(AtomicU64::default().into_inner(), 0);
}

#[test]
fn off_a_schedule_a_bool_is_std_s() {
    let flag = AtomicBool::new(false);
    assert!(!flag.fetch_not(Ordering::SeqCst));
    assert!(flag.fetch_and(false, Ordering::SeqCst));
    assert!(!flag.fetch_or(true, Ordering::SeqCst));
    assert!(flag.fetch_xor(true, Ordering::SeqCst));
    assert!(!flag.fetch_nand(true, Ordering::SeqCst));
    assert!(flag.load(Ordering::SeqCst));
    fence(Ordering::SeqCst);
    assert!(AtomicBool::from(true).into_inner());
}

#[test]
fn every_whole_number_has_its_atomic() {
    assert_eq!(AtomicI8::new(-1).fetch_add(1, Ordering::SeqCst), -1);
    assert_eq!(AtomicI16::new(-1).fetch_add(1, Ordering::SeqCst), -1);
    assert_eq!(AtomicI32::new(-1).fetch_add(1, Ordering::SeqCst), -1);
    assert_eq!(AtomicI64::new(-1).fetch_add(1, Ordering::SeqCst), -1);
    assert_eq!(AtomicIsize::new(-1).fetch_add(1, Ordering::SeqCst), -1);
    assert_eq!(
        AtomicU8::new(u8::MAX).fetch_add(1, Ordering::SeqCst),
        u8::MAX
    );
    assert_eq!(AtomicU16::new(1).fetch_sub(1, Ordering::SeqCst), 1);
    assert_eq!(AtomicU32::new(1).fetch_sub(1, Ordering::SeqCst), 1);
    assert_eq!(AtomicUsize::new(1).fetch_sub(1, Ordering::SeqCst), 1);
}

#[test]
fn on_a_schedule_each_operation_is_a_point_named_by_its_place() {
    let line = line!() + 3;
    let (ran, said, _) = alone(|| {
        let count = AtomicU64::new(0);
        count.load(Ordering::SeqCst);
        count.store(1, Ordering::SeqCst);
        count.swap(2, Ordering::SeqCst);
        let _ = count.compare_exchange(2, 3, Ordering::SeqCst, Ordering::SeqCst);
        let _ = count.compare_exchange_weak(3, 4, Ordering::SeqCst, Ordering::SeqCst);
        let _ = count.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |n| Some(n + 1));
        count.fetch_and(7, Ordering::SeqCst);
        count.fetch_nand(7, Ordering::SeqCst);
        count.fetch_or(7, Ordering::SeqCst);
        count.fetch_xor(7, Ordering::SeqCst);
        count.fetch_add(1, Ordering::SeqCst);
        count.fetch_sub(1, Ordering::SeqCst);
        count.fetch_max(1, Ordering::SeqCst);
        count.fetch_min(1, Ordering::SeqCst);
        AtomicBool::new(false).fetch_not(Ordering::SeqCst);
        fence(Ordering::SeqCst);
    });
    assert!(ran.is_ok());
    let verbs = [
        "loads",
        "stores",
        "swaps",
        "compares and swaps",
        "compares and swaps",
        "updates",
        "ands",
        "nands",
        "ors",
        "xors",
        "adds",
        "subtracts",
        "takes the greater",
        "takes the lesser",
        "flips",
        "fences",
    ];
    let expected: Vec<String> = (0..)
        .zip(verbs)
        .map(|(at, verb)| format!("{verb} at tests.rs:{}", line + at))
        .collect();
    assert_eq!(said, expected);
}
