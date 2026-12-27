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
fn a_statement_that_starts_in_a_bracket_keeps_it() {
    // rustc places a panic in a division at its first operand, inside the bracket.
    let whole = Some("(items + per_page - 1) / per_page".to_string());
    assert_eq!(at(&["    (items + per_page - 1) / per_page"], 1, 6), whole);
    assert_eq!(
        at(&["let n = (items + per_page - 1) / per_page;"], 1, 10),
        whole
    );
    let nested = ["    ((a + b) * c) / d"];
    assert_eq!(at(&nested, 1, 7), Some("((a + b) * c) / d".into()));
    let lines = ["    (items", "        + per_page) / per_page"];
    assert_eq!(
        at(&lines, 1, 6),
        Some("(items + per_page) / per_page".into())
    );
}

#[test]
fn a_statement_in_another_s_bracket_ends_there() {
    // a call's bracket isn't the statement's, nor one that holds the whole of it
    assert_eq!(at(&["    f(a / b) + 1;"], 1, 7), Some("a / b".into()));
    assert_eq!(at(&["    let n = (a / b);"], 1, 14), Some("a / b".into()));
    assert_eq!(
        at(&["    .map(|n| 10 / n) // each"], 1, 14),
        Some("10 / n".into())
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
fn a_chain_split_over_lines_is_read_from_its_first() {
    // rustfmt's shape: the panic names `expect`, on the chain's last line.
    let lines = [
        "        let total = price",
        "            .checked_add(fee)",
        "            .expect(\"overflow\");",
        "        next();",
    ];
    assert_eq!(
        at(&lines, 3, 14),
        Some("price.checked_add(fee).expect(\"overflow\")".into())
    );
    // A chain on one line, after a `let`, starts at its receiver.
    let one = ["    let total = price.checked_add(fee).expect(\"overflow\");"];
    assert_eq!(
        at(&one, 1, 40),
        Some("price.checked_add(fee).expect(\"overflow\")".into())
    );
    // In a closure, at the closure's body.
    let closure = ["    .check(|xs| xs.iter().max().unwrap());"];
    assert_eq!(at(&closure, 1, 33), Some("xs.iter().max().unwrap()".into()));
    // Paths, `?`, a macro's brackets and nested arguments are part of the receiver.
    let paths = ["    let n = std::env::var(\"N\")?.parse::<u8>().ok().unwrap();"];
    assert_eq!(
        at(&paths, 1, 52),
        Some("std::env::var(\"N\")?.parse::<u8>().ok().unwrap()".into())
    );
    let macros = ["    vec![f(g(1), 2)].first().unwrap();"];
    assert_eq!(
        at(&macros, 1, 30),
        Some("vec![f(g(1), 2)].first().unwrap()".into())
    );
}

#[test]
fn a_call_not_chained_on_anything_starts_where_it_is() {
    let lines = ["        assert!(ok);", "        .unwrap();"];
    // A line before that ends a statement isn't a receiver.
    assert_eq!(at(&lines, 2, 10), Some("unwrap()".into()));
    // An unmatched bracket before the dot stops the reading back.
    assert_eq!(at(&["    x).unwrap();"], 1, 8), Some("unwrap()".into()));
    // A macro's braces are a receiver's brackets too.
    let braces = ["    vec!{1, 2}.first().unwrap();"];
    assert_eq!(
        at(&braces, 1, 24),
        Some("vec!{1, 2}.first().unwrap()".into())
    );
    // A receiver at the very start of the lines read is read whole.
    assert_eq!(
        at(&["price", "    .expect(\"overflow\");"], 2, 6),
        Some("price.expect(\"overflow\")".into())
    );
    // At the start of the file, or a chain longer than the most lines, it stops there.
    assert_eq!(at(&[".unwrap();"], 1, 2), Some("unwrap()".into()));
    let mut long = vec!["start"];
    long.extend(std::iter::repeat_n("    .step()", MOST + 2));
    let last = long.len();
    let said = at(&long, last, 6).unwrap();
    assert!(said.starts_with("step().step()"), "{said}");
    assert!(!said.contains("start"), "{said}");
}

/// Where a method marked `#[track_caller]` is called from, as a panic in it names it.
trait Located {
    #[track_caller]
    fn located(&self) -> &'static std::panic::Location<'static> {
        std::panic::Location::caller()
    }
}

impl<T> Located for T {}

#[test]
fn a_panic_in_a_chain_rustfmt_splits_shows_the_whole_chain() {
    let fee = Some(1_u8);
    let place = fee
        .map(|fee| fee.checked_add(1).unwrap_or_default())
        .filter(|fee| *fee > 0)
        .located();
    let at = Place {
        file: place.file().into(),
        line: place.line(),
        column: place.column(),
    };
    let shown = of(&at, 200).unwrap();
    assert_eq!(
        shown,
        format!(
            "↳ fee.map(|fee| fee.checked_add(1).unwrap_or_default()).filter(|fee| *fee > 0).located()   tests.rs:{}",
            place.line()
        )
    );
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
