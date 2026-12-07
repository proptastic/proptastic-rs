use super::*;
use crate::Refused;
use crate::rust::insert;

const ID: &str = "c4f1a2b9e";

/// rustfmt's one-line chain, as `cargo new` and the corpus have it.
const ONE_LINE: &str = "#[cfg(test)]
mod tests {
    use proptastic::for_all;

    #[test]
    fn a_fee_is_never_more_than_the_amount() {
        for_all(0..1_000_000_i64).check(|amount| {
            let fee = super::fee(amount);

            assert!(fee <= amount, \"{fee} is more than {amount}\");
        });
    }
}
";

#[test]
fn a_one_line_chain_breaks_before_the_pin_and_its_closure_moves_in() {
    let pinned = insert(
        ONE_LINE,
        7,
        ".example(0_i64)",
        ID,
        "a_fee_is_never_more_than_the_amount",
    )
    .unwrap();
    let chain = "        for_all(0..1_000_000_i64)
            .example(0_i64)
            .via(\"proptastic: c4f1a2b9e\")
            .check(|amount| {
                let fee = super::fee(amount);

                assert!(fee <= amount, \"{fee} is more than {amount}\");
            });
    }
}
";
    assert_eq!(
        pinned.text,
        ONE_LINE.replace(
            &ONE_LINE[ONE_LINE.find("        for_all").unwrap()..],
            chain
        )
    );
    assert_eq!(pinned.line, 8);
}

#[test]
fn each_call_takes_a_line_and_the_pin_goes_after_the_last_example() {
    let source = "fn holds() {\n    let _ = for_all(0..9).example(1).tries(5)._then().check(|x| x.abs() < 9); // keep\n}\n";
    let pinned = insert(source, 2, ".example(2)", ID, "holds").unwrap();
    assert_eq!(
        pinned.text,
        "fn holds() {
    let _ = for_all(0..9)
        .example(1)
        .example(2)
        .via(\"proptastic: c4f1a2b9e\")
        .tries(5)
        ._then()
        .check(|x| x.abs() < 9); // keep
}
"
    );
}

#[test]
fn a_line_that_starts_in_a_string_or_a_comment_stays_put() {
    let source = "fn holds() {
    for_all(0..9).check(|x| {
        let text = \"one
two\";
        /* a
           comment */
        let raw = r#\"(
\"#;
    });
}
";
    let broken = broken(source, 2).unwrap();
    assert_eq!(
        broken,
        "fn holds() {
    for_all(0..9)
        .check(|x| {
            let text = \"one
two\";
            /* a
           comment */
            let raw = r#\"(
\"#;
        });
}
"
    );
}

#[test]
fn a_chain_that_isnt_the_lines_whole_expression_isnt_broken() {
    let unclosed =
        "fn holds() {\n    for_all(0..9).map(|x| {\n        x\n    }).check(|x| ());\n}\n";
    assert_eq!(broken(unclosed, 2), None);
    let inside = "fn holds() {\n    run(for_all(0..9).check(|x| ()));\n}\n";
    assert_eq!(broken(inside, 2), None);
    assert_eq!(
        insert(inside, 2, ".example(1)", ID, "holds"),
        Err(Refused::OneLine)
    );
    let on = "fn holds() {\n    for_all(0..9).tries(5)\n        .check(|x| ());\n}\n";
    assert_eq!(broken(on, 2), None);
    assert_eq!(
        insert(on, 2, ".example(1)", ID, "holds").map(|p| p.line),
        Ok(3)
    );
    let ranged = "fn holds() {\n    for_all(0..9)..x;\n}\n";
    assert_eq!(broken(ranged, 2), None);
    let spaced =
        "fn holds() {\n    for_all(0..9).map(|x| {\n        x\n    }) .check(|x| ());\n}\n";
    assert_eq!(broken(spaced, 2), None);
}

#[test]
fn a_line_that_isnt_there_breaks_nothing() {
    let source = "fn holds() {\n    for_all(0..9).check(|x| ());\n}\n";
    assert_eq!(broken(source, 0), None);
    assert_eq!(broken(source, 4), None);
    assert_eq!(broken(source, 9), None);
}

#[test]
fn a_space_before_the_first_call_or_a_bracket_closed_after_the_last_is_kept() {
    let spaced = "fn holds() {\n    for_all(0..9) .check(|x| ());\n}\n";
    assert_eq!(
        broken(spaced, 2).unwrap(),
        "fn holds() {\n    for_all(0..9)\n        .check(|x| ());\n}\n"
    );
    let wrapped = "fn holds() {\n    run(for_all(0..9).check(|x| {\n        x\n    }));\n}\n";
    assert_eq!(
        broken(wrapped, 2).unwrap(),
        "fn holds() {\n    run(for_all(0..9)\n        .check(|x| {\n            x\n        }));\n}\n"
    );
}

#[test]
fn a_crlf_file_keeps_its_line_endings() {
    let source = "fn holds() {\r\n    for_all(0..9).check(|x| {\r\n        x;\r\n    });\r\n}\r\n";
    let pinned = insert(source, 2, ".example(1)", ID, "holds").unwrap();
    assert_eq!(
        pinned.text,
        "fn holds() {\r\n    for_all(0..9)\r\n        .example(1)\r\n        .via(\"proptastic: c4f1a2b9e\")\r\n        .check(|x| {\r\n            x;\r\n        });\r\n}\r\n"
    );
}
