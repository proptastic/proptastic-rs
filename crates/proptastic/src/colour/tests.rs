use super::*;

fn red(text: &str) -> String {
    code(RED, text)
}

fn green(text: &str) -> String {
    code(GREEN, text)
}

fn amber(text: &str) -> String {
    code(AMBER, text)
}

fn cyan(text: &str) -> String {
    code(CYAN, text)
}

fn bold(text: &str) -> String {
    code(BOLD, text)
}

fn dim(text: &str) -> String {
    code(DIM, text)
}

/// `text` painted, and held to give `text` back once stripped.
fn paint(text: &str) -> String {
    let painted = painted(text);
    assert_eq!(stripped(&painted), text);
    painted
}

#[test]
fn a_code_wraps_its_text_and_resets_and_nothing_stays_nothing() {
    assert_eq!(code("1;31", "failed"), "\u{1b}[1;31mfailed\u{1b}[0m");
    assert_eq!(code("1", ""), "");
    assert_eq!(stripped("\u{1b}[2mpin it:\u{1b}[0m x"), "pin it: x");
    assert_eq!(stripped("plain"), "plain");
    assert_eq!(stripped("cut \u{1b}[2"), "cut ");
}

#[test]
fn painted_if_paints_only_when_asked() {
    let header = "p failed after 2 tries (seed 0x5)";
    assert_eq!(painted_if(false, header.into()), header);
    assert_eq!(painted_if(true, header.into()), painted(header));
    assert_ne!(painted(header), header);
}

#[test]
fn a_failure_s_header_names_the_test_bold_failed_red_and_the_seed_cyan() {
    assert_eq!(
        paint("sort failed after 2 tries (seed 0x1ba2)"),
        format!(
            "{} {} after 2 tries (seed {})",
            bold("sort"),
            red("failed"),
            cyan("0x1ba2")
        )
    );
    assert_eq!(
        paint("sort failed on its saved counterexample (seed 0x5eed)"),
        format!(
            "{} {} on its saved counterexample (seed {})",
            bold("sort"),
            red("failed"),
            cyan("0x5eed")
        )
    );
    assert_eq!(
        paint("p failed: its coverage is incomplete after 6,400 tries (seed 0x5eed)"),
        format!(
            "{} {}: its coverage is incomplete after 6,400 tries (seed {})",
            bold("p"),
            red("failed"),
            cyan("0x5eed")
        )
    );
    assert_eq!(
        paint("p covered too little in 400 tries (seed 0xab)"),
        format!(
            "{} covered too little in 400 tries (seed {})",
            bold("p"),
            cyan("0xab")
        )
    );
    assert_eq!(
        paint("p failed on example 2 of 2 (via \"issue 12\")"),
        format!(
            "{} {} on example 2 of 2 (via \"issue 12\")",
            bold("p"),
            red("failed")
        )
    );
}

#[test]
fn a_line_that_only_looks_like_a_header_is_left() {
    for line in [
        "1000 is too big",
        " p failed after 2 tries (seed 0x5)",
        "p failed after 2 tries (seed 0x)",
        "p failed after 2 tries (seed 0xfg)",
        "p failed after 2 tries (seed 5)",
        "p failed after 2 tries (seed 0x5",
        "p failed on its example",
        "p",
    ] {
        assert_eq!(paint(line), line, "{line}");
    }
    assert_eq!(
        paint("p failedly ran (seed 0x5)"),
        format!("{} failedly ran (seed {})", bold("p"), cyan("0x5"))
    );
}

#[test]
fn each_fact_s_key_is_dim_and_its_value_as_the_key_says() {
    let block = "sort failed after 2 tries (seed 0x5)\n  shrunk counterexample: [0, 0]\n         \
                 fails for any: value 2 of 2\n                pin it: .example(vec![0_i32])\n             \
                 failed at: tests/sort.rs:19:9\n                 rerun: PROPTASTIC_SEED=0x5 cargo \
                 test\n                 saved: target/e.json";
    let lines: Vec<String> = paint(block).split('\n').map(str::to_string).collect();
    assert_eq!(
        lines[1],
        format!("  {} {}", dim("shrunk counterexample:"), bold("[0, 0]"))
    );
    assert_eq!(
        lines[2],
        format!(
            "         {} {}",
            dim("fails for any:"),
            bold("value 2 of 2")
        )
    );
    assert_eq!(
        lines[3],
        format!(
            "                {} {}",
            dim("pin it:"),
            cyan(".example(vec![0_i32])")
        )
    );
    assert_eq!(
        lines[4],
        format!(
            "             {} {}",
            dim("failed at:"),
            bold("tests/sort.rs:19:9")
        )
    );
    assert_eq!(
        lines[5],
        format!(
            "                 {} {}",
            dim("rerun:"),
            cyan("PROPTASTIC_SEED=0x5 cargo test")
        )
    );
    assert_eq!(
        lines[6],
        format!(
            "                 {} {}",
            dim("saved:"),
            cyan("target/e.json")
        )
    );
}

#[test]
fn the_line_saying_a_draw_has_no_name_is_amber_after_the_facts() {
    let warning = "! value 2 of 2 has no name: put #[proptastic::property] beside #[test] to name \
                   each by the check's parameters, or name its domain with .named(\"…\")";
    let block = format!(
        "sort failed after 2 tries (seed 0x5)\n  shrunk counterexample: [0, 0], 1\n                 \
         saved: target/e.json\n  {warning}"
    );
    let lines: Vec<String> = paint(&block).split('\n').map(str::to_string).collect();
    assert_eq!(
        lines[2],
        format!(
            "                 {} {}",
            dim("saved:"),
            cyan("target/e.json")
        )
    );
    assert_eq!(lines[3], format!("  {}", amber(warning)));
}

#[test]
fn a_fact_needs_its_indent_and_its_colon() {
    for line in [
        " pin it: x",
        "pin it: x",
        "  pin it x",
        "  pinned: x",
        "  left: 4",
    ] {
        assert_eq!(paint(line), line, "{line}");
    }
    assert_eq!(
        paint("  counterexample: 4"),
        format!("  {} {}", dim("counterexample:"), bold("4"))
    );
}

#[test]
fn a_comment_after_a_value_is_dim() {
    assert_eq!(
        paint("  counterexample: Point(0, 1)  // Point(i64, i64)"),
        format!(
            "  {} {}{}",
            dim("counterexample:"),
            bold("Point(0, 1)"),
            dim("  // Point(i64, i64)")
        )
    );
    assert_eq!(
        paint("  pin it: .seed(0x5)  // no source form for this input"),
        format!(
            "  {} {}{}",
            dim("pin it:"),
            cyan(".seed(0x5)"),
            dim("  // no source form for this input")
        )
    );
}

#[test]
fn stacked_values_are_painted_under_their_key_until_the_block_ends() {
    let block = "  pin it:\n    .example([\n        1_i64,\n    ])\n    // typed pins\n  saved:\n    \
                 e.json\n  ! careful\n    still careful\n\n    not a value";
    let painted = paint(block);
    let lines: Vec<&str> = painted.split('\n').collect();
    assert_eq!(lines[0], format!("  {}", dim("pin it:")));
    assert_eq!(lines[1], format!("    {}", cyan(".example([")));
    assert_eq!(lines[2], format!("        {}", cyan("1_i64,")));
    assert_eq!(lines[3], format!("    {}", cyan("])")));
    assert_eq!(lines[4], format!("    {}", dim("// typed pins")));
    assert_eq!(lines[6], format!("    {}", cyan("e.json")));
    assert_eq!(lines[7], format!("  {}", amber("! careful")));
    assert_eq!(lines[8], format!("    {}", amber("still careful")));
    assert_eq!(lines[9], "");
    assert_eq!(lines[10], "    not a value");
}

#[test]
fn a_warning_is_amber_at_the_start_or_two_in() {
    assert_eq!(paint("! a step passed 100"), amber("! a step passed 100"));
    assert_eq!(
        paint("  ! flaky: it"),
        format!("  {}", amber("! flaky: it"))
    );
    assert_eq!(
        paint("  ! one\n    two\n  three"),
        format!("  {}\n    {}\n  three", amber("! one"), amber("two"))
    );
    for line in ["   ! three in", "!no space", "  !"] {
        assert_eq!(paint(line), line, "{line}");
    }
}

#[test]
fn a_blank_value_is_left_as_it_is() {
    assert_eq!(paint("  rerun:   "), format!("  {}   ", dim("rerun:")));
}

#[test]
fn steps_are_numbered_dim_the_step_bold_and_the_state_dim() {
    assert_eq!(
        paint("  shrunk steps: 1. withdraw(\"alice\", 1)    ← Bank { paid: -1 }"),
        format!(
            "  {} {} {}{}",
            dim("shrunk steps:"),
            dim("1."),
            bold("withdraw(\"alice\", 1)"),
            dim("    ← Bank { paid: -1 }")
        )
    );
    assert_eq!(
        paint("  steps: 12. deposit(5)"),
        format!("  {} {} {}", dim("steps:"), dim("12."), bold("deposit(5)"))
    );
    // An arrow with no space before it is part of the step.
    assert_eq!(
        shapes::step("1. a←b  ← s"),
        format!("{} {}{}", dim("1."), bold("a←b"), dim("  ← s"))
    );
    assert_eq!(
        shapes::step("1.  ← s"),
        format!("{} {}", dim("1."), dim(" ← s"))
    );
    for line in ["1.withdraw", "x. withdraw", "  → true", "1 withdraw"] {
        assert_eq!(shapes::step(line), line, "{line}");
    }
}

#[test]
fn threads_columns_and_locks_are_painted_under_the_steps() {
    let steps = "  shrunk steps:\n    thread 1                                thread 2\n    1. \
                 move(\"London\")\n         locks \"London\"\n         paused before it takes \
                 \"NewYork\"\n         locks and unlocks\n       → true";
    let painted = paint(steps);
    let lines: Vec<&str> = painted.split('\n').collect();
    assert_eq!(
        lines[1],
        format!(
            "    {}                                {}",
            bold("thread 1"),
            bold("thread 2")
        )
    );
    assert_eq!(
        lines[2],
        format!("    {} {}", dim("1."), bold("move(\"London\")"))
    );
    assert_eq!(
        lines[3],
        format!("         {} {}", dim("locks"), bold("\"London\""))
    );
    assert_eq!(lines[4], "         paused before it takes \"NewYork\"");
    assert_eq!(lines[5], format!("         {}", dim("locks and unlocks")));
    assert_eq!(lines[6], "       → true");
}

#[test]
fn a_lock_event_names_its_lock_quoted() {
    for (event, lock) in [
        ("locks and unlocks", "\"a\""),
        ("unlocks", "\"a \\\" b\""),
        ("waits for", "\"\""),
    ] {
        assert_eq!(
            shapes::step(&format!("  {event} {lock}")),
            format!("  {} {}", dim(event), bold(lock)),
            "{event}"
        );
    }
    for line in [
        "locks London",
        "locks \"a\" b",
        "locks \"a",
        "locks \"a\\\"",
        "locks \"a\\",
        "locksmith",
        "locks  \"a\"",
    ] {
        assert_eq!(shapes::step(line), line, "{line}");
    }
}

#[test]
fn columns_are_thread_headings_and_nothing_else() {
    assert_eq!(
        shapes::step("thread 1 thread 22"),
        format!("{} {}", bold("thread 1"), bold("thread 22"))
    );
    for line in [
        "thread 1thread 2",
        "thread x",
        "thread 1 and",
        "thread  1",
        "thread",
    ] {
        assert_eq!(shapes::step(line), line, "{line}");
    }
}

#[test]
fn a_thread_failure_s_lines_are_painted() {
    assert_eq!(
        paint("deadlock: thread 1 holds \"L\""),
        format!("{}: thread 1 holds \"L\"", red("deadlock"))
    );
    assert_eq!(
        paint("no order of the threads' steps, one at a time, gives what they saw"),
        format!(
            "{} of the threads' steps, one at a time, gives what they saw",
            red("no order")
        )
    );
    for key in ["they saw:", "one at a time:", "the threads left:"] {
        assert_eq!(
            paint(&format!("  {key} x")),
            format!("  {} x", dim(key)),
            "{key}"
        );
    }
    for line in [
        "deadlock thread",
        "no order here",
        "  they saw:x",
        "they saw: x",
        "no orders of the threads' steps, x",
    ] {
        assert_eq!(paint(line), line, "{line}");
    }
}

#[test]
fn a_broken_invariant_names_it_bold_and_broke_red() {
    for after in [
        "after step 3: withdraw(1)",
        "after the threads' steps",
        "at the start",
    ] {
        assert_eq!(
            paint(&format!("invariant \"never \\\" broke \" broke {after}")),
            format!(
                "invariant {} {} {after}",
                bold("\"never \\\" broke \""),
                red("broke")
            ),
            "{after}"
        );
    }
    for line in [
        "invariant \"x\" broke after step x",
        "invariant \"x\" broke later",
        "invariant x broke at the start",
        "invariant \"x\" broke after step ",
        "invariant \"x\" broke later, after the threads' steps",
        "invariant \"x\" broke here, at the start",
    ] {
        assert_eq!(paint(line), line, "{line}");
    }
}

#[test]
fn a_step_s_own_failure_is_red_on_the_word() {
    assert_eq!(
        paint("step 3 failed: withdraw(\"alice\", 1)"),
        format!("step 3 {}: withdraw(\"alice\", 1)", red("failed"))
    );
    assert_eq!(
        paint("step 12 of thread 2 threw: w(1)"),
        format!("step 12 of thread 2 {}: w(1)", red("threw"))
    );
    for line in [
        "step x failed: w",
        "step 1 of thread x failed: w",
        "step 1 failed w",
        "step 1  failed: w",
        "step 1 broke: w",
        "step 1 of thread 2failed: w",
        "step  failed: w",
        "step 1 of thread  failed: w",
    ] {
        assert_eq!(paint(line), line, "{line}");
    }
}

#[test]
fn a_pass_over_few_values_names_the_word_that_checks_them_all() {
    assert_eq!(
        paint("few passed 1,000 tries · this draws 40 values: .exhaustively() checks them all"),
        format!(
            "{} {} 1,000 tries · {} {} {}",
            bold("few"),
            green("passed"),
            dim("this draws 40 values:"),
            cyan(".exhaustively()"),
            dim("checks them all")
        )
    );
    assert_eq!(
        paint("p passed 1 try · this draws 1 value: .exhaustively() checks them all"),
        format!(
            "{} {} 1 try · {} {} {}",
            bold("p"),
            green("passed"),
            dim("this draws 1 value:"),
            cyan(".exhaustively()"),
            dim("checks them all")
        )
    );
    for line in [
        "p passed many tries · this draws 4 values: .exhaustively() checks them all",
        "p passed 1x tries · this draws 4 values: .exhaustively() checks them all",
        "p passed ,5 tries · this draws 4 values: .exhaustively() checks them all",
        "p passed 4 runs · this draws 4 values: .exhaustively() checks them all",
        "p passed 4 tries · this draws x values: .exhaustively() checks them all",
        "p passed 4 tries · this draws 4 cards: .exhaustively() checks them all",
        "p passed 4 tries · this draws 4 values .exhaustively() checks them all",
        "p passed 4 tries · these draw 4 values: .exhaustively() checks them all",
        "p passed 4 tries this draws 4 values: .exhaustively() checks them all",
        "p passed 4 tries · this draws 4 values: .exhaustively() checks some",
        " passed 4 tries · this draws 4 values: .exhaustively() checks them all",
        "p passed every value, all 4 · 2 discarded",
    ] {
        assert_eq!(paint(line), line, "{line}");
    }
}

#[test]
fn a_pass_on_threads_says_passed_green_and_what_it_searched_bold() {
    let claim = "passed on 2 threads, 101 runs (every schedule with up to 2 preemptions: 2,811) \
                 · no deadlock\n  how sure: 0 of 100 runs failed, so under 3% of runs drawn \
                 this way fail it (95% confidence)";
    assert_eq!(
        paint(claim),
        format!(
            "{} on {}, 101 runs ({}) · no deadlock\n  {} 0 of 100 runs failed, so under {} of \
             runs drawn this way fail it (95% confidence)",
            green("passed"),
            bold("2 threads"),
            bold("every schedule with up to 2 preemptions: 2,811"),
            dim("how sure:"),
            bold("3%")
        )
    );
    assert_eq!(
        paint("passed on 1 thread, 1 run (one) · x"),
        format!(
            "{} on {}, 1 run ({}) · x",
            green("passed"),
            bold("1 thread"),
            bold("one")
        )
    );
    for line in [
        "passed on two threads, 1 run (one) · x",
        "passed on 2 threads, many runs (one) · x",
        "passed on 2 threads, 1 run one · x",
        "passed on 2 threads 1 run (one) · x",
        "passed on 2 threads, 1 run (one) x",
        "  how sure: 0 of 100 runs failed, so under 3.5 of runs",
        "  how sure: 0 of 100 runs failed, so under x% of runs",
        "  how sure: 0 of 100 runs failed, so under 3x% of runs",
        "  how sure: 0 of 100 runs failed, so under % of runs",
        "  how sure: 0 of 100 runs failed, so under 3%",
        "  how sure: 1 of 100 runs failed, so under 3% of runs",
        "  how sure: 0 of 100 runs failed, so about 3% of runs",
    ] {
        assert_eq!(paint(line), line, "{line}");
    }
    assert_eq!(
        paint("  how sure: 0 of 9 failed, so under 28.3% x"),
        format!(
            "  {} 0 of 9 failed, so under {} x",
            dim("how sure:"),
            bold("28.3%")
        )
    );
}

#[test]
fn the_guide_is_cyan_under_a_dim_why_and_the_long_form_s_keys_are_dim() {
    let guide = "https://docs.proptastic.io/concepts/how-sure-is-a-pass/";
    assert_eq!(
        paint(&format!("       why: {guide}")),
        format!("       {} {}", dim("why:"), cyan(guide))
    );
    let told = "    the bound: if 2.95% of runs drawn this way failed, all 100 runs would pass\n      \
                only 5% of the time\n    shrinking: only runs after a failure";
    assert_eq!(
        paint(told),
        format!(
            "    {} if 2.95% of runs drawn this way failed, all 100 runs would pass\n      only 5% \
             of the time\n    {} only runs after a failure",
            dim("the bound:"),
            dim("shrinking:")
        )
    );
    for key in [
        "the tries:",
        "the runs:",
        "the schedules:",
        "drawn this way:",
        "edge cases:",
    ] {
        assert_eq!(
            paint(&format!("    {key} x")),
            format!("    {} x", dim(key))
        );
    }
    for line in [
        "why: https://x/",
        "       why: ",
        "       why: two words",
        "       why:https://x/",
        "  the bound: x",
        "    the bound:x",
        "     the bound: x",
        "    the bounds: x",
    ] {
        assert_eq!(paint(line), line, "{line}");
    }
}

#[test]
fn the_check_s_own_message_is_left_as_it_is() {
    let message = "assertion `left != right` failed: four\n  left: 4\n right: 4\n";
    assert_eq!(paint(message), message);
}

/// Every golden failure and pass, painted and stripped, is itself again, byte for byte.
#[test]
fn stripping_the_colour_gives_back_every_golden_as_it_was() {
    let goldens = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/goldens");
    let mut held = 0;
    for entry in std::fs::read_dir(goldens).unwrap() {
        let golden = std::fs::read_to_string(entry.unwrap().path()).unwrap();
        let plain = stripped(&golden);
        assert_eq!(stripped(&painted(&plain)), plain);
        held += 1;
    }
    assert!(held > 30, "{held}");
}
