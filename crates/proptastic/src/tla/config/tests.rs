use std::path::PathBuf;

use super::*;
use crate::tla::tlc::Work;

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/models/tla")
}

/// A config of `text` alone.
fn config(text: &str) -> Config {
    Config {
        config: text.to_string(),
        ..Config::default()
    }
}

#[test]
fn a_spec_s_config_and_modules_are_read_beside_its_graph() {
    let reserve = Config::beside("Reserve", &fixture());
    assert_eq!(reserve.name, "Reserve");
    assert_eq!(reserve.directory, fixture());
    assert!(reserve.config.contains("INVARIANT Accounted"));
    // Its own module, then the one it extends, without comments.
    assert!(reserve.sources.contains("Reserve(o) =="));
    assert!(reserve.sources.contains("Within == position <= Limit"));
    assert!(!reserve.sources.contains("version: 1"));
    assert_eq!(reserve.invariants(), ["Within", "Accounted"]);
    assert_eq!(reserve.variables(), ["reserved", "position", "status"]);
    assert_eq!(reserve.model_values(), ["A", "B", "C"]);
    assert_eq!(
        reserve.values(),
        [
            ("Orders".to_string(), "{A, B, C}".to_string()),
            ("Quantity".into(), "15".into()),
            ("Start".into(), "80".into()),
            ("Limit".into(), "100".into()),
            ("Crashes".into(), "TRUE".into()),
            ("Leases".into(), "TRUE".into()),
        ]
    );
    // Desk has no config of its own, and Missing nothing at all.
    for nothing in ["Desk", "Missing"] {
        let none = Config::beside(nothing, &fixture());
        assert_eq!((none.config, none.sources), (String::new(), String::new()));
    }
}

#[test]
fn a_spec_with_a_config_but_no_module_has_neither() {
    let work = Work::new().unwrap();
    work.write("Lone.cfg", "INIT Init").unwrap();
    let lone = Config::beside("Lone", &work.path);
    assert_eq!((lone.config, lone.sources), (String::new(), String::new()));
}

#[test]
fn the_constants_give_a_module_of_proptastic_s_the_spec_s_values() {
    let reserve = Config::beside("Reserve", &fixture());
    assert_eq!(
        reserve.constants_config(),
        "CONSTANTS\n    Orders = {A, B, C}\n    Quantity = 15\n    Start = 80\n    Limit = 100\n    \
         Crashes = TRUE\n    Leases = TRUE\n\nCONSTANTS\n    A = A\n    B = B\n    C = C\n"
    );
    assert_eq!(config("INIT Init").constants_config(), "");
    assert_eq!(
        config("CONSTANT Max = 8").constants_config(),
        "CONSTANTS Max = 8\n"
    );
}

#[test]
fn a_config_s_sections_run_to_the_next_keyword() {
    let both = config(
        "CONSTANTS a = 1 \\* one\n(* b = 9 *) CONSTANT b = {x,\n y} INVARIANTS P Q INVARIANT R \
         SPECIFICATIONS S",
    );
    assert_eq!(
        both.values(),
        [
            ("a".to_string(), "1".to_string()),
            ("b".into(), "{x, y}".into())
        ]
    );
    assert_eq!(both.invariants(), ["P", "Q", "R", "SPECIFICATIONS", "S"]);
    assert_eq!(both.model_values(), ["x", "y"]);
    // A name a constant has, and a boolean, aren't model values; a later value for a name wins.
    let named = config("CONSTANTS a = b b = TRUE c = {a, FALSE} a = 2");
    assert_eq!(
        named.values(),
        [
            ("b".to_string(), "TRUE".to_string()),
            ("c".into(), "{a, FALSE}".into()),
            ("a".into(), "2".into()),
        ]
    );
    assert!(named.model_values().is_empty());
    assert_eq!(config("INIT Init").invariants(), Vec::<String>::new());
    assert_eq!(config("").values(), []);
    assert_eq!(config("CONSTANT = 1 x =").values(), []);
    assert_eq!(
        config("CONSTANT open = {a").values(),
        [("open".to_string(), "{a".to_string())]
    );
}

#[test]
fn the_variables_are_each_declaration_s_names() {
    let sources = Config {
        sources: "VARIABLE x\nVARIABLES y , z\nVARIABLE x, w q\nVARIABLES\n(* none *)".into(),
        ..Config::default()
    };
    assert_eq!(sources.variables(), ["x", "y", "z", "w"]);
}

#[test]
fn comments_are_taken_out() {
    assert_eq!(uncommented("a (* b \\* c *) d \\* e\nf"), "a   d \nf");
    assert_eq!(uncommented("a \\* (* b\nc *) d"), "a \nc *) d");
    assert_eq!(uncommented("a (* open"), "a  ");
    assert_eq!(uncommented("a \\* end"), "a ");
    assert_eq!(words("a1 _b 2c (x)"), ["a1", "_b", "x"]);
}

#[test]
fn a_spec_s_modules_are_it_and_those_it_extends_there() {
    let found = modules(&fixture(), "Reserve");
    let names: Vec<String> = found
        .iter()
        .map(|module| module.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["Reserve.tla", "Desk.tla"]);
    let work = Work::new().unwrap();
    work.write("A.tla", "EXTENDS B, Naturals\n").unwrap();
    work.write("B.tla", "EXTENDS A\n").unwrap();
    work.write("C.tla", "EXTENDSB\n").unwrap();
    assert_eq!(modules(&work.path, "A").len(), 2);
    assert_eq!(modules(&work.path, "C").len(), 1);
    assert!(modules(&work.path, "D").is_empty());
}

#[test]
fn a_spec_s_version_is_its_comment_else_a_hash_of_its_sources_else_its_graph_s() {
    let graph = fixture().join("Reserve.dot");
    assert_eq!(version("Reserve", &fixture(), &graph), "1");
    // As the Java edition's golden names spec Counter.
    let counter = fixture().join("Counter.dot");
    assert_eq!(version("Counter", &fixture(), &counter), "sha256:989bea44");
    let work = Work::new().unwrap();
    work.write("G.dot", "digraph {}").unwrap();
    let named = version("G", &work.path, &work.path.join("G.dot"));
    assert_eq!(
        named,
        format!(
            "graph {}",
            version::hash(&work.path, &[work.path.join("G.dot")])
        )
    );
    assert!(named.starts_with("graph sha256:"));
    work.write("G.tla", "\\* version: two words\n\\* version: \n")
        .unwrap();
    let hashed = version("G", &work.path, &work.path.join("G.dot"));
    assert_eq!(
        hashed,
        version::hash(&work.path, &[work.path.join("G.tla")])
    );
    work.write("G.cfg", "INIT Init").unwrap();
    let with_config = version("G", &work.path, &work.path.join("G.dot"));
    let both = [work.path.join("G.tla"), work.path.join("G.cfg")];
    assert_eq!(with_config, version::hash(&work.path, &both));
    work.write("G.tla", "\\* version: 2.0  \n").unwrap();
    assert_eq!(version("G", &work.path, &work.path.join("G.dot")), "2.0");
}

#[test]
fn a_constant_s_value_is_read_past_its_braces() {
    let braced =
        config("CONSTANTS a = {x=1} b = 2 My_Limit = 3 S = {p, q} T = {p} u = v{w} y = z}w");
    assert_eq!(
        braced.values(),
        [
            ("a".to_string(), "{x=1}".to_string()),
            ("b".into(), "2".into()),
            ("My_Limit".into(), "3".into()),
            ("S".into(), "{p, q}".into()),
            ("T".into(), "{p}".into()),
            ("u".into(), "v".into()),
            ("y".into(), "z".into()),
        ]
    );
    // Each model value once, however many constants name it.
    assert_eq!(braced.model_values(), ["x", "p", "q", "v", "z"]);
    let plurals = config("PROPERTIES p CONSTRAINTS c ACTION_CONSTRAINTS a INVARIANT i");
    assert_eq!(plurals.invariants(), ["i"]);
}

#[test]
fn a_braced_value_ends_at_its_brace() {
    assert_eq!(
        config("CONSTANTS S = {p}T = 1").values(),
        [
            ("S".to_string(), "{p}".to_string()),
            ("T".into(), "1".into())
        ]
    );
}
