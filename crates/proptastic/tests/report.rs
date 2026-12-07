//! What a failure says, word for word, held against Java's layout (decisions 13 to 15, 19 to 21,
//! 30, 31 and 35, R6): each case in `report/cases.rs` fails in a child process, as `cargo test` runs it, and its
//! panic message is compared with `tests/goldens/<case>.txt`, so a change to the report is a diff
//! a reviewer reads. The cases in `report/counted.rs` do the same for what `classify`, `require`
//! and the health checks say (decisions 23, 45, 46 and 107), on a failure and on a pass, and those
//! in `report/explored.rs` for what `.exhaustively()` and the explain phase say (decisions 47 and
//! 60), and those in `report/threads.rs` for what steps on threads say (decisions 39, 40 and 109), and those in
//! `report/follows.rs` for what following a model says (decisions 33, 37 and 77), and those in
//! `report/named.rs` for draws named by `#[proptastic::property]` and `.named(…)` (E8, decision
//! 141). The proptastic
//! directory, a fresh one in the system's temporary directory, reads `$DIR` there.
//!
//! `BLESS=1 cargo test -p proptastic --test report` writes the goldens again from what the cases
//! print.

use std::path::{MAIN_SEPARATOR, Path, PathBuf};
use std::process::Command;

#[path = "report/asynchronous.rs"]
mod asynchronous;

#[path = "report/cases.rs"]
mod cases;

#[path = "report/counted.rs"]
mod counted;

#[path = "report/explored.rs"]
mod explored;

#[cfg(unix)]
#[path = "report/follows.rs"]
mod follows;

#[path = "report/foreign.rs"]
mod foreign;

#[path = "report/named.rs"]
mod named;

#[path = "report/rerun.rs"]
mod rerun;

#[path = "report/stateful.rs"]
mod stateful;

#[path = "report/threads.rs"]
mod threads;

/// The variables that would change what a case prints, beyond its own: the settings, the width,
/// backtraces, colour, and nextest's, which change the rerun line's host.
const UNSET: [&str; 7] = [
    "COLUMNS",
    "RUST_BACKTRACE",
    "NO_COLOR",
    "FORCE_COLOR",
    "CLICOLOR_FORCE",
    "CARGO_TERM_COLOR",
    "TERM",
];

/// The test binary itself, to run the ignored test `case` alone in a child process, its files in
/// `dir`, under `variables` and none of the others that change what it prints. It's run as cargo
/// runs it, so the rerun line is cargo's however the tests are run.
#[cfg(test)]
fn case_alone(case: &str, dir: &Path, variables: &[(&str, &str)]) -> Command {
    let mut command = this_binary(dir, variables);
    command.args([case, "--exact", "--ignored", "--test-threads=1"]);
    command
}

/// The test binary itself, its files in `dir`, under `variables` and none of the others that
/// change what a case prints.
#[cfg(test)]
fn this_binary(dir: &Path, variables: &[(&str, &str)]) -> Command {
    let mut command = Command::new(std::env::current_exe().unwrap());
    for (key, _) in std::env::vars_os() {
        let key = key.to_string_lossy().into_owned();
        if key.starts_with("PROPTASTIC_") || key.starts_with("NEXTEST") || UNSET.contains(&&*key) {
            command.env_remove(key);
        }
    }
    command
        .env("CARGO_PKG_NAME", env!("CARGO_PKG_NAME"))
        .env("PROPTASTIC_DIR", dir)
        .env("PROPTASTIC_CORPUS", "off")
        .env("PROPTASTIC_REPLAY", "false")
        .envs(variables.iter().copied());
    command
}

/// Runs the ignored test `case` alone in a child process, its files in `dir`, under `variables`
/// and none of the others that change what it prints, and gives its panic's message.
// `cfg(test)` marks a helper as a test's, where clippy lets `unwrap` stand as its assertion.
#[cfg(test)]
fn failed(case: &str, dir: &Path, variables: &[(&str, &str)]) -> String {
    let output = case_alone(case, dir, variables).output().unwrap();
    message_of(&String::from_utf8_lossy(&output.stdout), dir)
}

/// The panic's message in what a test binary `printed`, its files in `dir`.
#[cfg(test)]
fn message_of(printed: &str, dir: &Path) -> String {
    let after = printed.split_once("panicked at ").unwrap().1;
    let message = after.split_once(":\n").unwrap().1;
    let message = message
        .split_once("\nnote: run with `RUST_BACKTRACE=1`")
        .unwrap()
        .0;
    // The same text on every system: the events' directory as `$DIR/events/`, and the cases'
    // file with `/` between its parts, where Windows writes `\`.
    let events = format!("{}{MAIN_SEPARATOR}", dir.join("events").display());
    message
        .replace(&events, "$DIR/events/")
        .replace(asynchronous::FILE, &asynchronous::FILE.replace('\\', "/"))
        .replace(cases::FILE, &cases::FILE.replace('\\', "/"))
        .replace(counted::FILE, &counted::FILE.replace('\\', "/"))
        .replace(explored::FILE, &explored::FILE.replace('\\', "/"))
        .replace(foreign::FILE, &foreign::FILE.replace('\\', "/"))
        .replace(named::FILE, &named::FILE.replace('\\', "/"))
        .replace(rerun::FILE, &rerun::FILE.replace('\\', "/"))
        .replace(stateful::FILE, &stateful::FILE.replace('\\', "/"))
        .replace(threads::FILE, &threads::FILE.replace('\\', "/"))
}

/// Runs the ignored test `case`, which passes, alone in a child process, with its files in `dir`
/// and its output not captured, under `variables`: what it printed of its own to stdout and to
/// stderr.
#[cfg(test)]
fn printed(case: &str, dir: &Path, variables: &[(&str, &str)]) -> (String, String) {
    let output = case_alone(case, dir, variables)
        .arg("--nocapture")
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    // libtest says the test's name before its output, and `ok` after.
    let name = format!("test {case} ... ");
    let after = stdout.split_once(&name).unwrap().1;
    let own = after.split_once("ok\n").unwrap().0;
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    (own.to_string(), stderr)
}

/// A fresh proptastic directory for `case`.
#[cfg(test)]
fn scratch(case: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("proptastic-report-{case}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// Holds what `case` prints under `variables` against its golden, or writes it with `BLESS=1`.
#[cfg(test)]
fn golden(case: &str, variables: &[(&str, &str)]) {
    let name = case.rsplit("::").next().unwrap();
    let dir = scratch(name);
    let message = failed(case, &dir, variables);
    held(name, &message);
    let _ = std::fs::remove_dir_all(&dir);
}

/// `message` held against `case`'s golden, or written to it with `BLESS=1`.
#[cfg(test)]
fn held(case: &str, message: &str) {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/goldens")
        .join(format!("{case}.txt"));
    if std::env::var_os("BLESS").is_some() {
        std::fs::write(&file, format!("{message}\n")).unwrap();
        return;
    }
    let golden = std::fs::read_to_string(&file).unwrap();
    assert_eq!(message, golden.trim_end_matches('\n'), "{case}");
}

#[test]
fn a_failure_shows_its_input_its_pin_where_it_failed_and_its_event() {
    golden("cases::one_draw", &[]);
}

#[test]
fn several_draws_are_shown_one_after_another_and_pinned_as_a_tuple() {
    golden("cases::several_draws", &[]);
}

#[test]
fn a_tuple_struct_s_fields_are_named_in_a_comment() {
    golden("cases::a_struct_and_a_tuple_struct", &[]);
}

#[test]
fn an_input_with_no_source_form_pins_the_seed() {
    golden("cases::no_source_form", &[]);
}

#[test]
fn an_input_written_as_its_domain_says_pins_as_that() {
    golden("cases::written_as", &[]);
}

#[test]
fn another_crate_s_type_written_as_its_domain_says_pins_as_that() {
    golden("foreign::foreign_written_as", &[]);
}

#[test]
fn a_list_and_a_tuple_of_another_crate_s_type_are_written_through_its_domain() {
    golden("foreign::foreign_in_a_list_and_a_tuple", &[]);
}

/// The pin line `foreign_written_as` prints compiles: `foreign_pinned` pastes it, and fails on it.
#[test]
fn another_crate_s_type_s_pin_line_compiles_and_fails_as_it_did() {
    let written = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/goldens/foreign_written_as.txt"),
    )
    .unwrap();
    let (_, after) = written.split_once("pin it: ").unwrap();
    let pin = after.lines().next().unwrap();
    let pasted = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/report/foreign.rs"),
    )
    .unwrap();
    assert!(pasted.contains(&format!("\n        {pin}\n")), "{pin}");
    golden("foreign::foreign_pinned", &[]);
}

#[test]
fn too_wide_every_fact_stacks_and_breaks_as_rustfmt_breaks_a_call() {
    // Not shrunk, so the input stays too wide to fit.
    golden("cases::too_wide", &[("PROPTASTIC_SHRINK", "false")]);
}

#[test]
fn columns_sets_the_width() {
    golden("cases::narrow", &[("COLUMNS", "40")]);
}

#[test]
fn a_pinned_example_says_which_failed_and_pins_nothing() {
    golden("cases::pinned_example", &[]);
}

#[test]
fn a_check_that_returns_its_failure_says_no_place() {
    golden("cases::returned_err", &[]);
}

#[test]
fn with_events_off_nothing_is_said_to_be_saved() {
    let dir = scratch("events_off");
    let message = failed("cases::one_draw", &dir, &[("PROPTASTIC_EVENTS", "false")]);
    assert!(!message.contains("saved:"), "{message}");
    held("events_off", &message);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn what_a_reader_can_t_see_is_escaped() {
    golden("cases::escaped", &[]);
}

#[test]
fn a_string_long_in_bytes_shrinks_to_everyday_characters() {
    golden("cases::bytes_long", &[]);
}

#[test]
fn a_map_is_written_in_a_stable_order() {
    golden("cases::map_in_order", &[]);
}

#[test]
fn a_count_has_its_thousands_grouped() {
    // Not shrunk, so the message is the failing call's, as found.
    golden("cases::thousands", &[("PROPTASTIC_SHRINK", "false")]);
}

#[test]
fn a_special_double_is_named_in_source() {
    golden("cases::special_double", &[]);
}

#[test]
fn an_infinity_is_shown_as_every_edition_shows_it() {
    golden("cases::infinite_double", &[]);
}

#[test]
fn a_byte_string_shrinks_to_the_fewest_zero_bytes_shown_in_hex() {
    golden("cases::byte_string", &[]);
}

#[test]
fn the_saved_counterexample_fails_first_next_time() {
    let dir = scratch("saved");
    let replay = [("PROPTASTIC_REPLAY", "true")];
    let first = failed("cases::one_draw", &dir, &replay);
    assert!(first.contains(" failed after "), "{first}");
    held("saved", &failed("cases::one_draw", &dir, &replay));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_failure_ends_with_what_classify_counted() {
    golden("counted::classified", &[]);
}

#[test]
fn a_share_surely_too_rare_fails_with_each_label_and_the_table() {
    golden("counted::too_rare", &[]);
}

/// Decision 23: a missed coverage target, a share `require` asked of a class, prints one `!`
/// warning, its second line indented under it, never a second `!`.
#[test]
fn a_missed_coverage_target_prints_one_warning() {
    let dir = scratch("one_warning");
    let message = failed("counted::too_rare", &dir, &[]);
    let warnings: Vec<&str> = message
        .lines()
        .filter(|line| line.trim_start().starts_with('!'))
        .collect();
    assert_eq!(
        warnings,
        ["  ! draw it more often: weighted(…), .edges(…), average_size(…) or a domain of its own"],
        "{message}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_incomplete_share_fails_when_asked() {
    golden("counted::incomplete", &[("PROPTASTIC_INCOMPLETE", "fail")]);
}

#[test]
fn a_failed_health_check_says_what_to_do() {
    golden("counted::unhealthy", &[]);
}

/// Holds what the passing `case` prints to stdout under `variables` against its golden, or writes
/// it with `BLESS=1`; and gives what it printed to stderr.
#[cfg(test)]
fn printed_golden(case: &str, golden: &str, variables: &[(&str, &str)]) -> String {
    let dir = scratch(golden);
    let (stdout, stderr) = printed(case, &dir, variables);
    held(golden, stdout.trim_end_matches('\n'));
    let _ = std::fs::remove_dir_all(&dir);
    stderr
}

#[test]
fn an_incomplete_share_is_said_under_the_pass() {
    printed_golden("counted::incomplete", "incomplete_passes", &[]);
}

#[test]
fn a_pass_prints_what_classify_counted_only_when_asked() {
    let on = [("PROPTASTIC_STATISTICS", "on")];
    printed_golden("counted::statistics_on_a_pass", "statistics_on_a_pass", &on);
    let dir = scratch("statistics_off");
    let (stdout, _) = printed("counted::statistics_on_a_pass", &dir, &[]);
    assert_eq!(stdout, "");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Decision 160: a try that passed and fails when run again from its choices is warned of on
/// stderr, once, and the run still passes; `.allow` says it's fine, and nothing is said.
#[test]
fn a_pass_that_fails_again_warns_nondeterministic() {
    let dir = scratch("comes_and_goes");
    let (stdout, stderr) = printed("counted::comes_and_goes", &dir, &[]);
    assert_eq!(stdout, "");
    assert_eq!(
        stderr,
        "! nondeterministic: try 1 passed, then failed when run again from the same choices\n  ! \
         look for what can change between two runs: a HashMap's or HashSet's order, the clock, \
         threads proptastic doesn't run, or state an earlier try left behind\n  ! or say why it's \
         fine: .allow(\"nondeterministic\", \"…\")\n"
    );
    let _ = std::fs::remove_dir_all(&dir);
    let dir = scratch("comes_and_goes_allowed");
    let (_, stderr) = printed("counted::comes_and_goes_allowed", &dir, &[]);
    assert_eq!(stderr, "");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Decision 160: while shrinking, every 10th candidate is run again, and one that does something
/// else the second time is warned of; the failure is still reported.
#[test]
fn a_shrink_candidate_that_comes_and_goes_warns_nondeterministic() {
    let dir = scratch("shrinks_while_it_comes_and_goes");
    let case = "counted::shrinks_while_it_comes_and_goes";
    let output = case_alone(case, &dir, &[]).output().unwrap();
    let message = message_of(&String::from_utf8_lossy(&output.stdout), &dir);
    assert!(message.contains("is too big"), "{message}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.starts_with("! nondeterministic: shrink candidate 10 failed, then passed when run again"),
        "{stderr}"
    );
    assert_eq!(stderr.matches("! nondeterministic").count(), 1, "{stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn slow_drawing_warns_on_stderr() {
    let dir = scratch("slow");
    let (stdout, stderr) = printed("counted::slow", &dir, &[]);
    let hint = "slow passed 20 tries · this draws 10 values: .exhaustively() checks them all\n";
    assert_eq!(stdout, hint);
    // At least the 1.2 s the draws sleep, and more on a busy machine.
    let took = stderr
        .strip_prefix("proptastic: slow drew slowly: drawing its first 20 tries' values took ")
        .and_then(|rest| rest.split_once(" s,"))
        .and_then(|(seconds, _)| seconds.parse::<f64>().ok());
    assert!(took.is_some_and(|seconds| seconds >= 1.2), "{stderr}");
    assert!(
        stderr.ends_with(
            " s, not counting the checks. Bound the sizes, or say why with .allow(\"slow\", \"…\")\n"
        ),
        "{stderr}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_failure_names_the_draws_that_fail_whatever_their_value() {
    golden("explored::fails_for_any", &[]);
}

#[test]
fn a_property_that_fails_whatever_its_input_names_every_draw() {
    golden("explored::fails_whatever_its_input", &[]);
}

#[test]
fn every_value_fails_on_the_first_that_fails() {
    golden("explored::every_value_fails", &[]);
}

#[test]
fn draws_with_too_many_values_are_refused_naming_the_most() {
    golden("explored::too_many_values", &[]);
}

#[test]
fn a_share_of_every_value_is_too_rare_with_no_bound() {
    golden("explored::exact_share", &[]);
}

#[test]
fn a_pass_of_every_value_says_so_and_what_it_discarded() {
    printed_golden("explored::every_value_passes", "every_value_passes", &[]);
}

#[test]
fn a_random_pass_over_few_values_says_how_to_check_them_all() {
    printed_golden("explored::few_values", "few_values", &[]);
}

#[test]
fn a_broken_invariant_leads_and_the_steps_are_numbered_with_the_state_after() {
    golden("stateful::steps_shrunk", &[]);
}

#[test]
fn steps_too_wide_to_pin_on_a_line_stack_with_the_note_under_the_pin() {
    golden("stateful::steps_stacked", &[]);
}

#[test]
fn a_step_that_returns_an_err_threw() {
    golden("stateful::step_threw", &[]);
}

#[test]
fn a_step_that_panics_failed() {
    golden("stateful::step_failed", &[]);
}

#[test]
fn a_pinned_example_of_steps_lists_them_and_pins_nothing() {
    golden("stateful::steps_example", &[]);
}

#[test]
fn an_enum_s_steps_pin_as_its_values_with_no_note() {
    golden("stateful::enum_steps", &[]);
}

#[test]
fn a_step_shows_the_handles_it_kept_and_pins_them_by_their_numbers() {
    golden("stateful::handles_by_name", &[]);
}

#[test]
fn a_step_builder_s_handles_pin_by_its_references_and_note_their_use() {
    golden("stateful::handles_built", &[]);
}

#[test]
fn a_handle_the_first_steps_kept_is_drawn_on_the_threads() {
    golden("threads::handles_on_threads", &[]);
}

#[test]
fn a_deadlock_is_named_lock_by_lock_and_shown_as_the_interleaving() {
    golden("threads::deadlock", &[]);
}

#[test]
fn a_broken_invariant_after_the_threads_shows_how_they_interleaved() {
    golden("threads::overdrawn", &[]);
}

#[test]
fn the_steps_taken_first_are_numbered_above_the_threads_and_pinned_first() {
    golden("threads::overdrawn_after_first", &[]);
}

#[test]
fn a_pinned_example_on_threads_tries_every_schedule() {
    golden("threads::threads_pinned", &[]);
}

#[test]
fn a_pass_on_threads_says_what_it_searched_and_how_sure() {
    printed_golden("threads::threads_pass", "threads_pass", &[]);
}

#[test]
fn explained_how_sure_has_its_long_form_before_the_guide() {
    let explain = [("PROPTASTIC_EXPLAIN", "1")];
    printed_golden("threads::threads_pass", "threads_pass_explained", &explain);
}

#[test]
fn in_colour_how_sure_and_its_guide_are_painted() {
    let dir = scratch("threads_pass_coloured");
    let variables = [("PROPTASTIC_EXPLAIN", "1"), ("PROPTASTIC_COLOR", "always")];
    let (coloured, _) = printed("threads::threads_pass", &dir, &variables);
    held("threads_pass_coloured", coloured.trim_end_matches('\n'));
    let (plain, _) = printed("threads::threads_pass", &dir, &variables[..1]);
    assert_eq!(strip(&coloured), plain);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Decision 41: the guide is pointed to under the first `how sure:` line a process prints, and
/// under no later one.
#[test]
fn the_guide_is_pointed_to_once_a_process() {
    printed_golden("threads::threads_pass_twice", "threads_pass_twice", &[]);
}

/// Two tests in one process, on two threads at once: one `why:` line between them, whichever
/// passes first.
#[test]
fn tests_side_by_side_point_to_the_guide_once_between_them() {
    let dir = scratch("alongside");
    let output = this_binary(&dir, &[])
        .args([
            "threads::alongside_",
            "--ignored",
            "--test-threads=2",
            "--nocapture",
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let count = |line: &str| stdout.lines().filter(|said| said.starts_with(line)).count();
    assert_eq!(count("  how sure: 0 of 5 runs failed"), 2, "{stdout}");
    assert_eq!(count("       why: https://"), 1, "{stdout}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn answers_no_order_gives_say_what_the_threads_saw_and_the_orders_tried() {
    golden("threads::race", &[]);
}

#[cfg(unix)]
#[test]
fn a_failure_to_follow_a_model_leads_with_the_verdict_then_what_each_said() {
    golden("follows::does_not_follow", &[]);
}

#[cfg(unix)]
#[test]
fn a_pass_names_the_model_its_version_its_outcomes_and_how_sure() {
    printed_golden("follows::followed", "followed", &[]);
}

#[cfg(unix)]
#[test]
fn a_pass_says_why_an_outcome_was_left_out() {
    printed_golden(
        "follows::followed_with_one_unreachable",
        "followed_with_one_unreachable",
        &[],
    );
}

#[cfg(unix)]
#[test]
fn an_outcome_that_never_came_up_fails_with_the_seed() {
    golden("follows::never_came_up", &[]);
}

#[cfg(unix)]
#[test]
fn an_unreachable_outcome_that_came_up_fails_with_the_seed() {
    golden("follows::unreachable_came_up", &[]);
}

#[test]
fn a_failure_ends_with_the_line_that_runs_its_test_again() {
    let dir = scratch("rerun");
    held(
        "rerun",
        &failed("rerun::failing", &dir, &[("PROPTASTIC_SEED", "0x5eed")]),
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Decision 16: the printed command runs exactly the one test, and it fails again from the same
/// seed. The part after `--` runs on this binary, which is the one `-p` and `--test` name.
#[test]
fn the_rerun_line_runs_that_one_test_again_from_its_seed() {
    let dir = scratch("rerun_once");
    let first = failed("rerun::failing", &dir, &[("PROPTASTIC_SEED", "0x5eed")]);
    let line = first
        .lines()
        .find_map(|line| line.trim_start().strip_prefix("rerun: "))
        .unwrap();
    let (variable, command) = line.split_once(' ').unwrap();
    let (cargo, harness) = command.split_once(" -- ").unwrap();
    assert_eq!(cargo, "cargo test -p proptastic --test report");
    let binary = std::env::current_exe().unwrap();
    let stem = binary.file_stem().unwrap().to_string_lossy().into_owned();
    assert!(stem.starts_with("report-"), "{stem}");
    let (name, value) = variable.split_once('=').unwrap();
    let output = this_binary(&dir, &[(name, value)])
        .args(harness.split(' '))
        .args(["--ignored", "--test-threads=1"])
        .output()
        .unwrap();
    let printed = String::from_utf8_lossy(&output.stdout);
    assert!(printed.contains("\nrunning 1 test\n"), "{printed}");
    assert_eq!(message_of(&printed, &dir), first);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Decision 142: a rare failure, found 6,840 tries into `PROPTASTIC_TRIES=20000`, comes back from
/// the printed line in a fresh proptastic directory, as the line keeps the tries; from the seed
/// alone, a default run's 100 tries never reach it.
#[test]
fn a_rare_failure_comes_back_from_its_rerun_line_with_the_tries_it_was_found_in() {
    let dir = scratch("rerun_rare");
    let found = [("PROPTASTIC_SEED", "0x14"), ("PROPTASTIC_TRIES", "20000")];
    let first = failed("rerun::rare", &dir, &found);
    assert!(
        first.contains("failed after 6,840 tries (seed 0x14)"),
        "{first}"
    );
    let line = first
        .lines()
        .find_map(|line| line.trim_start().strip_prefix("rerun: "))
        .unwrap();
    let (variables, harness) = line
        .split_once(" cargo test -p proptastic --test report -- ")
        .unwrap();
    assert_eq!(variables, "PROPTASTIC_SEED=0x14 PROPTASTIC_TRIES=20000");
    let variables: Vec<(&str, &str)> = variables
        .split(' ')
        .map(|variable| variable.split_once('=').unwrap())
        .collect();
    let fresh = scratch("rerun_rare_again");
    let output = this_binary(&fresh, &variables)
        .args(harness.split(' '))
        .args(["--ignored", "--test-threads=1"])
        .output()
        .unwrap();
    let printed = String::from_utf8_lossy(&output.stdout);
    assert_eq!(message_of(&printed, &fresh), first);
    let alone = scratch("rerun_rare_seed");
    let seed_alone = case_alone("rerun::rare", &alone, &found[..1])
        .output()
        .unwrap();
    assert!(seed_alone.status.success(), "{seed_alone:?}");
    for dir in [dir, fresh, alone] {
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn under_the_cli_the_rerun_line_is_the_cli_s() {
    let dir = scratch("rerun_cli");
    let variables = [
        ("PROPTASTIC_SEED", "0x5eed"),
        ("PROPTASTIC_COMMANDS", "proptastic"),
    ];
    let message = failed("rerun::failing", &dir, &variables);
    held("rerun_cli", &message);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_seed_in_the_chain_has_no_rerun_line() {
    let dir = scratch("rerun_chain");
    let message = failed("cases::one_draw", &dir, &[("PROPTASTIC_SEED", "0x1")]);
    assert!(!message.contains("rerun:"), "{message}");
    assert!(message.contains("(seed 0x5eed)"), "{message}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_failure_with_no_counterexample_ends_with_its_rerun_line_too() {
    let seed = [("PROPTASTIC_SEED", "0x5eed")];
    let dir = scratch("rerun_unhealthy");
    held("rerun_unhealthy", &failed("rerun::unhealthy", &dir, &seed));
    let dir = scratch("rerun_too_rare");
    held("rerun_too_rare", &failed("rerun::too_rare", &dir, &seed));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_pass_with_incomplete_coverage_says_its_rerun_line_in_colour() {
    let variables = [
        ("PROPTASTIC_SEED", "0x5eed"),
        ("PROPTASTIC_COLOR", "always"),
    ];
    printed_golden("rerun::incomplete", "rerun_incomplete_coloured", &variables);
}

#[test]
fn in_colour_a_failure_paints_only_what_it_adds() {
    let dir = scratch("rerun_coloured");
    let variables = [
        ("PROPTASTIC_SEED", "0x5eed"),
        ("PROPTASTIC_COLOR", "always"),
    ];
    let coloured = failed("rerun::failing", &dir, &variables);
    held("rerun_coloured", &coloured);
    let plain = failed("rerun::failing", &dir, &[("PROPTASTIC_SEED", "0x5eed")]);
    assert_eq!(strip(&coloured), plain);
    // Colour comes on by itself only where it's asked for, as no terminal is here.
    let forced = failed(
        "rerun::failing",
        &dir,
        &[("PROPTASTIC_SEED", "0x5eed"), ("CLICOLOR_FORCE", "1")],
    );
    assert_eq!(forced, coloured);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn in_colour_steps_on_threads_are_painted() {
    let dir = scratch("deadlock_coloured");
    let coloured = failed("threads::deadlock", &dir, &[("PROPTASTIC_COLOR", "always")]);
    held("deadlock_coloured", &coloured);
    assert_eq!(strip(&coloured), failed("threads::deadlock", &dir, &[]));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn for_an_agent_the_verdict_and_rules_lead_and_the_failure_is_fenced() {
    let dir = scratch("agent");
    let variables = [
        ("PROPTASTIC_SEED", "0x5eed"),
        ("PROPTASTIC_AGENT", "1"),
        ("PROPTASTIC_COLOR", "auto"),
        ("CLICOLOR_FORCE", "1"),
    ];
    let message = failed("rerun::failing", &dir, &variables);
    let token = message
        .split_once("<<proptastic-data ")
        .unwrap()
        .1
        .split_once(">>")
        .unwrap()
        .0;
    assert_eq!(token.len(), 8, "{message}");
    let masked = message.replace(token, "<token>");
    held("agent", &masked);
    let dir = scratch("agent_example");
    let example = failed("cases::pinned_example", &dir, &[("PROPTASTIC_AGENT", "1")]);
    assert!(
        example.starts_with("proptastic: FAIL · a pinned example failed\nrules: "),
        "{example}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// `text` without its colour.
#[cfg(test)]
fn strip(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('\u{1b}') {
        out.push_str(before);
        rest = after.split_once('m').unwrap().1;
    }
    out + rest
}

#[cfg(unix)]
#[test]
fn an_outcome_that_never_came_up_ends_with_its_rerun_line() {
    golden(
        "follows::never_came_up_seeded_by_the_setting",
        &[("PROPTASTIC_SEED", "0x5eed")],
    );
}

/// What the property in `module` says from seed 0x5eed, the module's name as `returning`, and
/// without the line naming the file its event is saved in, whose name is keyed on the test's path.
#[cfg(test)]
fn as_returning(module: &str) -> String {
    let dir = scratch(module);
    let case = format!("asynchronous::{module}::totals");
    let message = failed(&case, &dir, &[("PROPTASTIC_SEED", "0x5eed")]);
    let _ = std::fs::remove_dir_all(&dir);
    let lines = message.lines().filter(|line| !line.contains("saved:"));
    lines
        .collect::<Vec<_>>()
        .join("\n")
        .replace(&case, "asynchronous::returning::totals")
}

#[test]
fn an_async_check_fails_as_a_sync_one_does_from_the_same_seed() {
    let returning = as_returning("returning");
    held("async_returning", &returning);
    assert_eq!(as_returning("one_thread"), returning);
    assert_eq!(as_returning("workers"), returning);
}

/// What the stateful test in `module` of `stepping` says from seed 0x5eed, the module's name as
/// `returning`, and without the lines naming the file its event is saved in, whose name is keyed
/// on the test's path.
#[cfg(test)]
fn steps_as_returning(module: &str) -> String {
    let dir = scratch(&format!("stepping-{module}"));
    let case = format!("asynchronous::stepping::{module}::ledger");
    let message = failed(&case, &dir, &[("PROPTASTIC_SEED", "0x5eed")]);
    let _ = std::fs::remove_dir_all(&dir);
    // Laid out in a column, the file is on the line under `saved:`.
    let lines = message
        .lines()
        .filter(|line| !line.contains("saved:") && !line.contains("$DIR/events/"));
    lines
        .collect::<Vec<_>>()
        .join("\n")
        .replace(&case, "asynchronous::stepping::returning::ledger")
}

#[test]
fn steps_awaited_fail_as_steps_checked_do_from_the_same_seed() {
    let returning = steps_as_returning("returning");
    held("async_steps_returning", &returning);
    assert_eq!(steps_as_returning("one_thread"), returning);
    assert_eq!(steps_as_returning("workers"), returning);
}

#[test]
fn async_steps_shrink_and_pin_as_steps_that_return_do() {
    golden(
        "asynchronous::stepping::awaiting::async_ledger",
        &[("PROPTASTIC_SEED", "0x5eed")],
    );
}

#[test]
fn a_property_in_a_task_on_a_worker_is_known_by_its_id() {
    golden(
        "asynchronous::a_task_on_a_worker",
        &[("PROPTASTIC_SEED", "0x5eed")],
    );
}

/// The events' files a run in `dir` wrote, as JSON.
#[cfg(test)]
fn events(dir: &Path) -> Vec<serde_json::Value> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir.join("events"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    files.sort();
    files
        .iter()
        .map(|file| serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap())
        .collect()
}

/// What a named case says and the event it wrote: the event's counterexample, by name.
#[cfg(test)]
fn named_case(case: &str) -> (String, serde_json::Value) {
    let name = case.rsplit("::").next().unwrap();
    let dir = scratch(name);
    let message = failed(case, &dir, &[]);
    held(name, &message);
    let event = events(&dir).pop().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    (message, event)
}

#[test]
fn the_attribute_names_each_draw_where_a_failure_names_one() {
    let (message, event) = named_case("named::named_by_the_attribute");
    assert!(
        message.contains("counterexample: cents = 100, flags = []\n"),
        "{message}"
    );
    assert!(message.contains("fails for any: flags\n"), "{message}");
    assert!(
        message.contains(".example((/* cents */ 100_u32, /* flags */ vec![]))"),
        "{message}"
    );
    let values = &event["counterexample"]["values"];
    assert_eq!(values[0]["name"], "cents", "{event}");
    assert_eq!(values[1]["name"], "flags", "{event}");
    assert_eq!(event["failsForAny"][0], "flags", "{event}");
}

#[test]
fn a_label_wins_over_the_attribute_and_the_last_label_said_wins() {
    let (message, event) = named_case("named::labelled_over_the_attribute");
    assert!(
        message.contains("amount in cents = 100, flags \\u{202e} = []"),
        "{message}"
    );
    assert_eq!(
        event["counterexample"]["values"][1]["name"],
        "flags \\u{202e}"
    );
}

#[test]
fn a_label_names_its_draw_through_the_wrappers_without_the_attribute() {
    let (message, event) = named_case("named::labelled_alone");
    assert!(
        message.contains("counterexample: amount = 100, []\n"),
        "{message}"
    );
    assert!(message.contains("fails for any: value 2\n"), "{message}");
    assert!(
        message.contains(".example((/* amount */ 100_u32, vec![]))"),
        "{message}"
    );
    assert!(
        event["counterexample"]["values"][1]["name"].is_null(),
        "{event}"
    );
}

#[test]
fn one_named_draw_is_named_but_its_pin_has_no_comment() {
    let (message, _) = named_case("named::one_draw_named");
    assert!(message.contains("counterexample: sku = \""), "{message}");
    assert!(message.contains("pin it: .example(\""), "{message}");
}

#[test]
fn a_part_of_the_pattern_that_isn_t_a_name_names_nothing() {
    let (message, _) = named_case("named::a_part_with_no_name");
    assert!(
        message.contains("counterexample: cents = 100, []\n"),
        "{message}"
    );
    assert!(
        message.contains(".example((/* cents */ 100_u32, vec![]))"),
        "{message}"
    );
}

#[test]
fn the_sizes_table_names_a_named_draw() {
    let on = [("PROPTASTIC_STATISTICS", "on")];
    printed_golden("named::sizes_named", "sizes_named", &on);
}

#[test]
fn an_async_check_s_draws_are_named_by_the_attribute_as_a_sync_one_s() {
    let unsaved = |case: &str| {
        let dir = scratch(case.rsplit("::").nth(1).unwrap());
        let message = failed(case, &dir, &[]);
        let _ = std::fs::remove_dir_all(&dir);
        let lines = message.lines().filter(|line| !line.contains("saved:"));
        lines.collect::<Vec<_>>().join("\n")
    };
    let awaited = unsaved("asynchronous::named::named_by_the_attribute");
    assert!(awaited.contains("cents = 100, flags = []"), "{awaited}");
    assert_eq!(awaited, unsaved("named::named_by_the_attribute"));
}
