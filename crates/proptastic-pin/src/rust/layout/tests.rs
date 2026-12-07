use super::*;
use std::io::Write;
use std::process::{Command, Stdio};

/// Pins as failures print them, flat, of every shape a value or a step writes.
const PINS: &[&str] = &[
    ".example(5_i64)",
    ".example('x')",
    ".example((1_i64,))",
    ".example(Point(1_i64, 2_i64))",
    ".example(Order { h: 0_i64 })",
    ".example(Order { held: Some(0_i64) })",
    ".example(vec![Order { h: 0_i64 }])",
    ".example(Order { held: 0_i64, side: Side::Buy })",
    ".example(Some(Order { held: 0_i64, side: Side::Buy }))",
    ".example((Order { held: 0_i64, side: Side::Buy }, 5_i64))",
    ".example((5_i64, Order { held: 0_i64, side: Side::Buy }))",
    ".example(Order { held: 0_i64, side: Side::Buy, lines: vec![Line { price: 100_i64, \
     quantity: 2_i64 }, Line { price: 5_i64, quantity: 1_i64 }] })",
    ".example(\"a very long string of seventy characters or so, it keeps going on\".to_string())",
    ".example(vec![1_000_000_i64, 2_000_000_i64, 3_000_000_i64, 4_000_000_i64, 5_000_000_i64])",
    ".example(Some(vec![1_000_000_i64, 2_000_000_i64, 3_000_000_i64, 4_000_000_i64, \
     5_000_000_i64]))",
    ".example(vec![1_i64, 2_i64, 3_i64, 4_i64, 5_i64, 6_i64, 7_i64, 8_i64, 9_i64, 10_i64, 11_i64])",
    ".example((1_i64, 2_i64, 3_i64, 4_i64, 5_i64, 6_i64, 7_i64, 8_i64, 9_i64, 10_i64, 11_i64, \
     1_i64))",
    ".example(vec![Some(1_i64), Some(2_i64), Some(3_i64), Some(4_i64), None, Some(1000_i64)])",
    ".example(vec![\"alpha\".to_string(), \"beta\".to_string(), \"gamma\".to_string(), \
     \"d\".to_string()])",
    ".example((\"alpha\".to_string(), \"beta\".to_string(), \"gamma\".to_string(), \
     \"delta\".to_string()))",
    ".example((\"alice-alice-alice-alice-alice-alice\".to_string(), \"bob\".to_string()))",
    ".example(Some((\"alice-alice-alice-alice-alice-alice\".to_string(), \
     \"bob-bob\".to_string())))",
    ".example(vec![(\"alice-alice-alice-alice\".to_string(), 1_i64), (\"bob\".to_string(), \
     2_i64)])",
    ".example(HashMap::from([(1_i64, \"one\".to_string()), (2_i64, \"two\".to_string()), \
     (3_i64, \"three\".to_string())]))",
    ".example((\"(\".to_string(), \")\".to_string(), \"[[[\".to_string(), \"a, b\".to_string(), \
     \"c'd\".to_string()))",
    ".example(proptastic::step(\"deposit\", (\"alice\".to_string(), 1_i64)))",
    ".example(proptastic::step(\"deposit\", (\"alice-alice-alice\".to_string(), 1_i64)))",
    ".example([proptastic::step(\"deposit\", (\"alice\".to_string(), 1_i64))])",
    ".example([proptastic::step(\"open\", ()), proptastic::step(\"withdraw\", 1_i64)])",
    ".example([proptastic::step(\"deposit\", (\"alice-alice-alice-alice-alice-alice\".to_string(), \
     1_i64))])",
    ".example([proptastic::thread([proptastic::step(\"withdraw\", 1_i64)]), \
     proptastic::thread([proptastic::step(\"withdraw\", 100_i64)])])",
    ".example([proptastic::first([proptastic::step(\"open\", ())]), \
     proptastic::thread([proptastic::step(\"withdraw\", (proptastic::handle(\"account\", 1), \
     1_i64))]), proptastic::thread([proptastic::step(\"withdraw\", \
     (proptastic::handle(\"account\", 1), 100_i64))])])",
    ".example([open(), deposit(account(1), 1_i64), withdraw(account(1), 2_i64), \
     withdraw(account(1), 3_i64)])",
    ".example(Point(1_i64, 2_i64, 3_i64, 4_i64, 5_i64, 6_i64, 7_i64, 8_i64, 9_i64, 10_i64, \
     11_i64))",
    ".example(Order { lines: vec![1_i64, 2_i64, 3_i64, 4_i64, 5_i64, 6_i64, 7_i64, 8_i64, 9_i64, \
     10_i64] })",
    ".example(Order { point: (1_000_000_i64, 2_000_000_i64, 3_000_000_i64, 4_000_000_i64, \
     5_i64) })",
    ".example(Order { a: 1, b: 2, c: 3, d: 4 })",
    ".example(vec![12345678901, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, \
     20, 21])",
    ".example((\"a value too wide to be flat, though alone in a tuple of one: and on\".to_string(),))",
];

/// Pins at each of rustfmt's widths and one past it: a line of 100 columns, arguments of 60, a
/// struct literal's fields of 18, and a line of items filled to 100.
fn at_the_widths() -> Vec<String> {
    let mut pins = Vec::new();
    for extra in 0..3 {
        let text = "a".repeat(67 + extra);
        pins.push(format!(".example(\"{text}\".to_string())"));
        let text = "b".repeat(38 + extra);
        pins.push(format!(".example((1_i64, \"{text}\".to_string()))"));
        let text = "b".repeat(28 + extra);
        pins.push(format!(
            ".example([\"{text}\".to_string(), \"c\".to_string()])"
        ));
        let digits = "8".repeat(extra);
        pins.push(format!(".example(Order {{ held: 1234567{digits}_i64 }})"));
        let items = ["12345"; 12].join(", ");
        let last = "9".repeat(2 + extra);
        pins.push(format!(".example(vec![{items}, {last}])"));
    }
    pins
}

/// `code`'s tokens, the commas rustfmt puts before a closing bracket left out.
fn tokens(code: &str) -> Vec<&str> {
    let tokens: Vec<&str> = crate::rust::pieces(code, 0)
        .map(|(_, piece)| piece)
        .filter(|piece| !piece.trim().is_empty())
        .collect();
    let closing = |next: Option<&&str>| next.is_some_and(|next| [")", "]", "}"].contains(next));
    tokens
        .iter()
        .enumerate()
        .filter(|(at, token)| **token != "," || !closing(tokens.get(at + 1)))
        .map(|(_, token)| *token)
        .collect()
}

/// `pins` laid out in a chain in a test, as a file rustfmt reads.
fn chained(pins: &[&str]) -> String {
    let mut file = String::from("fn holds() {\n    for_all(0..9)\n");
    for pin in pins {
        for line in laid_out(pin, "proptastic: c4f1a2b9e", "        ") {
            file.push_str(&line);
            file.push('\n');
        }
    }
    file.push_str("        .check(|x| ());\n}\n");
    file
}

/// `file` as the toolchain's rustfmt formats it.
fn rustfmt(file: &str) -> String {
    let mut rustfmt = Command::new("rustfmt")
        .args(["--edition", "2024", "--emit", "stdout"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap_or_else(|error| panic!("rustfmt, a component of the pinned toolchain: {error}"));
    rustfmt
        .stdin
        .take()
        .unwrap()
        .write_all(file.as_bytes())
        .unwrap();
    let output = rustfmt.wait_with_output().unwrap();
    assert!(output.status.success(), "{file}");
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn each_pin_is_laid_out_as_rustfmt_lays_it_with_its_tokens() {
    let widths = at_the_widths();
    let pins: Vec<&str> = PINS
        .iter()
        .copied()
        .chain(widths.iter().map(String::as_str))
        .collect();
    let file = chained(&pins);
    assert_eq!(rustfmt(&file), file);
    for pin in pins {
        let laid_out = laid_out(pin, "v", "        ").join("\n");
        let via = format!("{pin}.via(\"v\")");
        assert_eq!(tokens(&laid_out), tokens(&via), "{laid_out}");
    }
}

#[test]
fn a_pin_that_fits_is_one_line_and_its_via_another() {
    assert_eq!(
        laid_out(".example(5_i64)", "proptastic: c1", "    "),
        ["    .example(5_i64)", "    .via(\"proptastic: c1\")"]
    );
}

#[test]
fn a_struct_literal_breaks_past_its_width_as_its_call_keeps_it_on_the_line() {
    assert_eq!(
        laid_out(
            ".example(Some(Order { held: 0_i64, side: Side::Buy }))",
            "proptastic: c1",
            ""
        )
        .join("\n"),
        ".example(Some(Order {\n    held: 0_i64,\n    side: Side::Buy,\n}))\n.via(\"proptastic: c1\")"
    );
}

#[test]
fn a_literal_wider_than_the_line_takes_a_line_of_its_own() {
    // rustfmt then breaks the literal's own call too, `.to_vec()` on a line of its own; `--remove`
    // reads tokens, so a pin `cargo fmt` breaks further is still found.
    let bytes = format!(".example(b\"{}\".to_vec())", "\\xca\\xfe".repeat(10));
    let lines = laid_out(&bytes, "proptastic: c1", "        ");
    assert_eq!(lines[0], "        .example(");
    assert_eq!(
        lines[1],
        format!("            b\"{}\".to_vec(),", "\\xca\\xfe".repeat(10))
    );
    assert_eq!(lines[2], "        )");
}

#[test]
fn a_pin_is_read_into_its_brackets() {
    assert_eq!(read("1_i64"), Node::Text("1_i64".to_string()));
    assert_eq!(read("a(1).b(2)"), Node::Text("a(1).b(2)".to_string()));
    let one = read("(1_i64,)");
    assert_eq!(one.flat(), "(1_i64,)");
    assert_eq!(one.render(0, 0, false), "(\n    1_i64,\n)");
    assert_eq!(read("Unit {}").flat(), "Unit {}");
    assert_eq!(read("( 1_i64, )").flat(), "(1_i64,)");
    assert_eq!(read("(1_i64, 2_i64,)").flat(), "(1_i64, 2_i64)");
    assert_eq!(read("\"a\"").render(0, 0, false), "\"a\"");
    assert_eq!(read("x: 1").flat(), "x: 1");
    assert_eq!(read("Side::Buy"), Node::Text("Side::Buy".to_string()));
    assert_eq!(split("1, (2, 3), \"4, 5\","), ["1", "(2, 3)", "\"4, 5\""]);
}
