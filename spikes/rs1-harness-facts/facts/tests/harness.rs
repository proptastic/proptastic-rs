//! The integration-test side of RS1's probes.

use harness_facts::{Checks, place, property, quietly, record};

#[test]
fn a_top_level_test() {
    record("top_level", "");
}

mod nested {
    mod deeper {
        #[test]
        fn a_nested_test() {
            harness_facts::record("nested", "");
        }
    }
}

#[test]
fn a_thread_the_test_spawns() {
    std::thread::spawn(|| record("spawned_unnamed", ""))
        .join()
        .unwrap();
    std::thread::Builder::new()
        .name("mine".into())
        .spawn(|| record("spawned_named", ""))
        .unwrap()
        .join()
        .unwrap();
}

#[test]
#[should_panic(expected = "on purpose")]
fn a_should_panic_test() {
    record("should_panic", "");
    panic!("on purpose");
}

#[test]
fn track_caller_through_the_chain() {
    let made_line = line!() + 2;
    #[rustfmt::skip]
    let (made, checked) = property()
        .tries(5)
        .check(|_| {});
    let checked_line = made_line + 2;
    record(
        "track_caller_chain",
        &format!(
            "made={} want_line={made_line} checked={} want_line={checked_line}",
            place(made),
            place(checked)
        ),
    );

    let helper_line = line!() + 1;
    let (_, through_helper) = property().check_through_helper(|_| {});
    record(
        "track_caller_helper",
        &format!("checked={} want_line={helper_line}", place(through_helper)),
    );

    let made = property();
    let direct_line = line!() + 1;
    let direct = made.checked_at();
    let as_dyn: &dyn Checks = &made;
    let dyn_line = line!() + 1;
    let through_dyn = as_dyn.checked_at();
    record(
        "track_caller_trait",
        &format!(
            "static={} want_line={direct_line} dyn={} want_line={dyn_line}",
            place(direct),
            place(through_dyn)
        ),
    );

    macro_rules! a_users_macro {
        () => {
            property().check(|_| {})
        };
    }
    let macro_line = line!() + 1;
    let (_, through_macro) = a_users_macro!();
    record(
        "track_caller_macro",
        &format!("checked={} want_line={macro_line}", place(through_macro)),
    );
}

/// Panics quietly many times while `a_loud_panic_beside_it` panics once on another thread: only
/// the loud one may be printed.
#[test]
fn quiet_panics_beside_a_loud_one() {
    for _ in 0..500 {
        let caught = quietly(|| panic!("QUIET-PANIC"));
        assert!(caught.is_err());
    }
    let inner = quietly(|| {
        std::thread::spawn(|| panic!("QUIET-ON-ANOTHER-THREAD"))
            .join()
            .is_err()
    });
    record("quiet_hook", &format!("spawned_inside_caught={inner:?}"));
}

#[test]
fn a_loud_panic_beside_it() {
    if std::env::var_os("FACTS_LOUD").is_some() {
        for _ in 0..50 {
            let _ = quietly(|| panic!("QUIET-PANIC"));
        }
        panic!("LOUD-PANIC");
    }
}
