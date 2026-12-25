//! What the contract test can't read from the contract or the code: the words Rust hasn't built
//! yet, its own public names, and the tests that hold each binding, difference and scenario it
//! has. Each list is checked both ways, so an entry that goes stale fails as a missing one does.

/// The contract's words Rust hasn't built, in snake case, each with the Rust difference that
/// registers why, by its id, and what it says. One that is built fails until it's taken off, and
/// one whose difference isn't Rust's fails, so the contract counts every word Rust lacks (SW10).
pub const UNBUILT_WORDS: &[(&str, &str, &str)] = &[
    (
        "ambient",
        "R52",
        "Java only (decision 162): a default locale and time zone are the JVM's",
    ),
    (
        "check_equals",
        "R54",
        "decision 172: Rust's is `check_eq`, for a type's `Eq` and `Hash`",
    ),
    (
        "check_ordering",
        "R54",
        "decision 172: Rust's are `check_ord`, by `Ord`, and `check_ord_by(cmp)`, as std's `sort` and `sort_by`",
    ),
    (
        "lone_surrogates",
        "R53",
        "Java only (decision 163): Rust's `String` and `char` can't hold one",
    ),
];

/// The contract's types Rust hasn't built, or binds in another form, each with why.
pub const UNBUILT_TYPES: &[(&str, &str)] = &[
    (
        "Compares",
        "R14: `proptastic-probes` defines the sanitizer-coverage comparison callbacks, read through its safe interface",
    ),
    (
        "Handle",
        "R10: the attribute `#[handle(\"account\")]` stands in its place",
    ),
    (
        "Points",
        "R13: `proptastic::sync`'s types call the crate's own points, as no rewriter outside it does",
    ),
    (
        "Probes",
        "R14: `proptastic-probes` defines the sanitizer-coverage callbacks, read through its safe interface",
    ),
    (
        "StepBuilder",
        "R10: the attribute macro `#[step_builder]` stands in its place",
    ),
];

/// Items an implemented difference lists that Rust hasn't built, each with why.
pub const UNBUILT_ITEMS: &[(&str, &str)] = &[];

/// Rust's own public names: neither one of the contract's words or types nor an item of a
/// difference. Each says the difference whose words cover it, or none where no difference does
/// yet, which the test prints so the contract can register it, and why it's public.
pub const OWN: &[(&str, Option<&str>, &str)] = &[
    // Functions and methods.
    (
        "example_abc",
        Some("R54"),
        "`.example_abc(a, b, c)`, the three-value example `check_eq`, `check_ord` and `check_ord_by` take, as Rust has no overloads for Java's `.example(a, b, c)` (decision 172)",
    ),
    (
        "arbitrary",
        Some("R5"),
        "`Arbitrary`'s one method, which a hand-written one defines",
    ),
    (
        "build",
        Some("E31"),
        "`proptastic::models::build`, each spec's graph written and the Lean models built, a step before the tests",
    ),
    (
        "call",
        Some("R3"),
        "`Form::call`, a literal a hand-written `SourceForm` writes",
    ),
    (
        "follows_async",
        Some("R38"),
        "`.tasks(n).follows_async(model)`, the async counterpart of `.follows(model)`, as `check_async` is of `check` (decision 209)",
    ),
    (
        "characters",
        Some("E27"),
        "`Alphabets::characters`, what `.from(…)` takes",
    ),
    (
        "field",
        Some("R3"),
        "`Form::field`, a literal a hand-written `SourceForm` writes",
    ),
    (
        "fields",
        Some("R3"),
        "`Form::fields`, a literal a hand-written `SourceForm` writes",
    ),
    ("flat", Some("R3"), "`Form::flat`, a literal on one line"),
    (
        "holds",
        Some("E25"),
        "`Arbitrary::holds`, the types a type holds, for `.with`",
    ),
    ("into_domain", Some("R3"), "`IntoDomain`'s one method"),
    (
        "scored",
        Some("R16"),
        "`Score::scored`, a score alone or with its label",
    ),
    (
        "shown",
        Some("R3"),
        "`SourceForm::shown`, a value as a failure shows it",
    ),
    (
        "source_form",
        Some("R3"),
        "`SourceForm`'s literal for a value",
    ),
    ("steps_of", Some("R17"), "steps drawn as an enum's values"),
    (
        "property",
        Some("E8"),
        "the attribute on a test function that names its draws by its check closure's pattern",
    ),
    (
        "step_builder",
        Some("R10"),
        "the attribute macro on a trait of steps, `StepBuilder`'s",
    ),
    (
        "text",
        Some("R3"),
        "`Form::text`, a literal a hand-written `SourceForm` writes",
    ),
    // Types beside the domains'.
    (
        "ByType",
        Some("E25"),
        "what `Arbitrary::arbitrary` draws a type's fields through",
    ),
    (
        "Emails",
        Some("R8"),
        "what `emails()` and `emails_at(…)` return, in `proptastic::internet`",
    ),
    ("Field", Some("E25"), "a field token, `Trade::QUANTITY`"),
    ("Form", Some("R3"), "the literal a `SourceForm` writes"),
    (
        "Hosts",
        Some("R8"),
        "what `domains()` and `domains_under(…)` return, in `proptastic::internet`",
    ),
    (
        "InSerials",
        Some("R8"),
        "what `.in_serials(…)` returns, in `proptastic::serials`",
    ),
    (
        "IpAddresses",
        Some("R8"),
        "what `ip_addresses()` returns, in `proptastic::internet`",
    ),
    (
        "Mutex",
        Some("E14"),
        "what `lock(name)` and `lock_of(name, value)` return",
    ),
    ("MutexGuard", Some("E14"), "what `Mutex::lock` holds"),
    (
        "Part",
        Some("R9"),
        "what `thread([…])` and `first([…])` return",
    ),
    (
        "SpecGraph",
        Some("R9"),
        "what `spec(…)` takes: a spec's name, or its name and its graph's path",
    ),
    (
        "LeanModel",
        Some("R9"),
        "what `lean(…)` takes: a model's name, or a Lake project's path and its executable",
    ),
    (
        "Parts",
        Some("E25"),
        "what `Arbitrary::holds` names the held types in",
    ),
    (
        "Paths",
        Some("R8"),
        "what `paths()` and `paths_under(…)` return, in `proptastic::paths`",
    ),
    (
        "Score",
        Some("R16"),
        "what `target(…)` takes: a score, or one with its label",
    ),
    (
        "Step",
        Some("R9"),
        "a hand-written step, `step(\"deposit\", (…))`",
    ),
    (
        "Threaded",
        Some("E13"),
        "the steps `.threads(n)` runs, as its check takes them",
    ),
    (
        "Tasks",
        Some("R38"),
        "the domain `.tasks(n)` draws tasks of steps from",
    ),
    (
        "Threads",
        Some("E13"),
        "the domain `.threads(n)` draws threads of steps from",
    ),
    (
        "Urls",
        Some("R8"),
        "what `urls()` and `urls_at(…)` return, in `proptastic::internet`",
    ),
    (
        "Zones",
        Some("R8"),
        "what `zones()` returns, in `proptastic::zones`",
    ),
    // Modules.
    (
        "models",
        Some("E31"),
        "`proptastic::models`, building the models before the tests, `Followed` ported (D10)",
    ),
    (
        "alphabets",
        Some("E27"),
        "`alphabets::LOWERCASE`, the named alphabets",
    ),
    (
        "set",
        Some("R12"),
        "`proptastic::json::set`, the set marker for a field, `#[serde(with = …)]`",
    ),
    (
        "internet",
        Some("E24"),
        "`proptastic::internet`, the `internet` module (decision 94)",
    ),
    (
        "serials",
        Some("E24"),
        "`proptastic::serials`, the `serials` module, behind the feature of that name (decision 85)",
    ),
];

/// The test that holds each binding, difference and scenario Rust has that lists no items, as
/// `<file under the crate>#<test>`: an entry with items is held by its items being public.
pub const HELD: &[(&str, &str)] = &[
    (
        "C1",
        "tests/contract/e2e.rs#each_scenario_reports_what_the_contract_says",
    ),
    (
        "C2",
        "tests/contract/e2e.rs#each_scenario_reports_what_the_contract_says",
    ),
    (
        "C3",
        "tests/contract/e2e.rs#each_scenario_reports_what_the_contract_says",
    ),
    (
        "C4",
        "tests/contract/e2e.rs#each_scenario_reports_what_the_contract_says",
    ),
    (
        "C5",
        "tests/contract/e2e.rs#each_scenario_reports_what_the_contract_says",
    ),
    (
        "C6",
        "tests/contract/e2e.rs#each_scenario_reports_what_the_contract_says",
    ),
    (
        "C7",
        "tests/contract/e2e.rs#each_scenario_reports_what_the_contract_says",
    ),
    (
        "C8",
        "tests/contract/e2e.rs#each_scenario_reports_what_the_contract_says",
    ),
    (
        "C9",
        "tests/contract/e2e.rs#each_scenario_reports_what_the_contract_says",
    ),
    (
        "C10",
        "tests/contract/e2e.rs#each_scenario_reports_what_the_contract_says",
    ),
    (
        "C11",
        "tests/contract/e2e.rs#each_scenario_reports_what_the_contract_says",
    ),
    (
        "C12",
        "tests/contract/e2e.rs#each_scenario_reports_what_the_contract_says",
    ),
    (
        "E1",
        "src/settings/tests.rs#the_settings_read_the_contracts_variables",
    ),
    (
        "E2",
        "src/identity.rs#the_contract_s_ids_name_the_binary_then_the_path",
    ),
    // The builds and test runners: cargo's libtest, nextest, and the command over either.
    (
        "E37",
        "../proptastic-cli/tests/e2e/cargo.rs#a_first_run_registers_the_properties_and_later_runs_choose_them",
    ),
    (
        "E37",
        "../proptastic-cli/tests/e2e/cargo.rs#nextest_runs_the_properties_where_cargo_nextest_runs",
    ),
    // The generator: SplitMix64 from the seed, a bounded choice by Lemire's method.
    (
        "E38",
        "src/source/tests.rs#splitmix_walks_from_its_seed_as_published",
    ),
    (
        "E38",
        "src/source/tests.rs#an_even_choice_is_redrawn_where_a_product_would_favour_some_values",
    ),
    // mutastic's settings reach a test process as the environment variables every setting is.
    (
        "E39",
        "src/settings/tests.rs#the_settings_read_the_contracts_variables",
    ),
    (
        "E3",
        "src/rerun/tests.rs#cargo_runs_the_one_test_in_its_own_test_binary",
    ),
    (
        "E3",
        "src/rerun/tests.rs#cargo_s_line_keeps_the_settings_that_shaped_the_run",
    ),
    (
        "E4",
        "tests/files/e2e.rs#the_files_go_to_the_target_directory_the_binary_is_in",
    ),
    (
        "E5",
        "src/settings/tests.rs#rust_s_own_variables_force_colour_too",
    ),
    (
        "E6",
        "src/source_form/tests.rs#a_string_is_quoted_and_owned_in_source",
    ),
    (
        "E7",
        "tests/report/e2e.rs#what_a_reader_can_t_see_is_escaped",
    ),
    // Each part: a pin put into a chain, laid out as rustfmt lays it, and refused where it can't
    // go. The pin is the CLI's, in its own crate.
    (
        "E20",
        "../proptastic-pin/src/rust/one_line/tests.rs#a_one_line_chain_breaks_before_the_pin_and_its_closure_moves_in",
    ),
    (
        "E20",
        "../proptastic-pin/src/rust/layout/tests/e2e.rs#each_pin_is_laid_out_as_rustfmt_lays_it_with_its_tokens",
    ),
    (
        "E20",
        "../proptastic-pin/src/rust/tests.rs#rusts_refusals_are_said_in_a_persons_words",
    ),
    (
        "E8",
        "tests/report/e2e.rs#the_attribute_names_each_draw_where_a_failure_names_one",
    ),
    (
        "E9",
        "src/steps/tests.rs#shown_steps_print_the_state_after_the_last",
    ),
    (
        "E10",
        "src/threads/linearizer.rs#compared_states_must_end_alike",
    ),
    (
        "E11",
        "src/steps/tests.rs#a_panic_in_a_step_fails_it_and_an_err_it_returns_threw",
    ),
    (
        "E13",
        "src/threads/tests.rs#the_first_steps_are_taken_before_the_threads_and_shown_above_them",
    ),
    (
        "E15",
        "src/json/tests.rs#a_marked_set_is_a_set_and_any_other_collection_an_array",
    ),
    (
        "E18",
        "src/tla/tlc/tests.rs#tlc_runs_on_java_home_s_java_else_the_path_s",
    ),
    (
        "E17",
        "tests/report/e2e.rs#a_string_long_in_bytes_shrinks_to_everyday_characters",
    ),
    (
        "E21",
        "src/search/tests.rs#an_armed_property_searches_in_place_of_its_tries_and_claims_no_pass",
    ),
    (
        "E22",
        "../proptastic-cli/tests/e2e/armed.rs#a_bug_rounds_miss_is_found_by_the_search_the_counters_guide",
    ),
    (
        "E23",
        "src/files/tests.rs#each_golden_id_is_the_one_the_store_saves",
    ),
    (
        "E25",
        "src/arbitrary/tests.rs#with_gives_a_field_its_own_domain_at_any_depth",
    ),
    (
        "E26",
        "src/arbitrary/tests.rs#a_char_draws_as_a_string_draws_each_of_its_own",
    ),
    ("E27", "tests/contract.rs#the_alphabets_are_the_contracts"),
    (
        "E28",
        "tests/contract.rs#each_type_the_types_binding_names_is_drawn",
    ),
    (
        "E29",
        "src/bug.rs#a_returned_failure_is_another_bug_than_a_panic_and_one_by_its_shape",
    ),
    (
        "E30",
        "src/tla/value/tests.rs#a_spec_s_set_is_an_array_of_its_members_each_once_in_any_order",
    ),
    (
        "E31",
        "src/models/tests/e2e.rs#building_writes_each_graph_and_checking_finds_one_that_drifted",
    ),
    (
        "E32",
        "src/paths/tests.rs#each_profile_s_rules_are_the_contract_s",
    ),
    (
        "E33",
        "src/laws/tests.rs#a_near_draw_moves_one_choice_by_a_power_of_two",
    ),
    (
        "E34",
        "src/domains/strings/tests.rs#the_case_pairs_are_the_contracts",
    ),
    (
        "E35",
        "tests/report/e2e.rs#a_lean_model_that_can_t_start_passes_its_test_saying_why_past_the_capture",
    ),
    (
        "E36",
        "src/identity.rs#a_nested_test_is_shown_from_its_outermost_module_and_its_id_and_keys_stay",
    ),
    ("R1", "src/domain/tests.rs#a_tuple_draws_each_part_in_order"),
    (
        "E24",
        "src/zones/tests.rs#a_zoned_date_time_draws_from_its_choices_as_java_s_edition_does",
    ),
    // R45 and R48: the goldens print Java's offset seconds and its `[Z]` beside jiff's text.
    (
        "R45",
        "src/zones/tests.rs#a_zoned_date_time_draws_from_its_choices_as_java_s_edition_does",
    ),
    (
        "R46",
        "src/zones/tests.rs#the_same_instant_in_two_zones_is_equal_by_jiff_s_eq",
    ),
    (
        "R47",
        "src/domains/zoned/tests.rs#days_a_zoned_date_time_cant_hold_are_refused",
    ),
    (
        "R48",
        "src/zones/tests.rs#a_zoned_date_time_draws_from_its_choices_as_java_s_edition_does",
    ),
    (
        "R49",
        "src/zones/tests.rs#a_zone_says_its_place_in_the_list_and_by_type_is_drawn_as_zones_draws_it",
    ),
    (
        "R42",
        "src/domains/instants/tests.rs#a_bound_is_quoted_in_utc_and_a_strict_one_is_a_nanosecond_in",
    ),
    // R52: Rust has no ambient zone to draw; code takes a `TimeZone`, drawn over `zones()`.
    (
        "R52",
        "src/zones/tests.rs#the_zones_are_the_contract_s_utc_first_each_from_the_bundled_database",
    ),
    // R53: Rust's lone surrogates, as invalid UTF-8 in `bytes()` and as UTF-16 in a `Vec<u16>`.
    (
        "R53",
        "src/domains/bytes/tests.rs#an_edge_is_also_invalid_utf8_where_the_size_allows_it",
    ),
    (
        "R53",
        "src/arbitrary/tests.rs#a_vec_of_u16_by_type_leans_to_an_unpaired_surrogate",
    ),
    // R50 and R51: decision 165's branch count, the probes' and the CLI's.
    (
        "R50",
        "../proptastic-probes/src/owned/tests.rs#the_crates_own_generic_code_compiled_for_proptastics_types_is_proptastics",
    ),
    (
        "R51",
        "../proptastic-cli/src/fuzz/armed/processes/tests/fakes/e2e.rs#a_binary_that_cant_tell_proptastics_branches_apart_has_its_count_said_to_be_its_own",
    ),
    (
        "R9",
        "src/tla/tests/e2e.rs#a_spec_is_followed_by_named_steps_under_settings_that_hold",
    ),
    (
        "R2",
        "src/domains/doubles/tests.rs#f32_draws_by_the_same_laws_in_its_own_range",
    ),
    (
        "R6",
        "tests/report/e2e.rs#a_failure_shows_its_input_its_pin_where_it_failed_and_its_event",
    ),
    (
        "R7",
        "tests/domains.rs#a_property_s_values_are_owned_and_need_no_clone",
    ),
    (
        "R16",
        "src/targeting/tests.rs#a_try_s_score_for_a_label_is_the_most_it_said_in_the_order_first_said",
    ),
    (
        "R17",
        "src/steps/tests.rs#an_enum_s_steps_are_shown_and_pinned_as_its_values",
    ),
    (
        "R20",
        "src/threads/tests.rs#a_pinned_example_tries_every_schedule_and_prints_the_interleaving",
    ),
    (
        "R21",
        "src/threads/tests/e2e.rs#a_thread_stuck_where_proptastic_can_t_see_fails_saying_so",
    ),
    (
        "R14",
        "../proptastic-probes/src/callbacks/tests.rs#each_comparison_arrives_with_its_width_and_whether_one_side_was_constant",
    ),
    (
        "R22",
        "../proptastic-probes/src/features/tests.rs#a_count_that_wrapped_to_zero_reaches_nothing",
    ),
    (
        "R23",
        "src/search/dictionary/tests.rs#a_wide_value_is_tried_as_written_and_byte_swapped",
    ),
    (
        "E12",
        "src/steps/tests/built.rs#a_trait_s_handles_are_kept_drawn_and_pinned_by_their_references",
    ),
    (
        "E16",
        "src/domains/strings/matching/tests.rs#every_draw_matches_in_full",
    ),
    (
        "R10",
        "src/steps/tests/built.rs#a_trait_s_handles_are_kept_drawn_and_pinned_by_their_references",
    ),
    (
        "E14",
        "tests/races/e2e.rs#a_step_that_panics_holding_a_lock_names_the_lock_it_poisoned",
    ),
    (
        "E19",
        "src/rerun/tests.rs#nextest_selects_the_test_by_its_binary_id_and_its_exact_path",
    ),
    (
        "R15",
        "src/search/tests/e2e.rs#the_search_taken_from_the_environment_is_for_its_property_once",
    ),
    (
        "R26",
        "src/search/dictionary/tests.rs#an_input_counts_the_constants_it_compared_with_once_and_both_sides_of_the_rest",
    ),
    (
        "R29",
        "src/property/tests/written.rs#a_value_keeps_its_form_inside_a_struct_and_a_list",
    ),
    (
        "R31",
        "tests/report/e2e.rs#another_crate_s_type_s_pin_line_compiles_and_fails_as_it_did",
    ),
    // R52: no `.ambient()`; a zoned value is drawn in each zone of `zones()` instead.
    (
        "R52",
        "src/zones/tests.rs#a_zoned_date_time_draws_from_its_choices_as_java_s_edition_does",
    ),
    (
        "R33",
        "src/domains/decimals/tests.rs#bounds_past_64_bits_or_with_no_values_are_refused",
    ),
    (
        "R34",
        "tests/contract.rs#each_scalar_behind_a_feature_is_drawn_with_it",
    ),
    (
        "R35",
        "src/arbitrary/tests.rs#a_vec_of_u8_by_type_draws_as_a_list_and_pins_as_a_byte_string",
    ),
    (
        "R36",
        "tests/report/e2e.rs#an_async_check_fails_as_a_sync_one_does_from_the_same_seed",
    ),
    (
        "R37",
        "tests/report/e2e.rs#async_steps_shrink_and_pin_as_steps_that_return_do",
    ),
    (
        "R38",
        "src/threads/tasks/tests.rs#the_lost_update_on_a_tokio_mutex_across_an_await_is_found_shrunk_and_pinned",
    ),
    // Each half: a try still waiting, and a play of tasks.
    (
        "R39",
        "src/property/tests/asynchronous/e2e.rs#a_try_still_waiting_when_its_time_is_up_fails_as_stuck_and_shrinks",
    ),
    (
        "R39",
        "src/threads/tasks/tests/e2e.rs#within_a_runtime_a_play_still_waiting_after_its_wait_fails_as_stuck",
    ),
    // Each half: a deadlock among tasks, and a schedule that can't be replayed.
    (
        "R40",
        "src/threads/tasks/tests.rs#two_locks_taken_in_opposite_orders_deadlock_naming_both_tasks",
    ),
    (
        "R40",
        "src/threads/tasks/tests.rs#a_schedule_that_can_t_be_replayed_says_so_and_why",
    ),
    // Each half: a point before each operation, and a spawn the executor owns.
    (
        "R41",
        "src/tokio/tests.rs#a_race_between_two_uncontended_locks_is_found_through_the_shims_and_not_tokio_s",
    ),
    (
        "R41",
        "src/tokio/tests.rs#a_race_between_two_spawned_tasks_is_found_in_columns_of_their_own",
    ),
    // Decision 183's pass: the traces candidate by candidate, and the strict filters it reaches past.
    (
        "R56",
        "src/shrink/tests/shared.rs#each_shrink_follows_the_contract_s_trace",
    ),
    (
        "R56",
        "src/shrink/tests/filtered.rs#a_strictly_filtered_number_shrinks_to_the_least_it_keeps",
    ),
    (
        "R56",
        "src/shrink/tests/filtered.rs#a_strict_filter_s_shrink_runs_these_candidates",
    ),
    // The docs the contract asks of every edition (decision 184): docs-check, pinned beside the
    // contract, run on the repository, holds the files, the READMEs' and CONTRIBUTING's headings
    // and links, the changelog, and where the doc-comment lint and the reference build are; the
    // docs crate's tests run the README's code.
    (
        "D1",
        "tests/contract/e2e.rs#the_docs_hold_what_rust_s_adoption_says",
    ),
    (
        "D2",
        "tests/contract/e2e.rs#the_docs_hold_what_rust_s_adoption_says",
    ),
    (
        "D3",
        "../../docs/tests/readme.rs#each_snippet_block_is_its_snippets",
    ),
    (
        "D3",
        "../../docs/tests/readme.rs#each_capture_block_is_its_capture",
    ),
    (
        "D4",
        "tests/contract/e2e.rs#the_docs_hold_what_rust_s_adoption_says",
    ),
    (
        "D5",
        "tests/contract/e2e.rs#the_docs_hold_what_rust_s_adoption_says",
    ),
    (
        "D6",
        "tests/contract/e2e.rs#the_docs_hold_what_rust_s_adoption_says",
    ),
    // The site's parts Rust lacks, each saying why: the site's build checks them
    // (`check-editions.mjs`), and docs-check, run here, says D8 is checked there.
    (
        "D8",
        "tests/contract/e2e.rs#the_docs_hold_what_rust_s_adoption_says",
    ),
    // The reference docs.rs builds for each release crates.io takes, where the contract says.
    (
        "D7",
        "tests/contract.rs#the_api_reference_is_docs_rs_s_for_each_release",
    ),
    // Each word shown at work under `# Examples` where it's declared, in a block rustdoc runs.
    (
        "D9",
        "tests/contract.rs#each_word_has_an_example_where_it_is_declared",
    ),
    // The reference's pages, read by the script CI builds them with (`.github/crates-docs.sh`).
    (
        "D10",
        "tests/contract.rs#the_reference_build_refuses_a_contract_number",
    ),
    // Decision 185's cases: the default, what wins over it, and what a seed draws.
    (
        "R57",
        "src/steps/tests/tries.rs#a_stateful_property_makes_five_hundred_tries_for_each_step",
    ),
    (
        "R57",
        "src/steps/tests/tries.rs#the_first_hundred_runs_are_the_ones_a_hundred_tries_drew",
    ),
    (
        "R57",
        "src/steps/tests/tries.rs#the_default_finds_the_race_that_a_hundred_tries_miss",
    ),
    // Decision 197: each draw's simplest value is tried before it's drawn afresh.
    (
        "C10",
        "src/property/tests/explained.rs#a_draw_that_fails_from_a_threshold_up_mattered",
    ),
    (
        "C10",
        "src/property/tests/explained.rs#the_simplest_value_is_a_try_more",
    ),
];
