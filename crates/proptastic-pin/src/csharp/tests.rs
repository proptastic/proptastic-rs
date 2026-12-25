use super::*;
use crate::Found;

const SORT: &str = "public class SortTests
{
    [Fact]
    public void KeepsSize()
    {
        ForAll(Lists(Integers()))
            .Check(xs => Assert.Equal(xs.Count, xs.Order().Count()));
    }
}
";

#[test]
fn a_pin_goes_after_the_forall_line_indented_as_the_chain() {
    let pinned = insert(SORT, 6, ".Example([0, 1])", "cda70c181", None).unwrap();
    assert_eq!(pinned.line, 7);
    assert_eq!(
        pinned.inserted,
        "            .Example([0, 1]).Via(\"proptastic: cda70c181\")"
    );
    assert_eq!(
        pinned.text,
        SORT.replace(
            "            .Check(",
            "            .Example([0, 1]).Via(\"proptastic: cda70c181\")\n            .Check("
        )
    );
    assert_eq!(find(&pinned.text, "cda70c181").unwrap().line, 7);
    let (removed, found) = remove(&pinned.text, "cda70c181").unwrap();
    assert_eq!(removed, SORT);
    assert_eq!(found.text, pinned.inserted);
    assert!(crate::mentions(&pinned.text, "cda70c181"));
}

#[test]
fn a_pin_goes_after_the_chains_last_example_or_examples() {
    let source = "        ForAll(Integers(), Integers())\n            .Example(0, 1)\n            \
                  .Examples([(1, 2)])\n            .Tries(50)\n            .Check((lo, hi) => \
                  Assert.True(lo <= hi));\n";
    let pinned = insert(source, 1, ".Example(1, 0)", "c00000001", None).unwrap();
    assert_eq!(pinned.line, 4);
    assert_eq!(
        pinned.text.lines().nth(3),
        Some("            .Example(1, 0).Via(\"proptastic: c00000001\")")
    );
    let spans =
        "    ForAll(Integers())\n        .Example(\n            1)\n        .Check(x => { });\n";
    assert_eq!(
        insert(spans, 1, ".Example(2)", "c1", None),
        Err(Refused::ExampleSpans(2))
    );
}

#[test]
fn a_chain_kept_on_one_line_is_broken_before_its_next_call() {
    let source = "    [Fact]\n    public void Reverses() => ForAll(Lists(Integers())).Check(xs => \
                  Assert.Equal(xs, Reversed(xs)));\n";
    let pinned = insert(source, 2, ".Example([0, 1])", "cda70c181", None).unwrap();
    assert_eq!(pinned.line, 3);
    assert_eq!(
        pinned.text,
        "    [Fact]\n    public void Reverses() => ForAll(Lists(Integers()))\n        \
         .Example([0, 1]).Via(\"proptastic: cda70c181\")\n        .Check(xs => Assert.Equal(xs, \
         Reversed(xs)));\n"
    );
    let (removed, _) = remove(&pinned.text, "cda70c181").unwrap();
    assert_ne!(removed, source, "the break stays, as Java's and Swift's do");
    let ended = "    ForAll(Integers());\n";
    assert_eq!(
        insert(ended, 1, ".Example(1)", "c1", None),
        Err(Refused::OneLine)
    );
}

#[test]
fn a_java_cased_pin_is_neither_found_nor_removed() {
    let java = "        .example([0, 1]).via(\"proptastic: cda70c181\")\n";
    assert_eq!(find(java, "cda70c181"), None);
    assert_eq!(remove(java, "cda70c181"), None);
    let changed = "        .Example([0, 2]).Via(\"proptastic: cda70c181\") // kept\n";
    assert_eq!(find(changed, "cda70c181"), None);
    let joined = "        ForAll(Integers()).Example(1).Via(\"proptastic: c1\")\n";
    assert_eq!(find(joined, "c1"), None, "not alone on its line");
}

#[test]
fn a_csharp_pin_above_a_line_moves_it_as_a_java_one_does() {
    let pinned = insert(SORT, 6, ".Example([0, 1])", "cda70c181", None).unwrap();
    let is_it = |line: &str| line.trim_start().starts_with(".Check(");
    assert_eq!(crate::now_at(SORT, 7, is_it), 7);
    assert_eq!(crate::now_at(&pinned.text, 7, is_it), 8);
}

#[test]
fn a_csharp_pin_line_is_pasted_in_csharp() {
    assert_eq!(
        crate::pinned(".Example([0, 1])", "c1"),
        ".Example([0, 1]).Via(\"proptastic: c1\")"
    );
    assert_eq!(
        crate::pinned(".example(List.of(0))", "c1"),
        ".example(List.of(0)).via(\"proptastic: c1\")"
    );
}

/// A [StepBuilder] model's property in a file with a file-scoped namespace and usings.
const FILE_SCOPED: &str = "using CommunityToolkit.HighPerformance.Buffers;
using Xunit;
using static Proptastic.Properties;

namespace Buffers.Tests;

public class WriterTests
{
    [Fact]
    public void Writes()
    {
        ForAll(WrittenSteps.Steps(() => new ArrayPoolBufferWriter<int>()).Write(Lists(Integers())))
            .Check();
    }
}
";

/// The same property in a file of a project with global usings only.
const GLOBAL_ONLY: &str = "namespace Buffers.Tests;

public class WriterTests
{
    [Fact]
    public void Writes()
    {
        ForAll(WrittenSteps.Steps(() => new ArrayPoolBufferWriter<int>()).Write(Lists(Integers())))
            .Check();
    }
}
";

const OWNER: &str = "Buffers.Tests.WrittenStep";

const TYPED: &str = ".Example(Write([0, 0]))";

#[test]
fn a_typed_pin_adds_its_using_after_the_files_last() {
    let pinned = insert(FILE_SCOPED, 12, TYPED, "c263c8df3", Some(OWNER)).unwrap();
    let using = "using static Buffers.Tests.WrittenStep; // proptastic: c263c8df3";
    assert_eq!(
        pinned.using,
        Some(Found {
            line: 4,
            text: using.to_string()
        })
    );
    assert_eq!(pinned.line, 14);
    let lines: Vec<&str> = pinned.text.lines().collect();
    assert_eq!(
        lines[2..5],
        ["using static Proptastic.Properties;", using, ""]
    );
    assert_eq!(
        lines[13],
        "            .Example(Write([0, 0])).Via(\"proptastic: c263c8df3\")"
    );
    assert_eq!(remove(&pinned.text, "c263c8df3").unwrap().0, FILE_SCOPED);
}

#[test]
fn a_typed_pin_in_a_file_of_global_usings_goes_above_its_namespace() {
    let pinned = insert(GLOBAL_ONLY, 8, TYPED, "c263c8df3", Some(OWNER)).unwrap();
    assert_eq!(pinned.using.as_ref().map(|found| found.line), Some(1));
    assert_eq!(pinned.line, 11);
    assert!(pinned.text.starts_with(
        "using static Buffers.Tests.WrittenStep; // proptastic: c263c8df3\n\nnamespace \
         Buffers.Tests;\n"
    ));
    assert_eq!(remove(&pinned.text, "c263c8df3").unwrap().0, GLOBAL_ONLY);
    let headed = format!("// Licensed under Apache-2.0.\n\n{GLOBAL_ONLY}");
    let pinned = insert(&headed, 10, TYPED, "c1", Some(OWNER)).unwrap();
    assert_eq!(pinned.using.map(|found| found.line), Some(3));
    assert_eq!(remove(&pinned.text, "c1").unwrap().0, headed);
}

#[test]
fn a_typed_pin_adds_no_using_the_file_has() {
    let has = FILE_SCOPED.replace(
        "using Xunit;\n",
        "using Xunit;\nusing static Buffers.Tests.WrittenStep;\n",
    );
    let pinned = insert(&has, 13, TYPED, "c263c8df3", Some(OWNER)).unwrap();
    assert_eq!(pinned.using, None);
    assert_eq!(pinned.line, 14);
    assert_eq!(remove(&pinned.text, "c263c8df3").unwrap().0, has);
    let global = GLOBAL_ONLY.replace(
        "namespace",
        "global using static global::Buffers.Tests.WrittenStep;\nnamespace",
    );
    let pinned = insert(&global, 9, TYPED, "c1", Some(OWNER)).unwrap();
    assert_eq!(pinned.using, None);
    assert!(has_using(&global, OWNER));
}

#[test]
fn a_using_proptastic_added_stays_while_a_pin_is_left() {
    let first = insert(FILE_SCOPED, 12, TYPED, "c1", Some(OWNER)).unwrap();
    let second = insert(&first.text, 13, ".Example(Write([1]))", "c2", Some(OWNER)).unwrap();
    assert_eq!(second.using, None, "the first pin's using serves");
    let (rest, _) = remove(&second.text, "c1").unwrap();
    assert_eq!(marked_usings(&rest).len(), 1, "c2 still needs it");
    let (rest, _) = remove(&rest, "c2").unwrap();
    assert_eq!(rest, FILE_SCOPED);
    let changed = second.text.replace("// proptastic: c1", "// ours now");
    let (rest, _) = remove(&changed, "c2").unwrap();
    assert!(
        rest.contains("// ours now"),
        "a changed using isn't proptastic's"
    );
}

#[test]
fn a_block_namespaces_usings_take_the_new_one_at_their_indent() {
    let source = "namespace Buffers.Tests\n{\n    using Xunit;\n\n    public class WriterTests\n    \
                  {\n        public void Writes()\n        {\n            ForAll(Written())\n                \
                  .Check();\n        }\n    }\n}\n";
    let pinned = insert(source, 9, TYPED, "c1", Some(OWNER)).unwrap();
    assert_eq!(
        pinned.text.lines().nth(3),
        Some("    using static Buffers.Tests.WrittenStep; // proptastic: c1")
    );
    assert_eq!(remove(&pinned.text, "c1").unwrap().0, source);
}

#[test]
fn the_using_a_typed_pin_needs_is_read_from_its_note() {
    let aligned = "Typed failed after 12 tries (seed 0x5eed)\n  shrunk steps:\n    1. Write([0, 0])\n  \
                   pin it: .Example(Write([0, 0]))  // using static Buffers.Tests.WrittenStep;\n  \
                   rerun: dotnet test";
    assert_eq!(using_of(aligned).as_deref(), Some(OWNER));
    let stacked = "  pin it:\n    .Example(\n        Deposit(\"alice\", 1L))\n    // using static \
                   Bank.BankingStep;\n  saved: c1";
    assert_eq!(using_of(stacked).as_deref(), Some("Bank.BankingStep"));
    let named = "  pin it: .Example(Step(\"add\"))  // typed pins come from [StepBuilder]";
    assert_eq!(using_of(named), None);
    let after = "  pin it: .Example(1)\n  rerun: x\n    // using static Not.This;";
    assert_eq!(using_of(after), None, "only the pin's own note");
}

#[test]
fn a_pins_using_counts_among_the_lines_pins_moved() {
    let pinned = insert(FILE_SCOPED, 12, TYPED, "c1", Some(OWNER)).unwrap();
    let is_it = |line: &str| line.trim_start().starts_with("public void Writes");
    assert_eq!(crate::now_at(&pinned.text, 10, is_it), 11);
}

#[test]
fn a_pin_of_steps_on_threads_breaks_a_line_that_goes_on_past_threads() {
    let source = "        ForAll(Steps(() => new Cache()).Step(\"hit\", cache => cache.Hit()))\n            \
                  .Threads(2).Tries(50).Check();\n";
    let pin = ".Example(Thread(Step(\"hit\")), Thread(Step(\"hit\")))";
    let pinned = insert(source, 1, pin, "c1", None).unwrap();
    assert_eq!(pinned.line, 3);
    let lines: Vec<&str> = pinned.text.lines().collect();
    assert_eq!(
        lines[1..],
        [
            "            .Threads(2)",
            "            .Example(Thread(Step(\"hit\")), Thread(Step(\"hit\"))).Via(\"proptastic: c1\")",
            "            .Tries(50).Check();",
        ]
    );
    let (removed, _) = remove(&pinned.text, "c1").unwrap();
    assert_eq!(
        removed.replace("(2)\n            .Tries", "(2).Tries"),
        source,
        "the break stays, and compiles"
    );
}

#[test]
fn a_pin_of_steps_on_threads_goes_after_threads_alone_on_its_line() {
    let source = "        ForAll(hits)\n            .Threads(2)\n            .Tries(50)\n            \
                  .Check();\n";
    let pinned = insert(source, 1, ".Example(Thread(), Thread())", "c1", None).unwrap();
    assert_eq!(pinned.line, 3);
    assert_eq!(pinned.text.lines().nth(3), Some("            .Tries(50)"));
    let spaced = "        ForAll(hits)\n            .Threads( 2 )  .Check();\n";
    let pinned = insert(spaced, 1, ".Example(Thread(), Thread())", "c1", None).unwrap();
    assert_eq!(pinned.text.lines().nth(3), Some("            .Check();"));
}

#[test]
fn a_pin_of_steps_on_threads_goes_after_threads_on_the_forall_line() {
    let source = "        ForAll(hits).Threads(2)\n            .Tries(50)\n            .Check();\n";
    let pinned = insert(source, 1, ".Example(Thread(), Thread())", "c1", None).unwrap();
    assert_eq!(pinned.line, 2, "after the ForAll line, Threads and all");
    let joined = "        ForAll(hits).Threads(2).Tries(50).Check();\n";
    let pinned = insert(joined, 1, ".Example(Thread(), Thread())", "c1", None).unwrap();
    assert_eq!(
        pinned.text,
        "        ForAll(hits).Threads(2)\n            .Example(Thread(), Thread()).Via(\"proptastic: \
         c1\")\n            .Tries(50).Check();\n"
    );
    let ended = "        ForAll(hits).Threads(2);\n";
    assert_eq!(
        insert(ended, 1, ".Example(Thread())", "c1", None),
        Err(Refused::OneLine)
    );
}

#[test]
fn a_note_is_read_only_as_a_pins_whole_using() {
    assert_eq!(
        using_of("  rerun: x  // using static Not.This;"),
        None,
        "no pin"
    );
    let unended = "  pin it: .Example(Write([0]))  // using static Buffers.Tests.WrittenStep";
    assert_eq!(using_of(unended), None);
    let longer = "  pin it:\n    .Example(1)\n  rerun: proptastic run --only='A.Long#Name' \
                  --seed=0x1\n    // using static Not.This;";
    assert_eq!(using_of(longer), None, "a fact after the pin ends it");
    for owner in ["1Bad.Step", "Good.1bad", "Good.b-d", "Good..Step"] {
        let note = format!("  pin it: .Example(1)  // using static {owner};");
        assert_eq!(using_of(&note), None, "{owner}");
    }
}

#[test]
fn only_a_using_as_proptastic_marks_it_is_its_own() {
    assert!(is_marked(
        "    using static Bank.BankingStep; // proptastic: c0a1f"
    ));
    for line in [
        "using static Bank.BankingStep; // proptastic: c",
        "using static Bank.BankingStep; // proptastic: cxyz",
        "using static Bank.BankingStep; // proptastic: c12z",
        "using static Bank.BankingStep; // proptastic: 012",
        "using static Bank.Banking-Step; // proptastic: c1",
        "using static Bank.BankingStep; // mine: c1",
    ] {
        assert!(!is_marked(line), "{line}");
    }
    let source = "using Xunit;\nusing static A.Step; // proptastic: c1\n";
    assert_eq!(
        marked_usings(source).first().map(|found| found.line),
        Some(2)
    );
}

#[test]
fn a_global_using_is_one_of_the_files_usings() {
    let source = "global using static Proptastic.Properties;\nnamespace A;\n\nclass B\n{\n    \
                  void C()\n    {\n        ForAll(D)\n            .Check();\n    }\n}\n";
    let pinned = insert(source, 8, TYPED, "c1", Some(OWNER)).unwrap();
    assert_eq!(pinned.using.map(|found| found.line), Some(2));
}

#[test]
fn a_file_with_no_namespace_takes_the_using_above_its_first_declaration() {
    let source = "// a header\n[assembly: Foo]\nclass B\n{\n    void C()\n    {\n        ForAll(D)\n            \
                  .Check();\n    }\n}";
    let pinned = insert(source, 7, TYPED, "c1", Some(OWNER)).unwrap();
    assert_eq!(pinned.using.map(|found| found.line), Some(2));
    assert!(!pinned.text.ends_with('\n'), "no line ending added");
    assert_eq!(remove(&pinned.text, "c1").unwrap().0, source);
}

#[test]
fn a_using_keeps_the_files_line_endings() {
    let crlf = GLOBAL_ONLY.replace('\n', "\r\n");
    let pinned = insert(&crlf, 8, TYPED, "c1", Some(OWNER)).unwrap();
    assert!(
        pinned
            .text
            .starts_with("using static Buffers.Tests.WrittenStep; // proptastic: c1\r\n\r\n")
    );
    assert_eq!(remove(&pinned.text, "c1").unwrap().0, crlf);
}

#[test]
fn only_the_blank_line_a_using_brought_goes_with_it() {
    let joined = "using static A.Step; // proptastic: c1\nnamespace A;\n\nclass B {}\n";
    assert_eq!(without_marked(joined), "namespace A;\n\nclass B {}\n");
    let blanks = "using static A.Step; // proptastic: c1\n\n\nnamespace A;\n";
    assert_eq!(without_marked(blanks), "\nnamespace A;\n");
}

#[test]
fn a_chain_spaced_before_threads_is_broken_after_it() {
    let source = "        ForAll(hits) .Threads(2).Check();\n";
    let pinned = insert(source, 1, ".Example(Thread(), Thread())", "c1", None).unwrap();
    assert_eq!(
        pinned.text.lines().next(),
        Some("        ForAll(hits) .Threads(2)")
    );
}

#[test]
fn a_using_statement_in_a_method_is_no_directive() {
    let source = "namespace A;\n\nclass B\n{\n    void C()\n    {\n        using var scope = held;\n        \
                  ForAll(D)\n            .Check();\n    }\n}\n";
    let pinned = insert(source, 8, TYPED, "c1", Some(OWNER)).unwrap();
    assert_eq!(pinned.using.map(|found| found.line), Some(1));
}

#[test]
fn a_types_name_may_hold_underscores() {
    let note = "  pin it: .Example(1)  // using static _Bank.My_Steps;";
    assert_eq!(using_of(note).as_deref(), Some("_Bank.My_Steps"));
}

#[test]
fn a_line_broken_after_threads_keeps_the_files_line_endings() {
    let source = "        ForAll(hits)\r\n            .Threads(2).Check();";
    let pinned = insert(source, 1, ".Example(Thread(), Thread())", "c1", None).unwrap();
    assert_eq!(
        pinned.text,
        "        ForAll(hits)\r\n            .Threads(2)\r\n            .Example(Thread(), \
         Thread()).Via(\"proptastic: c1\")\r\n            .Check();"
    );
}
