//! Builds the docs' models before their tests: each spec's state graph, `models/tla/<M>.dot`,
//! dumped by TLC, and the Lean models in `models/lean`, as a project of a reader's does:
//!
//! ```text
//! PROPTASTIC_TLC=path/to/tla2tools.jar cargo run -p docs --example models
//! ```

fn main() {
    proptastic::models::build();
}
