use std::path::PathBuf;

use super::*;

fn counter() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/models/tla/Counter.dot")
}

/// A node line, as TLC writes one: its id and its variables, filled when it's initial.
fn node_line(id: &str, label: &str, filled: bool) -> String {
    let style = if filled { ",style = filled" } else { "" };
    format!("{id} [label=\"{label}\"{style}]")
}

fn edge_line(from: &str, to: &str) -> String {
    format!("{from} -> {to} [label=\"FollowedNext\",color=\"black\",fontcolor=\"black\"];")
}

#[test]
fn a_graph_is_its_states_its_initial_ones_and_its_steps() {
    let graph = Graph::read("Counter", &counter()).unwrap();
    assert_eq!(graph.states.len(), 10);
    assert_eq!(graph.edges, 19);
    assert_eq!(graph.actions, ["Increment", "Reset"]);
    assert_eq!(graph.initial.len(), 1);
    let start = graph.state(&graph.initial[0]).unwrap();
    assert_eq!(start.get("i"), Some(&Value::Number("0".into())));
    assert_eq!(
        start.get("last"),
        Some(&Value::Seq(vec![Value::Text("Init".into())]))
    );
    assert_eq!(
        graph.variables().into_iter().collect::<Vec<_>>(),
        ["i", "last"]
    );
    let from = &graph.initial[0];
    let increments = &graph.next[&format!("{from} Increment")];
    assert_eq!(increments.len(), 1);
    let one = graph.state(&increments[0]).unwrap();
    assert_eq!(one.get("i"), Some(&Value::Number("1".into())));
    assert_eq!(graph.state("nowhere"), None);
    assert!(Graph::default().variables().is_empty());
}

#[test]
fn an_edge_is_named_by_the_last_it_reaches_or_else_its_label() {
    let text = [
        node_line("1", "/\\\\ last = <<\\\"Init\\\">>", true),
        node_line("1", "/\\\\ last = <<\\\"Init\\\">>", true),
        node_line("2", "/\\\\ last = 7", false),
        node_line("-3", "/\\\\ last = <<\\\"Go\\\">>", false),
        node_line("4", "/\\\\ last = <<>>", false),
        node_line("5", "/\\\\ last = <<1>>", false),
        edge_line("1", "2"),
        edge_line("1", "-3"),
        edge_line("1", "-3"),
        edge_line("1", "4"),
        edge_line("1", "5"),
        edge_line("1", "9"),
    ]
    .join("\n");
    let graph = Graph::of("Spec", &text).unwrap();
    assert_eq!(graph.initial, ["1"]);
    assert_eq!(graph.actions, ["FollowedNext", "Go"]);
    assert_eq!(graph.next["1 Go"], ["-3"]);
    assert_eq!(graph.next["1 FollowedNext"], ["2", "4", "5", "9"]);
    assert_eq!(graph.edges, 6);
}

#[test]
fn a_graph_without_last_or_with_a_value_it_can_t_read_is_refused() {
    let without = node_line("1", "/\\\\ i = 0", true);
    assert_eq!(
        Graph::of("Counter", &without).unwrap_err(),
        "proptastic: spec Counter's graph has no `last` history variable, which says which step \
         each edge is: dump it from the module proptastic::models::build writes, which adds it, \
         or a step the code silently drops would pass, as every spec allows a step that changes \
         nothing"
    );
    let unread = node_line("1", "/\\\\ i = <<", true);
    assert_eq!(
        Graph::of("Counter", &unread).unwrap_err(),
        "proptastic: spec Counter's graph: not a TLA+ value: expected a value at 2 of <<"
    );
    let missing = PathBuf::from("models/tla/Missing.dot");
    assert_eq!(
        Graph::read("Missing", &missing).unwrap_err(),
        "proptastic: couldn't read spec Missing's graph models/tla/Missing.dot: run TLC with \
         -dump dot,actionlabels"
    );
}

#[test]
fn a_line_is_an_edge_a_node_or_neither() {
    let edge = edge(&edge_line("-1", "2")).unwrap();
    assert_eq!((edge.from.as_str(), edge.to.as_str()), ("-1", "2"));
    assert_eq!(edge.label, "FollowedNext");
    assert!(super::edge("a -> 2 [label=\"X\"]").is_none());
    assert!(super::edge("1 -> b [label=\"X\"]").is_none());
    assert!(super::edge("1 -> 2 [label=\"X Y\"]").is_none());
    assert!(super::edge("1 -> 2 [label=\"\"]").is_none());
    assert!(super::edge("1 -> 2").is_none());
    assert_eq!(
        node(r#"7 [label="a \"b\" c",style = filled]"#),
        Some(("7", r#"a \"b\" c"#, true))
    );
    assert_eq!(node(r#"7 [label="a\\"]"#), Some(("7", r"a\\", false)));
    assert_eq!(node(r#"x [label="a"]"#), None);
    assert_eq!(node(r#"7 [label="open"#), None);
    assert_eq!(node("nodesep=0.35;"), None);
    assert!(!id("-"));
    assert!(!id(""));
    assert!(id("-12"));
}

#[test]
fn a_label_s_escapes_are_undone_and_its_variables_read() {
    assert_eq!(unescaped(r#"a\\n\nb\"c\"#), "a\\n\nb\"c\\");
    let label = "/\\ i = 1\n/\\ s = \"x\ny\"\n/\\ bad name = 2\n/\\ none";
    let state = variables(label).unwrap();
    assert_eq!(state.get("i"), Some(&Value::Number("1".into())));
    assert_eq!(state.get("s"), Some(&Value::Text("x\ny".into())));
    assert_eq!(state.len(), 2);
    let alone = variables("i = 3").unwrap();
    assert_eq!(alone.get("i"), Some(&Value::Number("3".into())));
    assert!(variables(" = 3").unwrap().is_empty());
}

#[test]
fn every_state_must_keep_last_and_names_may_have_underscores() {
    let text = [
        node_line(
            "1",
            "/\\\\ last = <<\\\"Init\\\">>\\n/\\\\ my_count = 0",
            true,
        ),
        node_line("2", "/\\\\ my_count = 1", false),
    ]
    .join("\n");
    assert!(Graph::of("Spec", &text).is_err());
    let underscored = format!(
        "{}\n{}\n{}",
        node_line(
            "1",
            "/\\\\ last = <<\\\"Init\\\">>\\n/\\\\ my_count = 0",
            true
        ),
        node_line("2", "/\\\\ last = 7\\n/\\\\ my_count = 1", false),
        "1 -> 2 [label=\"Followed_Next\"];"
    );
    let graph = Graph::of("Spec", &underscored).unwrap();
    assert_eq!(graph.actions, ["Followed_Next"]);
    assert!(graph.states["1"].contains_key("my_count"));
    assert!(!id("1a"));
    assert!(!id("a1"));
}

#[test]
fn each_filled_state_is_an_initial_one() {
    let text = [
        node_line("1", "/\\\\ last = <<\\\"Init\\\">>", true),
        node_line("2", "/\\\\ last = <<\\\"Init\\\">>", true),
    ]
    .join("\n");
    assert_eq!(Graph::of("Spec", &text).unwrap().initial, ["1", "2"]);
}
