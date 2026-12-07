//! The model of the desk's decision, a process of its own that speaks proptastic's model protocol
//! (`proptastic::Model`): it names itself and its outcomes, then answers each try's values, one
//! order, with whether it fits.

use std::io::{BufRead, Write};

use serde_json::{Value, json};

// snippet: follows-model
/// The decision, written to be obviously right.
fn fits(order: &Value) -> Option<bool> {
    let number = |component: &str| order.get(component)?.as_i64();
    Some(number("held")? + number("quantity")? <= number("limit")?)
}

/// First the model's name and outcomes, then one answer for each
/// order in: the try's values, `[{"held": 0, "quantity": 1, …}]`.
fn main() -> std::io::Result<()> {
    let mut out = std::io::stdout().lock();
    let outcomes = [
        json!({"name": "fits", "about": "the order fits within the limit"}),
        json!({"name": "breach", "about": "the order would breach the limit"}),
    ];
    writeln!(
        out,
        "{}",
        json!({"model": "Desk.can_execute", "outcomes": outcomes})
    )?;
    out.flush()?;
    for line in std::io::stdin().lock().lines() {
        let values: Value = serde_json::from_str(&line?).unwrap_or_default();
        let answer = match fits(&values[0]) {
            Some(true) => json!({"outcome": "fits", "answer": true}),
            Some(false) => json!({"outcome": "breach", "answer": false}),
            None => json!({"error": format!("not an order: {values}")}),
        };
        writeln!(out, "{answer}")?;
        out.flush()?;
    }
    Ok(())
}
// end snippet
