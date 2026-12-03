use super::*;

#[test]
fn a_propertys_header_is_its_class_and_method() {
    assert_eq!(
        header_of("com.example.SortTest#sortKeepsSize()"),
        "SortTest#sortKeepsSize"
    );
    assert_eq!(header_of("Outer$Inner#holds(int)"), "Inner#holds");
    assert_eq!(header_of("Plain"), "Plain#");
}

#[test]
fn a_counterexample_is_shown_on_one_line() {
    assert_eq!(one_line("year = 1"), "year = 1");
    assert_eq!(
        one_line("steps:\n  add(1)\n\n  remove(1)\n"),
        "steps: · add(1) · remove(1)"
    );
}

#[test]
fn counts_have_their_noun() {
    assert_eq!(counted(1, "proposal", "proposals"), "1 proposal");
    assert_eq!(counted(1_200, "proposal", "proposals"), "1,200 proposals");
}
