//! The tests here that start a process or wait on the clock: the end-to-end tier, which the
//! unit tier skips (`cargo xtask tiers`).

use super::*;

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
fn asked_for_decimal_a_number_at_its_bound_is_in_decimal() {
    let dir = scratch("narrow_in_decimal");
    let said = failed("cases::narrow", &dir, &[("PROPTASTIC_NUMBERS", "decimal")]);
    let _ = std::fs::remove_dir_all(&dir);

    assert!(
        said.contains("shrunk counterexample: 1, 4294967295\n"),
        "{said}"
    );
    assert!(
        said.contains("pin it: .example((1_u32, 4294967295_u32))\n"),
        "{said}"
    );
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
    assert!(
        stderr.starts_with(
            "proptastic: comes_and_goes ran differently from the same choices (seed 0x5eed)\n"
        ),
        "{stderr}"
    );
    assert!(
        stderr.contains(
            "\n  ! nondeterministic: try 6 passed, then failed when run again from the same \
             choices\n  ! look for a HashMap's or HashSet's order, the clock, threads of its own, \
             or state an earlier try left\n  ! or say why it's fine: \
             .allow(\"nondeterministic\", \"…\")\n"
        ),
        "{stderr}"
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
    // The harness keeps what a failing test wrote to stderr, and prints it with the failure.
    let printed = String::from_utf8_lossy(&output.stdout);
    let message = message_of(&printed, &dir);
    assert!(message.contains(" numbers are too many"), "{message}");
    assert!(
        printed.contains(
            "  ! nondeterministic: a candidate while shrinking failed, then passed when run again \
             from the same choices\n"
        ),
        "{printed}"
    );
    assert_eq!(
        printed.matches("! nondeterministic").count(),
        1,
        "{printed}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Decision 150: an order inconsistent with `==` passes, and says so once, on stderr.
#[test]
fn an_order_inconsistent_with_equals_warns_on_stderr() {
    let dir = scratch("ordered_by_length");
    let (_, stderr) = printed("counted::ordered_by_length", &dir, &[]);
    assert_eq!(
        stderr,
        "! consistent with equals: compare(a, b) is Equal, but a == b is false, with a = \"ab\" and b = \"ba\": a BTreeSet or BTreeMap ordered so keeps only one of them
"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn slow_drawing_warns_on_stderr() {
    let dir = scratch("slow");
    let (stdout, stderr) = printed("counted::slow", &dir, &[]);
    let hint = "slow passed 20 tries · this draws 10 ways: .exhaustively() checks them all\n";
    assert_eq!(stdout, hint);
    assert!(
        stderr.starts_with("proptastic: slow drew slowly (seed 0x5eed)\n"),
        "{stderr}"
    );
    // At least the 1.2 s the draws sleep, and more on a busy machine.
    let took = stderr
        .split_once("\n  ! slow: drawing the first 20 tries' values took ")
        .and_then(|(_, rest)| rest.split_once(" s, not counting the checks\n"))
        .and_then(|(seconds, _)| seconds.parse::<f64>().ok());
    assert!(took.is_some_and(|seconds| seconds >= 1.2), "{stderr}");
    assert!(
        stderr.ends_with(
            " s, not counting the checks\n  ! look for costly work in map, filter or flat_map: do it \
             once, outside the domain, or in the check\n  ! or bound the sizes: \
             .of_size(at_most(…)), .of_length(at_most(…)) or average_size(…)\n  ! or say why it's \
             fine: .allow(\"slow\", \"…\")\n"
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
fn a_pass_of_every_value_counts_the_ways_and_what_it_discarded() {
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

/// Decision 179, as E35's Rust binding has it: a Lean model that can't start passes its test, as
/// libtest can't skip one that has started, and says why on stderr past libtest's capture, so
/// `cargo test`, capturing as it does by default, shows the line beside `ok`. Under `CI` it fails,
/// unless the switch says `on`.
#[cfg(unix)]
#[test]
fn a_lean_model_that_can_t_start_passes_its_test_saying_why_past_the_capture() {
    let dir = scratch("unbuilt");
    let models = dir.join("models");
    let models = models.to_str().unwrap();
    let run = |ci: Option<&str>, variables: &[(&str, &str)]| {
        let mut command = case_alone("follows::unbuilt", &dir, variables);
        command.env_remove("CI").env("PROPTASTIC_MODELS", models);
        if let Some(ci) = ci {
            command.env("CI", ci);
        }
        command.output().unwrap()
    };
    let lean = Path::new(models).join("lean");
    let line = format!(
        "proptastic: unbuilt skipped: couldn't start the Lean model TradingDesk, {}: run `lake \
         build` in {}, or set PROPTASTIC_MODEL_UNAVAILABLE_SKIP=off to fail instead\n",
        lean.join(".lake/build/bin").join("trading-desk").display(),
        lean.display()
    );
    let said_on = [("PROPTASTIC_MODEL_UNAVAILABLE_SKIP", "on")];
    for skipped in [run(None, &[]), run(Some("true"), &said_on)] {
        let printed = String::from_utf8_lossy(&skipped.stdout);
        assert!(skipped.status.success(), "{skipped:?}");
        assert!(
            printed.contains("test follows::unbuilt ... ok\n"),
            "{printed}"
        );
        assert!(!printed.contains("skipped:"), "{printed}");
        assert_eq!(String::from_utf8_lossy(&skipped.stderr), line);
    }
    let said_off = [("PROPTASTIC_MODEL_UNAVAILABLE_SKIP", "off")];
    for failed in [run(Some("true"), &[]), run(None, &said_off)] {
        let printed = String::from_utf8_lossy(&failed.stdout);
        assert!(!failed.status.success(), "{failed:?}");
        assert!(
            printed.contains("test follows::unbuilt ... FAILED\n"),
            "{printed}"
        );
        assert!(
            printed.contains("proptastic: couldn't start the model "),
            "{printed}"
        );
        assert!(!String::from_utf8_lossy(&failed.stderr).contains("skipped:"));
    }
    assert!(!dir.join("events").exists(), "no event");
    let _ = std::fs::remove_dir_all(&dir);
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

/// Decision 142: a rare failure, found 18,449 tries into `PROPTASTIC_TRIES=20000`, comes back from
/// the printed line in a fresh proptastic directory, as the line keeps the tries; from the seed
/// alone, a default run's 100 tries never reach it.
#[test]
fn a_rare_failure_comes_back_from_its_rerun_line_with_the_tries_it_was_found_in() {
    let dir = scratch("rerun_rare");
    let found = [("PROPTASTIC_SEED", "0x14"), ("PROPTASTIC_TRIES", "20000")];
    let first = failed("rerun::rare", &dir, &found);
    assert!(
        first.contains("failed after 18,449 tries (seed 0x14)"),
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

#[cfg(unix)]
#[test]
fn an_outcome_that_never_came_up_ends_with_its_rerun_line() {
    golden(
        "follows::never_came_up_seeded_by_the_setting",
        &[("PROPTASTIC_SEED", "0x5eed")],
    );
}

#[test]
fn an_async_check_fails_as_a_sync_one_does_from_the_same_seed() {
    let returning = as_returning("returning");
    held("async_returning", &returning);
    assert_eq!(as_returning("one_thread"), returning);
    assert_eq!(as_returning("workers"), returning);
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

/// A counterexample at a whole number's bound names it, and one within one of a power of two is
/// in hex, on the counterexample line and the pin line alike, where the event keeps the number as
/// it is (decision 188).
#[test]
fn a_number_at_its_bound_is_named_by_it_where_its_event_keeps_it() {
    let (message, event) = named_case("named::a_number_at_its_bound_is_named_by_it");
    assert!(
        message.contains("counterexample: count = u32::MAX\n"),
        "{message}"
    );
    assert!(
        message.contains("pin it: .example(u32::MAX)\n"),
        "{message}"
    );
    let counterexample = &event["counterexample"];
    assert_eq!(counterexample["text"], "count = u32::MAX", "{event}");
    assert_eq!(counterexample["values"][0]["name"], "count", "{event}");
    assert_eq!(counterexample["values"][0]["text"], "4294967295", "{event}");
    assert_eq!(event["pin"], ".example(u32::MAX)", "{event}");
}

/// A step's argument is named by its bound where the failure shows it, and kept as it is in the
/// event's value, as a drawn value's is (decision 188).
#[test]
fn a_step_at_its_bound_is_named_by_it_where_its_event_keeps_it() {
    let dir = scratch("a_step_at_its_bound");
    let message = failed("stateful::a_step_at_its_bound", &dir, &[]);
    held("a_step_at_its_bound", &message);
    let event = events(&dir).pop().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    let text = event["counterexample"]["values"][0]["text"]
        .as_str()
        .unwrap();
    assert!(message.contains("2. u32::MAX\n"), "{message}");
    assert_eq!(text, "1. 1\n2. 4294967295", "{event}");
    assert!(!text.contains("u32::MAX"), "{event}");
}

#[test]
fn a_number_next_to_a_power_of_two_is_in_hex() {
    let (message, event) = named_case("named::a_number_next_to_a_power_of_two_is_in_hex");
    assert!(
        message.contains("counterexample: millis = 0x8000_0000\n"),
        "{message}"
    );
    assert!(
        message.contains("pin it: .example(0x8000_0000_i64)\n"),
        "{message}"
    );
    assert_eq!(
        event["counterexample"]["values"][0]["text"], "2147483648",
        "{event}"
    );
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
    assert!(
        message.contains("fails for any: value 2 of 2\n"),
        "{message}"
    );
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
