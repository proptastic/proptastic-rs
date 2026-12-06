//! A spec's state graph, as TLC dumps it with `-dump dot,actionlabels` (decision 34): each state
//! and its variables, the initial ones filled, and each edge, its action named by the `last` its
//! target keeps, `<<"Reserve", A>>`, which the module `Followed` writes adds.

use std::collections::{BTreeSet, HashMap};
use std::path::Path;

use super::value::{self, State, Value};

/// Every state TLC reached and every step between them.
#[derive(Debug, Default)]
pub(crate) struct Graph {
    /// Each state by the id TLC gave it.
    pub states: HashMap<String, State>,
    /// The states the spec starts from, in the graph's order.
    pub initial: Vec<String>,
    /// For a state and an action, `from action`, the states the action reaches, in the graph's
    /// order.
    pub next: HashMap<String, Vec<String>>,
    /// The spec's actions, in the order the graph first takes them.
    pub actions: Vec<String>,
    /// How many edges it has.
    pub edges: usize,
}

/// An edge as TLC dumped it: its states, and the label TLC gave its action.
struct Edge {
    from: String,
    to: String,
    label: String,
}

impl Graph {
    /// Spec `name`'s graph from the file at `path`, or why it can't be followed.
    pub(crate) fn read(name: &str, path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|_| {
            format!(
                "proptastic: couldn't read spec {name}'s graph {}: run TLC with -dump \
                 dot,actionlabels",
                path.display()
            )
        })?;
        Self::of(name, &text)
    }

    /// Spec `name`'s graph from TLC's `text`, or why it can't be followed: a state's value that
    /// can't be read, or no `last`.
    pub(crate) fn of(name: &str, text: &str) -> Result<Self, String> {
        let mut graph = Self::default();
        let mut edges = Vec::new();
        for line in text.lines() {
            if let Some(edge) = edge(line) {
                edges.push(edge);
            } else if let Some((id, label, filled)) = node(line) {
                let state = variables(&unescaped(label))
                    .map_err(|why| format!("proptastic: spec {name}'s graph: {why}"))?;
                graph.node(id, state, filled);
            }
        }
        if graph
            .states
            .values()
            .any(|state| !state.contains_key("last"))
        {
            return Err(format!(
                "proptastic: spec {name}'s graph has no `last` history variable, which says which \
                 step each edge is: dump it from the module proptastic::models::build writes, \
                 which adds it, or a step the code silently drops would pass, as every spec \
                 allows a step that changes nothing"
            ));
        }
        for edge in edges {
            graph.edge(edge);
        }
        Ok(graph)
    }

    /// State `id`, initial when it's `filled`.
    fn node(&mut self, id: &str, state: State, filled: bool) {
        self.states.insert(id.to_string(), state);
        if filled && !self.initial.iter().any(|known| known == id) {
            self.initial.push(id.to_string());
        }
    }

    /// An edge, its action named by the `last` it reaches, `<<"Reserve", A>>`: a module
    /// proptastic wrote labels every edge with the relation's own name.
    fn edge(&mut self, edge: Edge) {
        let recorded = self
            .states
            .get(&edge.to)
            .and_then(|state| match state.get("last") {
                Some(Value::Seq(last)) => match last.first() {
                    Some(Value::Text(action)) => Some(action.clone()),
                    _ => None,
                },
                _ => None,
            });
        let action = recorded.unwrap_or(edge.label);
        let reached = self
            .next
            .entry(format!("{} {action}", edge.from))
            .or_default();
        if !reached.contains(&edge.to) {
            reached.push(edge.to);
        }
        if !self.actions.contains(&action) {
            self.actions.push(action);
        }
        self.edges += 1;
    }

    /// The spec's state `id`; none when the graph has no such state, as an edge to one it never
    /// named.
    pub(crate) fn state(&self, id: &str) -> Option<&State> {
        self.states.get(id)
    }

    /// The variables the graph's states have, `last` among them.
    pub(crate) fn variables(&self) -> BTreeSet<String> {
        self.states
            .values()
            .next()
            .map(|state| state.keys().cloned().collect())
            .unwrap_or_default()
    }
}

/// `-5167631918536747601 -> 1045069758526690793 [label="FollowedNext",…];`: an edge.
fn edge(line: &str) -> Option<Edge> {
    let (from, rest) = line.split_once(" -> ")?;
    let (to, rest) = rest.split_once(" [label=\"")?;
    let label = rest.split('"').next().unwrap_or_default();
    let words =
        |text: &str| !text.is_empty() && text.chars().all(|c| c.is_alphanumeric() || c == '_');
    (id(from) && id(to) && words(label)).then(|| Edge {
        from: from.to_string(),
        to: to.to_string(),
        label: label.to_string(),
    })
}

/// `5019211211640029179 [label="/\\ i = 0",style = filled]`: a state's id, its label as written,
/// and whether it's filled, as an initial state is.
fn node(line: &str) -> Option<(&str, &str, bool)> {
    let (id_text, rest) = line.split_once(" [label=\"")?;
    if !id(id_text) {
        return None;
    }
    let mut escaped = false;
    let end = rest.char_indices().find_map(|(at, c)| {
        let ends = c == '"' && !escaped;
        escaped = c == '\\' && !escaped;
        ends.then_some(at)
    })?;
    Some((id_text, &rest[..end], rest[end..].contains("filled")))
}

/// Whether `text` is a state's id: digits, perhaps after a `-`.
fn id(text: &str) -> bool {
    let digits = text.strip_prefix('-').unwrap_or(text);
    !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit())
}

/// TLC's escapes in a label undone: `\\`, `\n` and `\"`.
fn unescaped(label: &str) -> String {
    let mut out = String::new();
    let mut chars = label.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }
    out
}

/// `/\ position = 80\n/\ status = (A :> "new")`: each variable, its value read.
fn variables(label: &str) -> Result<State, String> {
    let mut state = State::new();
    for line in label.split("\n/\\ ") {
        let line = line.strip_prefix("/\\ ").unwrap_or(line);
        let Some((name, text)) = line.split_once(" = ") else {
            continue;
        };
        if !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_') {
            state.insert(name.to_string(), value::read(text)?);
        }
    }
    Ok(state)
}

#[cfg(test)]
mod tests;
