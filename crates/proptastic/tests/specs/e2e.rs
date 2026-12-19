//! The tests here that start a process or wait on the clock: the end-to-end tier, which the
//! unit tier skips (`cargo xtask tiers`).

use super::*;

#[test]
fn a_counter_follows_its_spec() {
    let (passed, printed) = child("the_counter_follows_its_spec", &[]);
    assert!(passed, "{printed}");
    assert!(
        printed.contains(
            "followed spec Counter sha256:989bea44 on 1,000 runs (TLC: 10 states, 18 of 19 edges \
             reached) · actions Increment 3,274 · Reset 3,546 · left the model 0%\n"
        ),
        "{printed}"
    );
    assert!(
        printed.contains(
            "  how sure: 0 of 1,000 runs failed, so under 0.3% of runs drawn this way fail it (95% \
             confidence)"
        ),
        "{printed}"
    );
}

#[test]
fn a_batched_counter_doesn_t_follow_it() {
    let (passed, printed) = child("the_batched_counter_follows_its_spec", &[]);
    assert!(!passed, "{printed}");
    assert!(
        printed.contains(
            "does not follow spec Counter sha256:989bea44 (TLA+)\nstep 4 is not one spec Counter \
             allows: increment()\n  allowed i = 4\n  did     i = 0\n  differs i 4 → 0\n\n\
             the_batched_counter_follows_its_spec failed after "
        ),
        "{printed}"
    );
    assert!(
        printed.contains(
            "  shrunk steps:\n    1. increment()\n    2. increment()\n    3. increment()\n    4. \
             increment()\n"
        ),
        "{printed}"
    );
}

#[test]
fn an_action_that_never_comes_up_fails_the_pass() {
    let (passed, printed) = child("the_counter_never_resets", &[]);
    assert!(!passed, "{printed}");
    assert!(
        printed.contains(
            "spec Counter's action Reset never came up in 1,000 runs (seed 0x5eed), so following \
             it said nothing of that step: widen the steps, or say why it can't with \
             .unreachable(\"Reset\", \"…\")"
        ),
        "{printed}"
    );
}

#[test]
fn an_unreachable_action_is_said() {
    let (passed, printed) = child("the_counter_says_it_never_resets", &[]);
    assert!(passed, "{printed}");
    assert!(
        printed.contains(" · Reset unreachable (nothing resets it) · left the model "),
        "{printed}"
    );
}

#[test]
fn a_desk_follows_its_spec() {
    let (passed, printed) = child("the_desk_follows_its_spec", &[]);
    assert!(passed, "{printed}");
    assert!(
        printed.contains("followed spec Reserve 1 on 2,000 runs (TLC: 154 states, "),
        "{printed}"
    );
    assert!(
        printed.contains(" of 204 edges reached) · actions Reserve "),
        "{printed}"
    );
    assert!(printed.contains(" · left the model 0%\n"), "{printed}");
}

#[test]
fn a_racing_desk_doesn_t_follow_it() {
    let (passed, printed) = child("the_racing_desk_follows_its_spec", &[]);
    assert!(!passed, "{printed}");
    let unchecked = "  invariants Within, Accounted not checked: set PROPTASTIC_TLC to TLC's \
                     tla2tools.jar\n\nthe_racing_desk_follows_its_spec failed after ";
    assert!(
        printed.contains(&format!("{RACED}{unchecked}")),
        "{printed}"
    );
    assert!(
        printed.contains("    1. reserve(\"A\")\n    2. reserve(\"B\")\n"),
        "{printed}"
    );
}

#[cfg(unix)]
#[test]
fn tlc_says_which_invariants_a_racing_desk_keeps() {
    let jdk = std::env::temp_dir().join(format!("proptastic-specs-jdk-{}", std::process::id()));
    let home = judging_java(&jdk);
    let (passed, printed) = child(
        "the_racing_desk_follows_its_spec",
        &[("PROPTASTIC_TLC", "tla2tools.jar"), ("JAVA_HOME", &home)],
    );
    let _ = std::fs::remove_dir_all(&jdk);
    assert!(!passed, "{printed}");
    let kept = "  keeps   invariants Within, Accounted\n\nthe_racing_desk_follows_its_spec failed";
    assert!(printed.contains(&format!("{RACED}{kept}")), "{printed}");
}

#[test]
fn a_spec_with_no_graph_says_how_to_dump_one() {
    let (passed, printed) = child("follows_a_spec_with_no_graph", &[]);
    assert!(!passed, "{printed}");
    let graph = std::path::Path::new("tests/models")
        .join("tla")
        .join("Missing.dot");
    let said = format!(
        "proptastic: couldn't read spec Missing's graph {}: run TLC with -dump dot,actionlabels",
        graph.display()
    );
    assert!(printed.contains(&said), "{printed}");
}
