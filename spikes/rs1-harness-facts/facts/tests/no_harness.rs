//! A test target with `harness = false`: its own `main`, no libtest.

fn main() {
    harness_facts::record("no_harness", "");
}
