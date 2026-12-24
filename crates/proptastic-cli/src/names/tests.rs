use super::*;
use proptastic_files::manifest::{Profile, Seeded};

/// A property of the manifest's, its id, class and method as given.
fn property(id: &str, class: &str, method: &str) -> Named {
    Named::from(Property {
        id: id.into(),
        class: class.into(),
        method: method.into(),
        signature: method.into(),
        key: id.into(),
        domains: String::new(),
        seed: "0x1".into(),
        seeded: Seeded::Random,
        tries: 100,
        budget: None,
        profile: Profile::Local,
        at: None,
        task: None,
    })
}

fn java(class: &str, method: &str) -> Named {
    property(&format!("{class}#{method}()"), class, method)
}

fn swift(class: &str, method: &str) -> Named {
    property(&format!("{class}/{method}"), class, method)
}

#[test]
fn a_java_property_is_named_from_its_outermost_class_without_its_package() {
    let deep = java("com.example.NestedTest$Inner$Deeper", "keepsSizeDeep");
    assert_eq!(header(&deep), "NestedTest$Inner$Deeper#keepsSizeDeep");
    assert_eq!(innermost(&deep), "Deeper#keepsSizeDeep");
    let top = java("com.example.SortTest", "sortKeepsSize");
    assert_eq!(header(&top), "SortTest#sortKeepsSize");
    assert_eq!(innermost(&top), "SortTest#sortKeepsSize");
    let unpackaged = java("NestedTest$Inner", "keepsSize");
    assert_eq!(header(&unpackaged), "NestedTest$Inner#keepsSize");
    assert_eq!(innermost(&unpackaged), "Inner#keepsSize");
}

#[test]
fn a_rust_property_is_named_by_its_path_within_its_binary() {
    let deep = property(
        "bank tests::inner::keeps_size_deep",
        "bank tests::inner",
        "keeps_size_deep",
    );
    assert_eq!(header(&deep), "tests::inner::keeps_size_deep");
    assert_eq!(innermost(&deep), "inner::keeps_size_deep");
    let top = property("bank::transfers sums", "bank::transfers", "sums");
    assert_eq!(
        (header(&top), innermost(&top)),
        ("sums".into(), "sums".into())
    );
    let binary = property(
        "bank::bin/teller tests::prints",
        "bank::bin/teller tests",
        "prints",
    );
    assert_eq!(header(&binary), "tests::prints");
    let own = property("totals", "shop", "totals");
    assert_eq!(
        (header(&own), innermost(&own)),
        ("totals".into(), "totals".into())
    );
    let own_in_a_module = property("totals", "shop tests", "totals");
    assert_eq!(header(&own_in_a_module), "tests::totals");
}

#[test]
fn a_swift_property_is_named_by_its_suites_after_its_module() {
    let deep = swift("LedgerTests.Outer.Inner", "keepsSizeDeep()");
    assert_eq!(header(&deep), "Outer.Inner/keepsSizeDeep()");
    assert_eq!(innermost(&deep), "Inner/keepsSizeDeep()");
    let suite = swift("LedgerTests.Balances", "sharesAreFair()");
    assert_eq!(header(&suite), "Balances/sharesAreFair()");
    assert_eq!(innermost(&suite), "Balances/sharesAreFair()");
    let free = swift("LedgerTests", "keepsTheTotal()");
    assert_eq!(header(&free), "keepsTheTotal()");
    assert_eq!(innermost(&free), "keepsTheTotal()");
}

#[test]
fn a_display_name_shows_after_the_name_as_the_edition_s_literal() {
    let mut named = java("com.example.SortTest$WhenSorting", "keepsSizeNamed");
    assert_eq!(shown(&named), "SortTest$WhenSorting#keepsSizeNamed");
    named.display_name = Some("sorting keeps every element".into());
    assert_eq!(
        shown(&named),
        "SortTest$WhenSorting#keepsSizeNamed (\"sorting keeps every element\")"
    );
    named.display_name = Some("a \"quoted\" \\ name\n\u{202e}\u{1f600}\u{e0001}".into());
    assert_eq!(
        shown(&named),
        "SortTest$WhenSorting#keepsSizeNamed (\"a \\\"quoted\\\" \\\\ name\\n\\u202e\u{1f600}\\udb40\\udc01\")"
    );
    let mut swift = swift("LedgerTests.Outer", "keepsSize()");
    swift.display_name = Some("tab\there \u{202e}\u{e0001}".into());
    assert_eq!(
        shown(&swift),
        "Outer/keepsSize() (\"tab\\there \\u{202e}\\u{e0001}\")"
    );
    let labelled = with_display("bank tests::total".into(), &swift);
    assert!(
        labelled.starts_with("bank tests::total (\"tab"),
        "{labelled}"
    );
}

fn csharp(class: &str, method: &str) -> Named {
    property(&format!("{class}#{method}"), class, method)
}

#[test]
fn a_csharp_property_is_named_from_its_outermost_class_without_its_namespace() {
    let nested = csharp("Bank.Tests.AccountTests+Transfers", "KeepsTotal");
    assert_eq!(header(&nested), "AccountTests+Transfers#KeepsTotal");
    assert_eq!(innermost(&nested), "Transfers#KeepsTotal");
    let top = csharp("Sort.Tests.SortTests", "KeepsSize");
    assert_eq!(header(&top), "SortTests#KeepsSize");
    assert_eq!(innermost(&top), "SortTests#KeepsSize");
    let generic = csharp("Bank.Box`1[Int32]", "Keeps");
    assert_eq!(header(&generic), "Box`1[Int32]#Keeps");
    assert_eq!(innermost(&generic), "Box`1[Int32]#Keeps");
    let global = csharp("Global+Inner", "Keeps");
    assert_eq!(header(&global), "Global+Inner#Keeps");
    assert_eq!(innermost(&global), "Inner#Keeps");
}

#[test]
fn a_csharp_display_name_is_a_csharp_literal() {
    let mut named = csharp("Bank.AccountTests", "KeepsTotal");
    named.display_name = Some("tab\there \u{202e}\u{1f600}\u{e0001}".into());
    assert_eq!(
        shown(&named),
        "AccountTests#KeepsTotal (\"tab\\there \\u202e\u{1f600}\\U000e0001\")"
    );
}

/// C#'s `\u` takes four hex digits, so a character past U+FFFF is `\U` and eight.
#[test]
fn a_csharp_escape_past_four_digits_is_its_long_form() {
    assert_eq!(unicode('\u{ffff}', Edition::Csharp), "\\uffff");
    assert_eq!(unicode('\u{10000}', Edition::Csharp), "\\U00010000");
}
