use super::*;

#[test]
fn a_pool_numbers_each_name_s_values_in_the_order_kept() {
    let pool = Pool::default();
    let accounts = crate::handles::<u32>("account");
    let branches = crate::handles::<String>("branch");
    let ((), kept) = pool.taking(|| {
        accounts.keep(7);
        branches.keep("north".to_string());
        accounts.keep(9);
    });
    assert_eq!(
        kept,
        [
            handle("account", 1),
            handle("branch", 1),
            handle("account", 2)
        ]
    );
    let ((), again) = pool.taking(|| ());
    assert_eq!(again, []);
    assert_eq!(pool.live("account"), [1, 2]);
    assert_eq!(pool.live("nothing"), Vec::<usize>::new());
    assert_eq!(pool.value::<u32>(&handle("account", 2)), Some(9));
    assert_eq!(
        pool.value::<String>(&handle("branch", 1)),
        Some("north".to_string())
    );
    for missing in [
        handle("account", 0),
        handle("account", 3),
        handle("other", 1),
    ] {
        assert_eq!(pool.value::<u32>(&missing), None, "{missing:?}");
    }
}

#[test]
fn dropping_a_value_drops_each_handle_holding_one_equal_to_it() {
    let pool = Pool::default();
    let accounts = crate::handles::<u32>("account");
    pool.taking(|| {
        for value in [7, 8, 7] {
            accounts.keep(value);
        }
        accounts.drop(&7);
        crate::handles::<u32>("other").drop(&8);
    });
    assert_eq!(pool.live("account"), [2]);
    assert_eq!(pool.value::<u32>(&handle("account", 1)), None);
    assert_eq!(pool.value::<u32>(&handle("account", 2)), Some(8));
}

#[test]
fn a_pool_is_the_current_one_only_while_a_step_is_taken() {
    let pool = Pool::default();
    let outer = Pool::default();
    let accounts = crate::handles::<u8>("account");
    outer.taking(|| {
        pool.taking(|| accounts.keep(1));
        accounts.keep(2);
    });
    assert_eq!(pool.live("account"), [1]);
    assert_eq!(outer.live("account"), [1]);
    assert_eq!(outer.value::<u8>(&handle("account", 1)), Some(2));
    assert!(Pool::current().is_none());
}

#[test]
fn a_waiting_step_s_pool_is_the_thread_s_only_while_it_s_polled() {
    let pool = Pool::default();
    let accounts = crate::handles::<u8>("account");
    let mut taking = pool.taking_polls();
    let mut polls = 0;
    let step = std::future::poll_fn(|cx| {
        polls += 1;
        accounts.keep(polls);
        if polls == 2 {
            return std::task::Poll::Ready(());
        }
        cx.waker().wake_by_ref();
        std::task::Poll::Pending
    });
    {
        let mut step = std::pin::pin!(crate::checker::within(&mut taking, step));
        assert!(crate::checker::polled_once(step.as_mut()).is_pending());
        // Between two polls the pool is put away: what another task keeps goes nowhere.
        assert!(Pool::current().is_none());
        accounts.keep(9);
        assert!(crate::checker::polled_once(step.as_mut()).is_ready());
    }
    assert_eq!(taking.kept(), [handle("account", 1), handle("account", 2)]);
    assert_eq!(pool.value::<u8>(&handle("account", 2)), Some(2));
    assert!(Pool::current().is_none());
}

#[test]
fn a_handle_shows_as_its_name_and_number_and_pins_as_its_call_or_reference() {
    let kept = handle("account", 2);
    assert_eq!(kept.shown().flat(), "account2");
    assert_eq!(
        kept.pinned().unwrap().flat(),
        "proptastic::handle(\"account\", 2)"
    );
    let (written, used) = referencing(&["account"], || kept.pinned().unwrap().flat());
    assert_eq!((written.as_str(), used), ("account(2)", true));
    let (written, used) = referencing(&["branch"], || kept.pinned().unwrap().flat());
    assert_eq!(
        (written.as_str(), used),
        ("proptastic::handle(\"account\", 2)", false)
    );
    assert_eq!(
        kept.pinned().unwrap().flat(),
        "proptastic::handle(\"account\", 2)"
    );
}

#[test]
fn a_word_starts_with_a_letter_and_ends_with_no_digit() {
    for word in ["a", "account", "Account_2b", "a_"] {
        assert!(is_word(word), "{word}");
    }
    for not in ["", "2a", "a2", "_a", "a b", "é"] {
        assert!(!is_word(not), "{not}");
    }
}
