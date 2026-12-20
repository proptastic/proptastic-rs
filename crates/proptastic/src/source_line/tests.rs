use super::*;

fn at(lines: &[&str], line: usize, column: usize) -> Option<String> {
    statement(lines, line, column)
}

#[test]
fn a_statement_starts_at_the_panic_s_column() {
    let lines = ["    .check(|xs| assert_eq!(sort(&xs).len(), xs.len()));"];
    assert_eq!(
        at(&lines, 1, 17),
        Some("assert_eq!(sort(&xs).len(), xs.len())".into())
    );
    assert_eq!(
        at(&["        assert!(xs.is_empty());"], 1, 9),
        Some("assert!(xs.is_empty())".into())
    );
}

#[test]
fn a_statement_over_lines_is_joined_until_its_brackets_close() {
    let lines = [
        "        assert_eq!(",
        "            sort(&xs).len(), // the same length",
        "            xs.len()",
        "        );",
        "        next();",
    ];
    assert_eq!(
        at(&lines, 1, 9),
        Some("assert_eq!(sort(&xs).len(), xs.len())".into())
    );
}

#[test]
fn a_statement_longer_than_the_most_ends_in_an_ellipsis() {
    let mut lines = vec!["assert!(all("];
    lines.extend(std::iter::repeat_n("    x,", MOST + 2));
    lines.push("));");
    let said = at(&lines, 1, 1).unwrap();
    assert!(said.starts_with("assert!(all(x, x,"), "{said}");
    assert!(said.ends_with(" …"), "{said}");
}

#[test]
fn a_statement_is_read_across_the_most_lines_and_no_more() {
    let over = |count: usize| {
        let mut lines = vec!["f("];
        lines.extend(std::iter::repeat_n("x,", count - 2));
        lines.push(")");
        at(&lines, 1, 1).unwrap()
    };
    assert!(over(MOST).ends_with("x,)"), "{}", over(MOST));
    assert!(over(MOST + 1).ends_with("x, …"), "{}", over(MOST + 1));
}

#[test]
fn a_call_chained_on_the_next_lines_is_part_of_the_statement() {
    let lines = [
        "        sorted(&xs)",
        "            .check();",
        "        next();",
    ];
    assert_eq!(at(&lines, 1, 9), Some("sorted(&xs).check()".into()));
}

#[test]
fn brackets_in_strings_characters_and_comments_close_nothing() {
    assert_eq!(depth(r#"assert!(s == ")", "{}", ')');"#), 0);
    assert_eq!(depth(r"f('\'', '(')"), 0);
    assert_eq!(depth(r#"assert!(s == "\"(");"#), 0);
    assert_eq!(depth("fn x<'a>(s: &'a str) {"), 1);
    assert_eq!(code(r#"a(b) // c(d"#), "a(b) ");
    assert_eq!(code(r#"a("// not")"#), r#"a("// not")"#);
}

#[test]
fn a_blank_or_missing_line_has_no_statement() {
    assert_eq!(at(&["", "  "], 2, 1), None);
    assert_eq!(at(&["x"], 3, 1), None);
    assert_eq!(at(&["x"], 0, 1), None);
}

#[test]
fn the_line_fits_the_width_and_keeps_its_place() {
    assert_eq!(
        laid_out("assert!(ok)", "sort.rs:19", 100),
        "↳ assert!(ok)   sort.rs:19"
    );
    let long = "assert_eq!(a_rather_long_name(&xs), another_long_name(&ys))";
    let cut = laid_out(long, "sort.rs:19", 40);
    assert_eq!(cut, "↳ assert_eq!(a_rather_long…   sort.rs:19");
    assert_eq!(cut.chars().count(), 40);
}

#[test]
fn what_a_reader_cant_see_is_escaped() {
    assert_eq!(visible("a\u{202e}b\tc"), "a\\u{202e}b\\tc");
}

#[test]
fn a_panic_in_this_file_shows_its_line() {
    let place = Place {
        file: file!().into(),
        line: line!(),
        column: 1,
    };
    let shown = of(&place, 200).unwrap();
    assert!(shown.starts_with("↳ line: line!(),"), "{shown}");
    assert!(
        shown.ends_with(&format!("   tests.rs:{}", place.line)),
        "{shown}"
    );
}

#[test]
fn a_file_that_cant_be_found_or_isn_t_ours_shows_nothing() {
    let missing = Place {
        file: "tests/no_such_file.rs".into(),
        line: 1,
        column: 1,
    };
    assert_eq!(of(&missing, 100), None);
    let theirs = Place {
        file: std::env::current_dir()
            .unwrap()
            .join(file!())
            .to_string_lossy()
            .into(),
        line: 1,
        column: 1,
    };
    assert_eq!(of(&theirs, 100), None);
}
