use super::*;

/// What `run` marks as a counted try, with `required` asked before it.
fn marked(required: Vec<(String, f64)>, run: impl FnOnce()) -> (Labels, Held) {
    let mut labels = Labels {
        required,
        ..Labels::default()
    };
    let mut marking = labels.marking();
    marking.swap();
    run();
    marking.swap();
    let held = labels.marked(marking);
    (labels, held)
}

#[test]
fn a_label_holds_if_it_held_at_any_mark_in_the_try() {
    let (_, held) = marked(Vec::new(), || {
        classify(false, "small");
        classify(true, "even");
        classify(true, "small");
        classify(false, "even");
        classify(false, "never");
    });
    let expected = vec![
        ("small".to_string(), true),
        ("even".to_string(), true),
        ("never".to_string(), false),
    ];
    assert_eq!(held, expected);
}

#[test]
fn outside_a_counted_try_nothing_is_marked() {
    classify(true, "outside");
    require(10, true, "outside");
    let (_, held) = marked(Vec::new(), || {});
    assert!(held.is_empty());
}

#[test]
fn a_try_inside_a_try_leaves_the_outer_one_s_marks() {
    let (_, held) = marked(Vec::new(), || {
        classify(true, "outer");
        let (_, inner) = marked(Vec::new(), || classify(true, "inner"));
        assert_eq!(inner, vec![("inner".to_string(), true)]);
        classify(true, "after");
    });
    let labels: Vec<&str> = held.iter().map(|(label, _)| label.as_str()).collect();
    assert_eq!(labels, ["outer", "after"]);
}

#[test]
fn require_marks_its_label_and_asks_its_share_once() {
    let (labels, held) = marked(Vec::new(), || {
        require(10, false, "full");
        require(10.0, true, "full");
        require(2.5, true, "rare");
    });
    assert_eq!(
        held,
        vec![("full".to_string(), true), ("rare".to_string(), true)]
    );
    assert_eq!(
        labels.required,
        vec![("full".to_string(), 10.0), ("rare".to_string(), 2.5)]
    );
}

/// What `run` panicked with.
fn panicked(run: impl FnOnce() + std::panic::UnwindSafe) -> String {
    let payload = std::panic::catch_unwind(run).unwrap_err();
    payload.downcast_ref::<String>().unwrap().clone()
}

#[test]
fn one_label_asks_for_one_share() {
    let asked = vec![("full".to_string(), 10.0)];
    let message = panicked(|| {
        let _ = marked(asked, || require(20, true, "full"));
    });
    assert_eq!(
        message,
        "proptastic: require(…) asked for \"full\" at 10% and at 20%: one share for each label"
    );
    let asked = vec![("full".to_string(), 10.0)];
    let (labels, _) = marked(asked, || require(10, true, "full"));
    assert_eq!(labels.required.len(), 1);
}

#[test]
fn a_share_is_above_0_and_at_most_100() {
    for refused in [0.0, -1.0, 100.5, f64::NAN] {
        let message = panicked(|| require(refused, true, "none"));
        assert_eq!(
            message,
            format!(
                "proptastic: require(…) needs a percent above 0 and at most 100, not {refused}"
            )
        );
    }
    require(100, true, "all");
    require(0.001, true, "a few");
}

#[test]
fn a_try_s_labels_are_counted_in_the_order_first_used() {
    let mut labels = Labels::default();
    labels.add(vec![("b".into(), true), ("a".into(), false)]);
    labels.add(vec![
        ("a".into(), true),
        ("c".into(), true),
        ("b".into(), true),
    ]);
    assert_eq!(labels.count("a"), 1);
    assert_eq!(labels.count("b"), 2);
    assert_eq!(labels.count("c"), 1);
    assert_eq!(labels.count("never"), 0);
    assert!(!labels.is_empty());
    assert!(Labels::default().is_empty());
    let order: Vec<&str> = labels.counts.iter().map(|(l, _)| l.as_str()).collect();
    assert_eq!(order, ["b", "a", "c"]);
    let recorded = labels.recorded();
    assert_eq!(recorded.get("b"), Some(&2));
    assert_eq!(recorded.len(), 3);
}

/// Labels with these counts.
fn counted(counts: &[(&str, u64)]) -> Labels {
    Labels {
        counts: counts
            .iter()
            .map(|(label, count)| ((*label).to_string(), *count))
            .collect(),
        ..Labels::default()
    }
}

#[test]
fn the_table_aligns_its_labels_and_draws_a_bar_for_each_share() {
    let labels = counted(&[("empty", 6), ("1 to 9", 71), ("none", 0)]);
    assert_eq!(
        labels.table(100),
        "  classify    tries\n  empty           6    6.0%  █▎\n  1 to 9         71   \
         71.0%  ██████████████▎\n  none            0    0.0%"
    );
}

#[test]
fn a_long_label_widens_the_column_and_a_count_has_its_thousands_grouped() {
    let labels = counted(&[("a basket over the limit", 1_234)]);
    assert_eq!(
        labels.table(1_234),
        "  classify                   tries\n  a basket over the limit    1,234  100.0%  \
         ████████████████████"
    );
    // No tries is taken as one, so a share is never a division by none.
    assert_eq!(
        counted(&[("x", 0)]).table(0),
        "  classify    tries\n  x               0    0.0%"
    );
}

#[test]
fn a_bar_is_to_the_nearest_eighth_of_a_cell() {
    assert_eq!(bar(0.0), "");
    assert_eq!(bar(0.31), "");
    assert_eq!(bar(0.32), "▏");
    assert_eq!(bar(5.0), "█");
    assert_eq!(bar(6.0), "█▎");
    assert_eq!(bar(5.0 + 7.0 * 0.625), "█▉");
    assert_eq!(bar(100.0), "█".repeat(20));
}

#[test]
fn a_width_is_counted_as_java_counts_a_string() {
    assert_eq!(width("abc"), 3);
    assert_eq!(width("é"), 1);
    assert_eq!(width("😀"), 2);
    assert_eq!(padded("classify", 12), "classify    ");
    assert_eq!(padded("longer than", 4), "longer than ");
}

#[test]
fn a_pass_s_header_says_its_tries_and_any_discarded() {
    assert_eq!(passed("p", 100, 0), "p passed 100 tries");
    assert_eq!(passed("p", 1, 0), "p passed 1 try");
    assert_eq!(passed("p", 1_000, 4), "p passed 1,000 tries · 4 discarded");
    assert_eq!(passed("p", 2, 1_500), "p passed 2 tries · 1,500 discarded");
}
