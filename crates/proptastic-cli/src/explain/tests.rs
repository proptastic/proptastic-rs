use super::*;

#[test]
fn a_share_is_whole_from_ten_percent_and_to_one_place_below() {
    assert_eq!(share(36, 100), "36%");
    assert_eq!(share(4, 1_000), "0.4%");
    assert_eq!(share(1, 10), "10%");
    assert_eq!(share(1, 20), "5%");
    assert_eq!(share(0, 100), "0%");
    assert_eq!(share(3, 0), "0%");
}

#[test]
fn a_long_form_line_has_its_label_dim_and_a_line_after_it_none() {
    assert_eq!(
        dim_label("    the bound: if 2.95%", true),
        "    \x1b[2mthe bound:\x1b[0m if 2.95%"
    );
    assert_eq!(dim_label("      pass only 5%", true), "      pass only 5%");
    assert_eq!(dim_label("    no label here", true), "    no label here");
}

#[test]
fn facts_line_up_on_their_colons_and_hang_their_later_lines() {
    let facts: Vec<Fact> = vec![
        ("input", vec!["steps:".into(), "add(1)".into()]),
        (
            "how sure",
            vec!["0 of 1 try".into(), "    the tries: 1".into()],
        ),
    ];
    assert_eq!(
        aligned(&facts, false),
        "     input: steps:\n            add(1)\n  how sure: 0 of 1 try\n    the tries: 1\n"
    );
}

#[test]
fn a_source_is_found_under_a_source_set_test_sets_first() {
    let dir = std::env::temp_dir().join(format!("proptastic-source-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    for set in ["main", "test"] {
        let file = dir.join(format!("src/{set}/java/com/example/Sort.java"));
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, "class Sort {}\n").unwrap();
    }
    assert_eq!(
        source(&dir, "com/example/Sort.java"),
        Some(dir.join("src/test/java/com/example/Sort.java"))
    );
    assert_eq!(source(&dir, "com/example/Gone.java"), None);
    assert_eq!(source(&dir.join("nowhere"), "Sort.java"), None);
    std::fs::write(dir.join("Top.java"), "").unwrap();
    assert_eq!(source(&dir, "Top.java"), Some(dir.join("Top.java")));
    std::fs::remove_dir_all(&dir).ok();
}
