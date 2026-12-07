use std::panic::{AssertUnwindSafe, catch_unwind};

use super::*;
use crate::domains::{replayed, sampled};
use crate::{booleans, integers, lists, strings};

/// What `.named(label)` panics with.
fn refused(label: &str) -> String {
    let named = catch_unwind(AssertUnwindSafe(|| {
        integers::<u8>().named(label);
    }));
    let panicked = named.unwrap_err();
    panicked
        .downcast_ref::<String>()
        .cloned()
        .unwrap_or_default()
}

#[test]
fn a_label_that_would_break_the_comment_or_the_line_is_refused() {
    assert_eq!(
        refused(""),
        "proptastic: a draw's name can't be empty: give .named(…) a label"
    );
    assert_eq!(
        refused("a */ b"),
        "proptastic: a draw's name can't hold */, which would end a comment in the pin line: a */ b"
    );
    assert_eq!(
        refused("a /* b"),
        "proptastic: a draw's name can't hold /*, which would open a comment in the pin line: a /* b"
    );
    for (label, said) in [
        ("two\nlines", "two\\nlines"),
        ("a\rb", "a\\rb"),
        ("a\u{85}b", "a\\u{85}b"),
        ("a\u{2028}b", "a\\u{2028}b"),
        ("a\u{2029}b", "a\\u{2029}b"),
    ] {
        assert_eq!(
            refused(label),
            format!("proptastic: a draw's name is one line: {said}"),
            "{said}"
        );
    }
}

#[test]
fn any_other_label_is_taken_its_unseen_characters_escaped() {
    for label in [
        "amount in cents",
        "*",
        "/",
        "a* /",
        "a/ *",
        "\\u002a/",
        "größe",
        "a\tb",
    ] {
        let named = strings().named(label);
        let shown = named.labels();
        assert_eq!(shown.len(), 1);
        assert!(shown[0].is_some(), "{label}");
    }
    assert_eq!(
        integers::<u8>().named("a\u{202e}b").labels(),
        [Some("a\\u{202e}b".to_string())]
    );
    assert_eq!(
        integers::<u8>().named("\\u002a/").labels(),
        [Some("\\u002a/".to_string())]
    );
}

#[test]
fn a_label_draws_as_its_domain_does() {
    for seed in 0..20 {
        assert_eq!(
            sampled(lists(integers::<u8>()).named("bytes"), seed, 10),
            sampled(lists(integers::<u8>()), seed, 10)
        );
    }
    let labelled = integers::<u8>().edges([7]).named("n");
    assert_eq!(
        labelled.plain_choices(&7),
        integers::<u8>().edges([7]).plain_choices(&7)
    );
    assert_eq!(labelled.weight(), 1);
    assert!(!labelled.several());
    assert_eq!(labelled.draws(), 1);
    assert_eq!(
        replayed(&labelled, "1/1 3/255"),
        replayed(integers::<u8>().edges([7]), "1/1 3/255")
    );
}

#[test]
fn the_last_label_wins_and_the_wrappers_keep_it() {
    let n = || integers::<u8>().named("first");
    assert_eq!(n().named("second").labels(), [Some("second".to_string())]);
    assert_eq!(n().edges([1]).labels(), [Some("first".to_string())]);
    let written = n().written_as(|n| n.to_string());
    assert_eq!(written.labels(), [Some("first".to_string())]);
    assert_eq!(Domain::<u8>::labels(&&written), [Some("first".to_string())]);
    let boxed: Box<dyn Domain<u8>> = Box::new(n());
    assert_eq!(boxed.labels(), [Some("first".to_string())]);
    assert_eq!(n().map(u16::from).labels(), [None]);
    assert_eq!(n().filter(|_| true).labels(), [None]);
    assert_eq!(integers::<u8>().labels(), [None]);
}

#[test]
fn a_tuple_s_parts_keep_their_own_labels() {
    let parts = crate::IntoDomain::into_domain((n_named(), booleans(), strings().named("s")));
    assert_eq!(
        parts.labels(),
        [Some("n".to_string()), None, Some("s".to_string())]
    );
    let whole = parts.named("all");
    assert_eq!(
        whole.labels(),
        [Some("n".to_string()), None, Some("s".to_string())]
    );
    assert!(whole.several());
    assert_eq!(whole.draws(), 3);
}

fn n_named() -> impl Domain<u8> {
    integers::<u8>().named("n")
}
