use super::{Compare, Kept, MOST};

fn compare(width: u8, constant: bool, left: u64, right: u64) -> Compare {
    Compare {
        width,
        constant,
        left,
        right,
    }
}

#[test]
fn nothing_is_kept_until_armed() {
    let kept = Kept::new();

    kept.keep(compare(4, true, 1, 2));

    assert!(!kept.armed());
    assert_eq!(kept.take(), []);
}

#[test]
fn armed_each_comparison_is_kept_in_order_with_its_kind() {
    let kept = Kept::new();
    kept.arm(true);

    kept.keep(compare(4, true, 0xCAFE_F00D, 7));
    kept.keep(compare(8, false, u64::MAX, 0));
    kept.keep(compare(1, true, 0x7f, 0x80));

    assert!(kept.armed());
    assert_eq!(
        kept.take(),
        [
            compare(4, true, 0xCAFE_F00D, 7),
            compare(8, false, u64::MAX, 0),
            compare(1, true, 0x7f, 0x80),
        ]
    );
}

#[test]
fn a_take_starts_again() {
    let kept = Kept::new();
    kept.arm(true);
    kept.keep(compare(2, false, 1, 2));

    let _ = kept.take();
    kept.keep(compare(2, false, 3, 4));

    assert_eq!(kept.take(), [compare(2, false, 3, 4)]);
    assert_eq!(kept.take(), []);
}

#[test]
fn only_the_first_64_are_kept() {
    let kept = Kept::new();
    kept.arm(true);

    for left in 0..100 {
        kept.keep(compare(8, false, left, 0));
    }

    let taken = kept.take();
    assert_eq!(taken.len(), MOST);
    assert_eq!(taken.last(), Some(&compare(8, false, 63, 0)));
}

#[test]
fn arming_or_disarming_forgets_what_was_kept() {
    let kept = Kept::new();
    kept.arm(true);
    kept.keep(compare(4, false, 1, 2));

    kept.arm(true);

    assert_eq!(kept.take(), []);
    kept.keep(compare(4, false, 1, 2));
    kept.arm(false);
    kept.keep(compare(4, false, 3, 4));
    assert_eq!(kept.take(), []);
}

#[test]
fn a_switch_is_each_case_compared_with_the_value() {
    let kept = Kept::new();
    kept.arm(true);

    kept.switch(5, 32, &[1, 2, 16]);

    assert_eq!(
        kept.take(),
        [
            compare(4, true, 1, 5),
            compare(4, true, 2, 5),
            compare(4, true, 16, 5),
        ]
    );
}
