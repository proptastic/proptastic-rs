use super::*;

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
    let pinned = insert(SORT, 6, ".Example([0, 1])", "cda70c181").unwrap();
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
    let pinned = insert(source, 1, ".Example(1, 0)", "c00000001").unwrap();
    assert_eq!(pinned.line, 4);
    assert_eq!(
        pinned.text.lines().nth(3),
        Some("            .Example(1, 0).Via(\"proptastic: c00000001\")")
    );
    let spans =
        "    ForAll(Integers())\n        .Example(\n            1)\n        .Check(x => { });\n";
    assert_eq!(
        insert(spans, 1, ".Example(2)", "c1"),
        Err(Refused::ExampleSpans(2))
    );
}

#[test]
fn a_chain_kept_on_one_line_is_broken_before_its_next_call() {
    let source = "    [Fact]\n    public void Reverses() => ForAll(Lists(Integers())).Check(xs => \
                  Assert.Equal(xs, Reversed(xs)));\n";
    let pinned = insert(source, 2, ".Example([0, 1])", "cda70c181").unwrap();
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
    assert_eq!(insert(ended, 1, ".Example(1)", "c1"), Err(Refused::OneLine));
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
    let pinned = insert(SORT, 6, ".Example([0, 1])", "cda70c181").unwrap();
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
