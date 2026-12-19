//! The proposals, `.proptastic/proposals.yaml` under the project: examples `example ID --propose`
//! recorded for a person to accept, committed, as reviewing the pull request is where a person
//! decides (decisions 51 and 55). A clean deletes the counterexamples, so each proposal carries all
//! it takes to pin it: the property's id, the pin line, `at` (the `forAll`'s file and line), the
//! `code` on that line, the counterexample, how it was found, when, and the seed.
//!
//! The file is in the shape of mutastic's `.mutastic/proposals.yaml`, a flat `key: value` a line,
//! values quoted as YAML has them:
//!
//! ```yaml
//! proposals:
//!   - id: c4f1a2b9e
//!     property: 'com.example.SortTest#sortKeepsSize()'
//!     at: 'com/example/SortTest.java:14'
//!     code: 'forAll(lists(integers()))'
//!     pin: '.example(List.of(0, 0))'
//!     counterexample: 'xs = [0, 0]'
//!     found: run
//!     when: '2026-12-02T21:24:13.120Z'
//!     seed: '0x4ccaeb5ee21ede08'
//!     reason: 'the empty list after a remove'
//! ```
//!
//! The file is the contract's `proptastic.proposals/v1` (decision 68), whose schema describes the
//! document as it reads. [`write()`] writes it as that decision says: a `- id:` line, then the other
//! keys in the schema's order, each value in single quotes with a quote inside doubled, but `id`
//! and `found`, which need none; `at` and `code` together, or neither. [`parse`] reads more than
//! that, leniently: a key it doesn't know is skipped, as within v1 a proposal only gains keys.

use std::path::Path;

use crate::Error;
use crate::manifest::At;

/// Where the proposals are, under the project.
pub const FILE: &str = ".proptastic/proposals.yaml";

/// One proposed example, with all it takes to pin it after a clean.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Proposal {
    /// The counterexample's id, `c` and 8 hex digits.
    pub id: String,
    /// The property's exact id, as the manifest has it.
    pub property: String,
    /// Where its `forAll` is called.
    pub at: Option<At>,
    /// The line at `at` when it was proposed: once it changes, the proposal no longer holds.
    pub code: String,
    /// The pin line, as source: `.example(List.of(0, 0))`.
    pub pin: String,
    /// The counterexample, as the failure printed it.
    pub counterexample: String,
    /// How it was found: by `run` or `fuzz`.
    pub found: String,
    /// When it was found, in UTC.
    pub when: String,
    /// The seed that found it, `0x` and hex digits.
    pub seed: String,
    /// Why this input belongs in the spec, as `--reason` said.
    pub reason: String,
}

/// The first line [`write()`] writes.
pub const HEADER: &str =
    "# Examples proposed for a person to accept: proptastic example ID --accept";

/// The text of the proposals file holding `proposals`, `None` when there are none: a file with no
/// proposals is deleted, not left empty.
pub fn write(proposals: &[Proposal]) -> Option<String> {
    if proposals.is_empty() {
        return None;
    }
    let mut text = format!("{HEADER}\nproposals:\n");
    for proposal in proposals {
        text.push_str(&format!("  - id: {}\n", proposal.id));
        let mut line = |key: &str, value: String| text.push_str(&format!("    {key}: {value}\n"));
        line("property", quoted(&proposal.property));
        if let Some(at) = &proposal.at {
            line("at", quoted(&format!("{}:{}", at.path, at.line)));
            line("code", quoted(&proposal.code));
        }
        line("pin", quoted(&proposal.pin));
        line("counterexample", quoted(&proposal.counterexample));
        line("found", proposal.found.clone());
        line("when", quoted(&proposal.when));
        line("seed", quoted(&proposal.seed));
        line("reason", quoted(&proposal.reason));
    }
    Some(text)
}

/// `value` in single quotes, a quote inside doubled. A line break can't be carried there on one
/// line, so a value with one is in double quotes, with `\n`, `\r`, `\t`, `\"` and `\\` escaped,
/// as [`parse`] reads it.
fn quoted(value: &str) -> String {
    if !value.contains(['\n', '\r']) {
        return format!("'{}'", value.replace('\'', "''"));
    }
    let mut out = String::from("\"");
    for c in value.chars() {
        match c {
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '"' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The proposals of the project in `project`, none when there's no file.
///
/// # Errors
///
/// When a file there can't be read, or isn't one this reads, naming the file and what's wrong.
pub fn read(project: &Path) -> Result<Vec<Proposal>, Error> {
    let file = project.join(FILE);
    let Some(text) = crate::read_if_there(&file)? else {
        return Ok(Vec::new());
    };
    parse(&text).map_err(|problem| Error::new(&file, problem))
}

/// A proposals file's text.
///
/// # Errors
///
/// When `text` isn't a proposals file this reads, saying why.
pub fn parse(text: &str) -> Result<Vec<Proposal>, String> {
    let mut proposals = Vec::new();
    let mut fields: Vec<(String, String)> = Vec::new();
    // The line the proposal being read starts on.
    let mut starts = 0;
    for (index, raw) in text.lines().enumerate() {
        let mut line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line == "proposals:" {
            continue;
        }
        if let Some(rest) = line.strip_prefix("- ") {
            add(&mut proposals, std::mem::take(&mut fields), starts)?;
            line = rest;
        }
        if fields.is_empty() {
            starts = index + 1;
        }
        let Some((key, value)) = line.split_once(':') else {
            return Err(format!(
                "line {}: can't read `{line}`; each line is a `key: value`, as `reason: 'why'`",
                index + 1
            ));
        };
        let value =
            unquoted(value.trim()).map_err(|problem| format!("line {}: {problem}", index + 1))?;
        fields.push((key.trim().to_string(), value));
    }
    add(&mut proposals, fields, starts)?;
    Ok(proposals)
}

fn add(
    proposals: &mut Vec<Proposal>,
    fields: Vec<(String, String)>,
    line: usize,
) -> Result<(), String> {
    if fields.is_empty() {
        return Ok(());
    }
    let get = |key: &str| {
        fields
            .iter()
            .find(|(found, _)| found == key)
            .map(|(_, value)| value.clone())
    };
    for key in ["id", "property", "reason"] {
        if get(key).is_none() {
            return Err(format!(
                "line {line}: the proposal has no {key}: every proposal needs an id, a property \
                 and a reason"
            ));
        }
    }
    let at = get("at").filter(|at| !at.is_empty());
    let at = at
        .map(|at| {
            at_of(&at).ok_or(format!(
                "line {line}: `at: {at}` isn't a file and a line, as `com/example/SortTest.java:14`"
            ))
        })
        .transpose()?;
    proposals.push(Proposal {
        id: get("id").unwrap_or_default(),
        property: get("property").unwrap_or_default(),
        at,
        code: get("code").unwrap_or_default(),
        pin: get("pin").unwrap_or_default(),
        counterexample: get("counterexample").unwrap_or_default(),
        found: get("found").unwrap_or_default(),
        when: get("when").unwrap_or_default(),
        seed: get("seed").unwrap_or_default(),
        reason: get("reason").unwrap_or_default(),
    });
    Ok(())
}

/// `com/example/SortTest.java:14`.
fn at_of(text: &str) -> Option<At> {
    let (path, line) = text.rsplit_once(':')?;
    let line = line.parse().ok().filter(|line| *line > 0)?;
    (!path.is_empty()).then(|| At {
        path: path.to_string(),
        line,
    })
}

/// A YAML scalar on one line: plain, in single quotes with a quote inside doubled, or in double
/// quotes with `\n`, `\"` and `\\` escaped.
fn unquoted(value: &str) -> Result<String, String> {
    if value.len() >= 2 && value.starts_with('\'') && value.ends_with('\'') {
        return Ok(value[1..value.len() - 1].replace("''", "'"));
    }
    if value.len() >= 2 && value.starts_with('"') && value.ends_with('"') {
        return unescaped(&value[1..value.len() - 1]);
    }
    if value.starts_with(['\'', '"']) {
        return Err(format!("`{value}` has no closing quote"));
    }
    Ok(value.to_string())
}

fn unescaped(text: &str) -> Result<String, String> {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some(escaped @ ('"' | '\\')) => out.push(escaped),
            other => {
                let other = other.map_or(String::new(), String::from);
                return Err(format!("`\\{other}` isn't an escape proptastic reads"));
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TWO: &str = "\
# Examples proposed and waiting for a person.
proposals:
  - id: c4f1a2b9e
    property: 'com.example.SortTest#sortKeepsSize()'
    at: 'com/example/SortTest.java:14'
    code: 'forAll(lists(integers()))'
    pin: '.example(List.of(0, 0))'
    counterexample: \"push(1)\\npop() = 1\"
    found: run
    when: '2026-12-02T21:24:13.120Z'
    seed: '0x4ccaeb5ee21ede08'
    reason: 'it''s the empty list after a remove'

  - id: c00000001
    property: A#b()
    reason: \"a \\\"quote\\\" and a \\\\\"
    later: kept for a later proptastic
";

    #[test]
    fn proposals_are_read_with_all_they_carry() {
        let proposals = parse(TWO).unwrap();
        assert_eq!(proposals.len(), 2);
        let first = &proposals[0];
        assert_eq!(first.property, "com.example.SortTest#sortKeepsSize()");
        assert_eq!(
            first.at,
            Some(At {
                path: "com/example/SortTest.java".into(),
                line: 14
            })
        );
        assert_eq!(first.counterexample, "push(1)\npop() = 1");
        assert_eq!(first.reason, "it's the empty list after a remove");
        assert_eq!(first.found, "run");
        assert_eq!(proposals[1].at, None);
        assert_eq!(proposals[1].reason, "a \"quote\" and a \\");
        assert_eq!(parse("proposals:\n").unwrap(), vec![]);
    }

    #[test]
    fn what_cant_be_read_is_said_with_its_line() {
        let said = |text: &str| parse(text).unwrap_err();
        assert_eq!(
            said("proposals:\n  - id: c00000001\n    property: A#b()\n"),
            "line 2: the proposal has no reason: every proposal needs an id, a property and a \
             reason"
        );
        assert_eq!(
            said("proposals:\n  - id c00000001\n"),
            "line 2: can't read `id c00000001`; each line is a `key: value`, as `reason: 'why'`"
        );
        assert_eq!(said("  - id: 'c0\n"), "line 1: `'c0` has no closing quote");
        assert_eq!(
            said("  - id: \"\\q\"\n"),
            "line 1: `\\q` isn't an escape proptastic reads"
        );
        assert_eq!(
            said("  - id: c\n    property: p\n    reason: r\n    at: here\n"),
            "line 1: `at: here` isn't a file and a line, as `com/example/SortTest.java:14`"
        );
        assert!(
            said("  - id: c\n    property: p\n    reason: r\n    at: ':3'\n").contains("at: :3")
        );
        assert!(said("  - id: c\n    property: p\n    reason: r\n    at: 'a:0'\n").contains("a:0"));
        assert_eq!(
            said("  - id: \"tab\\\"\n"),
            "line 1: `\\` isn't an escape proptastic reads"
        );
    }

    fn sorted() -> Proposal {
        Proposal {
            id: "c4f1a2b9e".into(),
            property: "com.example.SortTest#sortKeepsSize()".into(),
            at: Some(At {
                path: "com/example/SortTest.java".into(),
                line: 14,
            }),
            code: "forAll(lists(integers()))".into(),
            pin: ".example(List.of(0, 0))".into(),
            counterexample: "xs = [0, 0]".into(),
            found: "run".into(),
            when: "2026-12-02T21:24:13.120Z".into(),
            seed: "0x4ccaeb5ee21ede08".into(),
            reason: "it's the empty list after a remove".into(),
        }
    }

    #[test]
    fn proposals_are_written_in_the_schemas_order_and_quoting() {
        let line_broken = Proposal {
            id: "c00000001".into(),
            property: "A#b()".into(),
            counterexample: "push(1)\npop() = \"1\"\t\\\r".into(),
            found: "fuzz".into(),
            ..sorted()
        };
        let line_broken = Proposal {
            at: None,
            ..line_broken
        };
        let text = write(&[sorted(), line_broken.clone()]).unwrap();
        assert_eq!(
            text,
            format!(
                "{HEADER}
proposals:
  - id: c4f1a2b9e
    property: 'com.example.SortTest#sortKeepsSize()'
    at: 'com/example/SortTest.java:14'
    code: 'forAll(lists(integers()))'
    pin: '.example(List.of(0, 0))'
    counterexample: 'xs = [0, 0]'
    found: run
    when: '2026-12-02T21:24:13.120Z'
    seed: '0x4ccaeb5ee21ede08'
    reason: 'it''s the empty list after a remove'
  - id: c00000001
    property: 'A#b()'
    pin: '.example(List.of(0, 0))'
    counterexample: \"push(1)\\npop() = \\\"1\\\"\\t\\\\\\r\"
    found: fuzz
    when: '2026-12-02T21:24:13.120Z'
    seed: '0x4ccaeb5ee21ede08'
    reason: 'it''s the empty list after a remove'
"
            )
        );
        let line_broken = Proposal {
            code: String::new(),
            ..line_broken
        };
        assert_eq!(parse(&text).unwrap(), vec![sorted(), line_broken]);
        assert_eq!(write(&[]), None, "no proposals, no file");
    }

    #[test]
    fn a_quote_is_a_quoted_scalars_only_at_both_ends() {
        assert_eq!(unquoted("''"), Ok(String::new()));
        assert_eq!(unquoted("\"\""), Ok(String::new()));
        assert_eq!(unquoted("a'"), Ok("a'".to_string()));
        assert_eq!(unquoted("a\""), Ok("a\"".to_string()));
        assert_eq!(unquoted("'"), Err("`'` has no closing quote".to_string()));
        assert_eq!(unquoted("\""), Err("`\"` has no closing quote".to_string()));
        assert_eq!(
            unquoted("\"a"),
            Err("`\"a` has no closing quote".to_string())
        );
    }

    #[test]
    fn a_tab_is_an_escape_and_no_file_is_no_proposals() {
        assert_eq!(
            parse("- id: c\n  property: p\n  reason: \"a\\tb\"\n").unwrap()[0].reason,
            "a\tb"
        );
        let dir = std::env::temp_dir().join(format!("proptastic-proposals-{}", std::process::id()));
        assert_eq!(read(&dir).unwrap(), vec![]);
        std::fs::create_dir_all(dir.join(".proptastic")).unwrap();
        std::fs::write(dir.join(FILE), "- id\n").unwrap();
        assert_eq!(read(&dir).unwrap_err().file, dir.join(FILE));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
