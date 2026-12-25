//! The tests that drive the traces' runs: a failure says more by TLC once it's shown, so these
//! are the end-to-end tier's, which the unit tier skips (`cargo xtask tiers`). Their steps are
//! judged by a judge of their own, as the spec would judge them, so none starts TLC.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::path::Path;

use super::*;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/models/tla")
}

/// Spec BigCounter, which has no graph, its state given by `variables`, within the model up to
/// `most`.
fn big<V: serde::Serialize>(variables: impl Fn(&u32) -> V + 'static, most: u32) -> Spec<u32> {
    crate::tla::spec(
        ("BigCounter", fixtures().join("BigCounter.dot")),
        variables,
        move |count| *count <= most,
    )
}

/// The count as spec BigCounter's variable `i`.
fn counted(count: &u32) -> BTreeMap<&'static str, u32> {
    BTreeMap::from([("i", *count)])
}

/// `spec`'s runs followed by traces, TLC's jar `tlc`, the actions `unreachable` names left out.
fn traces_of(
    spec: &Spec<u32>,
    tlc: Option<PathBuf>,
    unreachable: Vec<(String, String)>,
) -> Result<Traces<u32>, String> {
    let traced = TracedSpec::beside("BigCounter", &fixtures())?.unwrap();
    let invariants = Invariants::of(traced.config.clone(), tlc, false);
    let version = "sha256:685ac333".to_string();
    Traces::new(spec, traced, version, invariants, unreachable)
}

/// Spec BigCounter's runs followed by traces, with no TLC: nothing is judged.
fn unjudged() -> Traces<u32> {
    traces_of(&big(counted, 1_000), None, Vec::new()).unwrap()
}

/// Spec BigCounter's runs followed by traces, each step judged as the spec would, counting in
/// `asked` each time the steps are judged; a failure shows the count.
fn judged(asked: &Rc<Cell<u32>>) -> Traces<u32> {
    judged_keeping(asked, &Rc::default())
}

/// [`judged`]'s traces, keeping in `sizes` how many steps each judgment had.
fn judged_keeping(asked: &Rc<Cell<u32>>, sizes: &Rc<RefCell<Vec<usize>>>) -> Traces<u32> {
    let traces = traces_of(&big(counted, 1_000), Some(fixtures()), Vec::new()).unwrap();
    let (asked, sizes) = (Rc::clone(asked), Rc::clone(sizes));
    let text: Text<u32> = Rc::new(|count: &u32| format!("count {count}"));
    traces
        .judged_by(Box::new(move |_, steps, judged| {
            asked.set(asked.get() + 1);
            sizes.borrow_mut().push(judged.len());
            Ok(judged
                .iter()
                .map(|step| (*step, counter_allows(steps, *step)))
                .collect())
        }))
        .shown_by(Some(text))
}

/// What spec BigCounter says of `step`: it starts at 0, an increment adds one and a reset goes
/// back to 0.
fn counter_allows(steps: &TracedSteps, step: TracedStep) -> Verdict {
    let count = |state: usize| match &steps.state_of(state)["i"] {
        Value::Number(digits) => digits.parse::<u64>().unwrap(),
        other => panic!("{other:?}"),
    };
    let allowed = if step.first() {
        count(step.before) == 0
    } else if steps.last_of(step.last) == &Value::Seq(vec![Value::Text("Increment".into())]) {
        count(step.after) == count(step.before) + 1
    } else {
        count(step.after) == 0
    };
    if allowed {
        Verdict::Taken
    } else {
        Verdict::NotAllowed
    }
}

/// The steps taken, each by its name, with nothing to draw.
fn taken(names: &[&str]) -> Vec<Said> {
    names
        .iter()
        .map(|name| named_said(name, &(), Pins::default()))
        .collect()
}

/// A run of `traces` from 0 that takes the steps `names`, the count each reached `counts`: the
/// first failure, if one.
fn ran(traces: &Traces<u32>, names: &[&str], counts: &[u32]) -> Result<(), Left> {
    traces.start(&0)?;
    let said = taken(names);
    for (index, count) in counts.iter().enumerate() {
        traces.step(count, &said[..=index])?;
    }
    traces.end()
}

/// What the pass says, with no runs to be sure from.
fn claimed(traces: &Traces<u32>) -> String {
    traces.claim(0, false, &Pointed::new())
}

fn again() -> Again {
    Again {
        seed: " (seed 0x5eed)".into(),
        rerun: "\n  rerun: PROPTASTIC_SEED=0x5eed cargo test".into(),
    }
}

#[test]
fn runs_with_no_tlc_are_counted_and_the_pass_says_their_steps_weren_t_checked() {
    let traces = unjudged();
    ran(&traces, &["increment", "increment", "reset"], &[1, 2, 0]).unwrap();
    ran(&traces, &["increment"], &[1]).unwrap();
    assert!(traces.judges_later());
    assert_eq!(traces.failed_later(), Ok(false));
    assert_eq!(
        claimed(&traces),
        "followed spec BigCounter sha256:685ac333 on 2 runs (TLC traces: 4 steps, 3 distinct) · \
         actions Increment 3 · Reset 1 · left the model 0%\n! the steps weren't checked: set \
         PROPTASTIC_TLC to TLC's tla2tools.jar"
    );
    assert!(traces.floor(&again()).is_ok());
}

#[test]
fn a_state_past_the_model_or_tlc_s_integers_leaves_it_for_the_rest_of_its_run() {
    let traces = traces_of(&big(counted, 2), None, Vec::new()).unwrap();
    let names = ["increment", "increment", "increment", "reset"];
    ran(&traces, &names, &[1, 2, 3, 0]).unwrap();
    ran(&traces, &["increment"], &[1]).unwrap();
    // A run that starts outside the model leaves it at its start: none of its steps count.
    traces.start(&5).unwrap();
    traces.step(&0, &taken(&["reset"])).unwrap();
    assert!(
        claimed(&traces).starts_with(
            "followed spec BigCounter sha256:685ac333 on 3 runs (TLC traces: 3 steps, 2 \
             distinct) · actions Increment 3 · Reset 0 · left the model 50%"
        ),
        "{}",
        claimed(&traces)
    );
    let wide = |count: &u32| BTreeMap::from([("i", u64::from(*count) << 31)]);
    let wide = traces_of(&big(wide, 9), None, Vec::new()).unwrap();
    ran(&wide, &["increment", "reset"], &[1, 0]).unwrap();
    let claim = claimed(&wide);
    assert!(
        claim.contains(
            "(TLC traces: 0 steps, 0 distinct) · actions Increment 0 · Reset 0 · left the model \
             100%"
        ),
        "{claim}"
    );
}

#[test]
fn a_step_whose_argument_is_past_tlc_s_integers_leaves_the_model() {
    let traces = unjudged();
    traces.start(&0).unwrap();
    let past = named_said("increment", &4_294_967_296_u64, Pins::default());
    traces.step(&1, &[past]).unwrap();
    let claim = claimed(&traces);
    assert!(
        claim.contains("(TLC traces: 0 steps, 0 distinct)"),
        "{claim}"
    );
    assert!(claim.contains("left the model 100%"), "{claim}");
}

#[test]
fn a_state_that_isn_t_every_variable_of_the_spec_and_only_those_is_refused() {
    let lacking = |_: &u32| BTreeMap::from([("j", 0)]);
    let lacking = traces_of(&big(lacking, 9), None, Vec::new()).unwrap();
    let refused = lacking.start(&0).unwrap_err();
    assert_eq!(
        refused.message,
        "proptastic: spec BigCounter has no graph, so TLC judges each step from the whole state, \
         and the state doesn't give its variable i"
    );
    assert_eq!(refused.key, "spec BigCounter");
    assert!(refused.through.is_none());
    let extra = |count: &u32| BTreeMap::from([("i", *count), ("j", 0)]);
    let extra = traces_of(&big(extra, 9), None, Vec::new()).unwrap();
    assert_eq!(
        extra.step(&1, &taken(&["increment"])).unwrap_err().message,
        "proptastic: spec BigCounter has no graph, so TLC judges each step from the whole state, \
         and j isn't one of its variables"
    );
    let unwritten = traces_of(&big(|count: &u32| *count, 9), None, Vec::new()).unwrap();
    assert_eq!(
        unwritten.start(&0).unwrap_err().message,
        "proptastic: spec(…)'s variables are a struct or a map of each variable's value, and they \
         gave 0"
    );
}

#[test]
fn an_action_the_spec_hasn_t_got_is_refused_and_one_said_unreachable_must_not_come_up() {
    let spec = big(counted, 9);
    let unknown = vec![("Decrement".to_string(), "never".to_string())];
    let refused = traces_of(&spec, None, unknown).err().unwrap();
    assert!(refused.contains("Decrement"), "{refused}");
    let said = vec![("Reset".to_string(), "it never resets".to_string())];
    let traces = traces_of(&spec, None, said).unwrap();
    ran(&traces, &["increment"], &[1]).unwrap();
    assert!(traces.floor(&again()).is_ok());
    ran(&traces, &["reset"], &[0]).unwrap();
    assert_eq!(
        traces.floor(&again()).err().unwrap().message,
        "spec BigCounter's action Reset came up 1 time (seed 0x5eed), but .unreachable said: it \
         never resets\n  rerun: PROPTASTIC_SEED=0x5eed cargo test"
    );
}

#[test]
fn every_step_the_runs_took_is_judged_once_after_they_all_ran() {
    let asked = Rc::new(Cell::new(0));
    let traces = judged(&asked);
    ran(&traces, &["increment", "reset"], &[1, 0]).unwrap();
    ran(&traces, &["increment", "reset"], &[1, 0]).unwrap();
    assert_eq!(asked.get(), 0);
    assert_eq!(traces.failed_later(), Ok(false));
    assert_eq!(asked.get(), 1);
    assert_eq!(traces.failed_later(), Ok(false));
    assert_eq!(asked.get(), 1, "nothing new to judge");
    assert!(!traces.progress.borrow().judging);
    let claim = claimed(&traces);
    assert!(
        claim.starts_with(
            "followed spec BigCounter sha256:685ac333 on 2 runs (TLC traces: 4 steps, 2 \
             distinct) · actions Increment 2 · Reset 2 · left the model 0%"
        ),
        "{claim}"
    );
    assert!(!claim.contains("weren't checked"), "{claim}");
}

#[test]
fn a_step_tlc_doesn_t_allow_fails_the_run_that_took_it_when_run_again() {
    let asked = Rc::new(Cell::new(0));
    let traces = judged(&asked);
    let names = ["increment", "increment", "increment"];
    ran(&traces, &names, &[1, 2, 0]).unwrap();
    assert_eq!(traces.failed_later(), Ok(true));
    assert!(
        traces.progress.borrow().judging,
        "each step is judged as it's taken"
    );
    let left = ran(&traces, &names, &[1, 2, 0]).unwrap_err();
    assert_eq!(
        left.message,
        "does not follow spec BigCounter sha256:685ac333 (TLA+)\nstep 3 is not one spec \
         BigCounter allows: increment()"
    );
    assert_eq!(left.key, "spec BigCounter");
    let through = left.through.unwrap();
    assert_eq!(through.taken.len(), 3);
    assert_eq!(through.state.as_deref(), Some("count 0"));
    assert_eq!(asked.get(), 1, "the steps were judged once");
    // A run of steps judged already, which the spec allows, passes.
    ran(&traces, &["increment", "increment"], &[1, 2]).unwrap();
    assert_eq!(asked.get(), 1);
}

#[test]
fn a_step_not_yet_judged_waits_for_its_run_s_end_and_fails_there() {
    let asked = Rc::new(Cell::new(0));
    let traces = judged(&asked);
    traces.judging(true);
    traces.start(&0).unwrap();
    let said = taken(&["increment", "increment", "reset"]);
    traces.step(&1, &said[..1]).unwrap();
    traces.step(&3, &said[..2]).unwrap();
    traces.step(&0, &said).unwrap();
    assert_eq!(asked.get(), 0, "judged at the run's end");
    assert_eq!(traces.progress.borrow().pending.len(), 4);
    let left = traces.end().unwrap_err();
    assert_eq!(asked.get(), 1);
    assert!(
        left.message
            .ends_with("step 2 is not one spec BigCounter allows: increment()"),
        "{}",
        left.message
    );
    assert_eq!(left.through.unwrap().state.as_deref(), Some("count 3"));
    assert!(traces.progress.borrow().pending.is_empty());
    assert!(traces.end().is_ok(), "nothing waits");
    // A step not judged yet, taken before one TLC refused, fails first.
    let names = ["increment", "reset", "increment", "increment"];
    let left = ran(&traces, &names, &[2, 0, 1, 3]).unwrap_err();
    assert!(
        left.message
            .ends_with("step 1 is not one spec BigCounter allows: increment()"),
        "{}",
        left.message
    );
    assert_eq!(asked.get(), 2);
    // And when those TLC hasn't judged are allowed, the one it refused fails.
    let names = ["reset", "increment", "increment"];
    let left = ran(&traces, &names, &[0, 1, 3]).unwrap_err();
    assert!(
        left.message
            .ends_with("step 3 is not one spec BigCounter allows: increment()"),
        "{}",
        left.message
    );
    assert_eq!(asked.get(), 3, "only the reset from 0 was new");
}

#[test]
fn a_run_that_starts_where_the_spec_doesn_t_fails_at_its_first_state() {
    let asked = Rc::new(Cell::new(0));
    let traces = judged(&asked);
    traces.judging(true);
    traces.start(&7).unwrap();
    let left = traces.end().unwrap_err();
    assert_eq!(
        left.message,
        "the state steps start from, {i=7}, isn't one of spec BigCounter's initial states"
    );
    let through = left.through.unwrap();
    assert!(through.taken.is_empty());
    assert_eq!(through.state.as_deref(), Some("count 7"));
    assert_eq!((left.more.0)(), "", "a first state says no more");
    // Judged already, a second such run fails at its start.
    assert!(traces.start(&7).is_err());
}

#[test]
fn what_tlc_couldn_t_judge_fails_the_property() {
    let traces = traces_of(&big(counted, 9), Some(fixtures()), Vec::new()).unwrap();
    ran(&traces, &["increment"], &[1]).unwrap();
    let unjudged_steps = "proptastic: nothing judges spec BigCounter's steps".to_string();
    assert_eq!(traces.failed_later(), Err(unjudged_steps.clone()));
    traces.judging(true);
    traces.start(&0).unwrap();
    assert_eq!(traces.end().unwrap_err().message, unjudged_steps);
    // Without TLC, a run's end judges nothing.
    let unchecked = unjudged();
    unchecked.judging(true);
    ran(&unchecked, &["increment"], &[1]).unwrap();
    assert!(claimed(&unchecked).contains("weren't checked"));
}

#[test]
fn a_try_run_again_for_nondeterminism_is_no_run_of_the_spec() {
    let traces = unjudged();
    crate::checker::now(crate::health::again(async {
        traces.start(&5).unwrap();
        traces.step(&9, &taken(&["increment"])).unwrap();
    }));
    let claim = claimed(&traces);
    assert!(
        claim.contains("on 0 runs (TLC traces: 0 steps, 0 distinct)"),
        "{claim}"
    );
}

#[test]
fn a_run_that_never_ended_leaves_nothing_for_the_next_to_judge() {
    let asked = Rc::new(Cell::new(0));
    let traces = judged(&asked);
    traces.judging(true);
    traces.start(&0).unwrap();
    // A step the spec doesn't allow, and the run ends without its end: a step panicked.
    traces.step(&3, &taken(&["increment"])).unwrap();
    ran(&traces, &["increment"], &[1]).unwrap();
    assert_eq!(asked.get(), 1);
}

#[test]
fn a_run_that_starts_outside_the_model_judges_nothing() {
    let asked = Rc::new(Cell::new(0));
    let traces = traces_of(&big(counted, 2), Some(fixtures()), Vec::new()).unwrap();
    let counting = Rc::clone(&asked);
    let traces = traces.judged_by(Box::new(move |_, _, judged| {
        counting.set(counting.get() + 1);
        Ok(judged
            .iter()
            .map(|step| (*step, Verdict::NotAllowed))
            .collect())
    }));
    traces.judging(true);
    traces.start(&5).unwrap();
    assert!(traces.progress.borrow().pending.is_empty());
    traces.end().unwrap();
    assert_eq!(asked.get(), 0);
}

#[test]
fn a_step_taken_twice_before_its_run_ends_is_judged_once() {
    let (asked, sizes) = (Rc::new(Cell::new(0)), Rc::default());
    let traces = judged_keeping(&asked, &sizes);
    traces.judging(true);
    let names = ["increment", "reset", "increment"];
    ran(&traces, &names, &[1, 0, 1]).unwrap();
    assert_eq!(*sizes.borrow(), [3], "the first state, 0 → 1 and 1 → 0");
}

/// A spec of two variables, `i` and `j`, whose one action `Up` counts `i` up, in a directory of
/// its own.
fn pair() -> PathBuf {
    static MADE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "proptastic-traces-pair-{}-{}",
        std::process::id(),
        MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let module = "---- MODULE Pair ----\nEXTENDS Naturals\nVARIABLES i, j\nInit == i = 0 /\\ j = \
                  0\nUp == i' = i + 1 /\\ j' = j\nNext == Up\n====\n";
    std::fs::write(dir.join("Pair.tla"), module).unwrap();
    std::fs::write(dir.join("Pair.cfg"), "INIT Init\nNEXT Next\n").unwrap();
    dir
}

/// Spec Pair's runs followed by traces, `i` the count and `j` 0, every step allowed.
fn paired(dir: &Path) -> Traces<u64> {
    let spec = crate::tla::spec(
        ("Pair", dir.join("Pair.dot")),
        |count: &u64| BTreeMap::from([("i", *count), ("j", 0)]),
        |_| true,
    );
    let traced = TracedSpec::beside("Pair", dir).unwrap().unwrap();
    let invariants = Invariants::of(traced.config.clone(), Some(dir.to_path_buf()), false);
    let traces = Traces::new(&spec, traced, "1".into(), invariants, Vec::new()).unwrap();
    traces.judged_by(Box::new(|_, _, judged| {
        Ok(judged.iter().map(|step| (*step, Verdict::Taken)).collect())
    }))
}

#[test]
fn one_variable_past_tlc_s_integers_is_enough_to_leave_the_model() {
    let dir = pair();
    let past = 1_u64 << 31;
    let starting = paired(&dir);
    starting.judging(true);
    starting.start(&past).unwrap();
    assert!(starting.progress.borrow().pending.is_empty());
    let stepping = paired(&dir);
    stepping.start(&0).unwrap();
    stepping.step(&past, &taken(&["up"])).unwrap();
    let claim = claimed_by(&stepping);
    assert!(
        claim.contains("(TLC traces: 0 steps, 0 distinct)"),
        "{claim}"
    );
    assert!(claim.contains("left the model 100%"), "{claim}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// What the pass of spec Pair's traces says.
fn claimed_by(traces: &Traces<u64>) -> String {
    traces.claim(0, false, &Pointed::new())
}
