//! A stateful test following a TLA+ spec (decisions 34, 36 and 37), as a test runs it: in a test
//! binary of its own, under libtest, with the models in `tests/models` (`PROPTASTIC_MODELS`). Each
//! case runs one of the ignored tests below in a child process and reads what libtest printed. The
//! graphs there are those the Java edition committed, which `proptastic::models` dumps the same.

use std::collections::BTreeMap;
use std::process::{Command, Output};

use proptastic::{Steps, elements, for_all, spec, steps};
use serde::Serialize;

/// Runs the ignored test `name` alone in a child process, under `variables` and no other
/// `PROPTASTIC_*` setting but the models', and gives whether it passed and what it printed.
// `cfg(test)` marks a helper as a test's, where clippy lets `unwrap` stand as its assertion.
#[cfg(test)]
fn child(name: &str, variables: &[(&str, &str)]) -> (bool, String) {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command.args([
        name,
        "--exact",
        "--ignored",
        "--test-threads=1",
        "--nocapture",
    ]);
    let colour = [
        "NO_COLOR",
        "FORCE_COLOR",
        "CLICOLOR_FORCE",
        "CARGO_TERM_COLOR",
    ];
    for (key, _) in std::env::vars_os() {
        let name = key.to_string_lossy();
        if name.starts_with("PROPTASTIC_") || colour.contains(&&*name) {
            command.env_remove(key);
        }
    }
    let dir = std::env::temp_dir().join(format!("proptastic-specs-{}", std::process::id()));
    command
        .env("PROPTASTIC_DIR", dir)
        .env("PROPTASTIC_CORPUS", "off")
        .env("PROPTASTIC_REPLAY", "false")
        .env("PROPTASTIC_MODELS", "tests/models")
        .envs(variables.iter().copied());
    let Output {
        status,
        stdout,
        stderr,
    } = command.output().unwrap();
    let printed = String::from_utf8_lossy(&stdout).into_owned() + &String::from_utf8_lossy(&stderr);
    (status.success(), printed)
}

/// A counter, as spec Counter says: `i` its count.
#[derive(Serialize)]
struct Counted {
    i: u32,
}

/// Counts one at a time, or, `batched`, four at a time, as a counter that adds its increments to
/// the total only once it has four does: `get` is the total and what's pending, but a fourth
/// increment loses them.
#[derive(Debug, Default)]
struct Counter {
    total: u32,
    pending: u32,
    batched: bool,
}

impl Counter {
    fn increment(&mut self) {
        if !self.batched {
            self.total += 1;
            return;
        }
        self.pending += 1;
        if self.pending == 4 {
            self.pending = 0;
            self.total += self.pending;
        }
    }

    fn reset(&mut self) {
        self.total = 0;
        self.pending = 0;
    }

    fn get(&self) -> u32 {
        self.total + self.pending
    }
}

fn counting(batched: bool) -> Steps<Counter> {
    steps(move || Counter {
        batched,
        ..Counter::default()
    })
    .step("increment", (), |counter, ()| counter.increment())
    .step("reset", (), |counter, ()| counter.reset())
}

fn counter_spec() -> proptastic::Spec<Counter> {
    spec(
        "Counter",
        |counter: &Counter| Counted { i: counter.get() },
        |counter| counter.get() <= 8,
    )
}

#[test]
#[ignore = "run by a_counter_follows_its_spec, in a child process"]
fn the_counter_follows_its_spec() {
    for_all(counting(false))
        .seed(0x5eed)
        .follows(counter_spec());
}

#[test]
fn a_counter_follows_its_spec() {
    let (passed, printed) = child("the_counter_follows_its_spec", &[]);
    assert!(passed, "{printed}");
    assert!(
        printed.contains(
            "followed spec Counter sha256:989bea44 on 100 runs (TLC: 10 states, 17 of 19 edges \
             reached) · actions Increment 292 · Reset 324 · left the model 0%\n"
        ),
        "{printed}"
    );
    assert!(
        printed.contains(
            "  how sure: 0 of 100 runs failed, so under 3% of runs drawn this way fail it (95% \
             confidence)"
        ),
        "{printed}"
    );
}

#[test]
#[ignore = "run by a_batched_counter_doesn_t_follow_it, in a child process"]
fn the_batched_counter_follows_its_spec() {
    for_all(counting(true)).seed(0x5eed).follows(counter_spec());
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
#[ignore = "run by an_action_that_never_comes_up_fails_the_pass, in a child process"]
fn the_counter_never_resets() {
    let never = steps(Counter::default).step("increment", (), |counter, ()| counter.increment());
    for_all(never).seed(0x5eed).follows(counter_spec());
}

#[test]
fn an_action_that_never_comes_up_fails_the_pass() {
    let (passed, printed) = child("the_counter_never_resets", &[]);
    assert!(!passed, "{printed}");
    assert!(
        printed.contains(
            "spec Counter's action Reset never came up in 100 runs (seed 0x5eed), so following \
             it said nothing of that step: widen the steps, or say why it can't with \
             .unreachable(\"Reset\", \"…\")"
        ),
        "{printed}"
    );
}

#[test]
#[ignore = "run by an_unreachable_action_is_said, in a child process"]
fn the_counter_says_it_never_resets() {
    let never = steps(Counter::default).step("increment", (), |counter, ()| counter.increment());
    for_all(never)
        .seed(0x5eed)
        .unreachable("Reset", "nothing resets it")
        .follows(counter_spec());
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

/// The orders, as spec Reserve's config names them.
const ORDERS: [&str; 3] = ["A", "B", "C"];
const QUANTITY: i64 = 15;
const LIMIT: i64 = 100;

/// A trading desk, as spec Reserve says: its position, what it's reserved, and each order's
/// status. A `racing` desk checks the limit against its position alone, not what it's reserved.
#[derive(Debug, Clone, Serialize)]
struct Desk {
    position: i64,
    reserved: i64,
    status: BTreeMap<String, String>,
    #[serde(skip)]
    racing: bool,
}

impl Desk {
    fn new(racing: bool) -> Self {
        Self {
            position: 80,
            reserved: 0,
            status: ORDERS
                .iter()
                .map(|o| (o.to_string(), "new".into()))
                .collect(),
            racing,
        }
    }

    /// Moves `order` from `from` to `to`, whether it was `from`.
    fn moved(&mut self, order: &str, from: &str, to: &str) -> bool {
        let Some(status) = self.status.get_mut(order).filter(|status| *status == from) else {
            return false;
        };
        *status = to.to_string();
        true
    }

    fn reserve(&mut self, order: &str) {
        let held = if self.racing { 0 } else { self.reserved };
        let fits = self.position + held + QUANTITY <= LIMIT;
        if fits && self.moved(order, "new", "approved") {
            self.reserved += QUANTITY;
        } else if !fits {
            self.moved(order, "new", "rejected");
        }
    }

    fn execute(&mut self, order: &str) {
        if self.moved(order, "approved", "done") {
            self.position += QUANTITY;
            self.reserved -= QUANTITY;
        }
    }

    fn crash(&mut self, order: &str) {
        self.moved(order, "approved", "crashed");
    }

    fn expire(&mut self, order: &str) {
        if self.moved(order, "crashed", "expired") {
            self.reserved -= QUANTITY;
        }
    }
}

fn desk(racing: bool) -> Steps<Desk> {
    let orders = || elements(ORDERS.map(str::to_string));
    steps(move || Desk::new(racing))
        .step("reserve", orders(), |desk, order| desk.reserve(&order))
        .step("execute", orders(), |desk, order| desk.execute(&order))
        .step("crash", orders(), |desk, order| desk.crash(&order))
        .step("expire", orders(), |desk, order| desk.expire(&order))
}

/// Spec Reserve, as TLC checked it with three orders: the desk's state, as the spec names it.
fn reserve_spec() -> proptastic::Spec<Desk> {
    spec("Reserve", Desk::clone, |_| true)
}

#[test]
#[ignore = "run by a_desk_follows_its_spec, in a child process"]
fn the_desk_follows_its_spec() {
    for_all(desk(false)).seed(0x5eed).follows(reserve_spec());
}

#[test]
fn a_desk_follows_its_spec() {
    let (passed, printed) = child("the_desk_follows_its_spec", &[]);
    assert!(passed, "{printed}");
    assert!(
        printed.contains("followed spec Reserve 1 on 100 runs (TLC: 154 states, "),
        "{printed}"
    );
    assert!(
        printed.contains(" of 204 edges reached) · actions Reserve "),
        "{printed}"
    );
    assert!(printed.contains(" · left the model 0%\n"), "{printed}");
}

#[test]
#[ignore = "run by a_racing_desk_doesn_t_follow_it, in a child process"]
fn the_racing_desk_follows_its_spec() {
    for_all(desk(true)).seed(0x5eed).follows(reserve_spec());
}

/// What a racing desk's failure leads with, the invariants' line after it.
const RACED: &str = "does not follow spec Reserve 1 (TLA+)\nstep 2 is not one spec Reserve \
                     allows: reserve(\"B\")\n  allowed position = 80, reserved = 15, status = \
                     {A=approved, B=rejected, C=new}\n  did     position = 80, reserved = 30, \
                     status = {A=approved, B=approved, C=new}\n  differs reserved 15 → 30 · \
                     status[B] rejected → approved\n";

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

/// A `JAVA_HOME` of the test's own, in `directory`, whose `java` says what TLC says of spec
/// Reserve's invariants on a racing desk's state, so the failure says it without starting a JVM.
/// TLC itself is checked on that state in the library's own tests.
#[cfg(test)]
#[cfg(unix)]
fn judging_java(directory: &std::path::Path) -> String {
    use std::os::unix::fs::PermissionsExt;
    let java = directory.join("bin/java");
    std::fs::create_dir_all(directory.join("bin")).unwrap();
    let script = "#!/bin/sh\n[ -n \"$PROPTASTIC_FAKE_PROBE\" ] && exit 0\ngrep -q 'reserved = 30' \
                  ReserveHolds.tla && echo '<<\"Within\", TRUE>>' && echo '<<\"Accounted\", TRUE>>'\n";
    std::fs::write(&java, script).unwrap();
    std::fs::set_permissions(&java, std::fs::Permissions::from_mode(0o755)).unwrap();
    // Linux won't run a file another thread's fork still holds open for writing: wait until it
    // will.
    let probe = || {
        Command::new(&java)
            .env("PROPTASTIC_FAKE_PROBE", "1")
            .status()
    };
    while probe().is_err_and(|error| error.raw_os_error() == Some(26)) {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    directory.to_str().unwrap().to_string()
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
#[ignore = "run by a_spec_with_no_graph_says_how_to_dump_one, in a child process"]
fn follows_a_spec_with_no_graph() {
    let no_graph = spec(
        "Missing",
        |counter: &Counter| Counted { i: counter.get() },
        |_| true,
    );
    for_all(counting(false)).seed(0x5eed).follows(no_graph);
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
