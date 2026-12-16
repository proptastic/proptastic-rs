//! The tests here that start a process or wait on the clock: the end-to-end tier, which the
//! unit tier skips (`cargo xtask tiers`).

use super::*;

#[test]
fn a_model_that_can_t_start_says_how_to_build_it() {
    let models = scratch();
    let Some(Unstarted::Unavailable(unavailable)) = lean("TradingDesk").start(&models).err() else {
        panic!("a Lean model that can't start is unavailable");
    };
    let refused = Unstarted::Unavailable(unavailable).said();
    let lean = models.join("lean");
    let program = lean.join(".lake/build/bin").join("trading-desk");
    let starts = format!(
        "proptastic: couldn't start the model {} (",
        program.display()
    );
    assert!(refused.starts_with(&starts), "{refused}");
    let ends = format!("): run `lake build` in {}", lean.display());
    assert!(refused.ends_with(&ends), "{refused}");
    let missing = command(["no-such-model-anywhere", "--flag"]).start(&models);
    let Some(Unstarted::Failed(said)) = missing.err() else {
        panic!("a command that can't start fails");
    };
    assert!(
        said.starts_with("proptastic: couldn't start the model no-such-model-anywhere --flag ("),
        "{said}"
    );
    assert!(said.ends_with(')'), "{said}");
    let _ = std::fs::remove_dir_all(&models);
}
