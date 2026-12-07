//! What the contract test can't read from the contract or the code: the words Rust hasn't built
//! yet, its own public names, and the tests that hold each binding, difference and scenario it
//! has. Each list is checked both ways, so an entry that goes stale fails as a missing one does.

/// The contract's words Rust hasn't built yet, in snake case, each with what brings it. One that
/// is built fails until it's taken off.
pub const UNBUILT_WORDS: &[(&str, &str)] = &[
    (
        "ambient",
        "Java only (decision 162): a default locale and time zone are the JVM's",
    ),
    (
        "equality_laws",
        "equality's laws as one word, EC6 (decision 151), for 1.1.0",
    ),
    (
        "lone_surrogates",
        "Java only (decision 163): Rust's `String` and `char` can't hold one",
    ),
    (
        "numerals",
        "text that looks like a number, EC11 (decision 154), for 1.1.0",
    ),
    (
        "order_laws",
        "a comparator's laws as one word, EC2 (decision 150), for 1.1.0",
    ),
];

/// The contract's types Rust hasn't built, or binds in another form, each with why.
pub const UNBUILT_TYPES: &[(&str, &str)] = &[
    ("Compares", "the comparison hooks, RL19 and RL20 (R14)"),
    (
        "Handle",
        "R10: the attribute `#[handle(\"account\")]` stands in its place",
    ),
    (
        "Points",
        "R13: `proptastic::sync`'s types call the crate's own points, as no rewriter outside it does",
    ),
    ("Probes", "coverage probes, RL19 (R14)"),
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
    // R41's shims of tokio's names, which the contract lists no items for yet.
    (
        "abort",
        Some("R41"),
        "`JoinHandle::abort`, tokio's, on the `tokio` feature's shim of `spawn`'s handle",
    ),
    (
        "acquire",
        Some("R41"),
        "`Semaphore::acquire`, tokio's, a point first on the `tokio` feature's shim",
    ),
    (
        "acquire_many",
        Some("R41"),
        "`Semaphore::acquire_many`, tokio's, a point first on the `tokio` feature's shim",
    ),
    (
        "changed",
        Some("R41"),
        "`watch::Receiver::changed`, tokio's, a point first on the `tokio` feature's shim",
    ),
    (
        "channel",
        Some("R41"),
        "`mpsc::channel`, `oneshot::channel` and `watch::channel`, tokio's, made of the `tokio` feature's shims",
    ),
    (
        "enable",
        Some("R41"),
        "`Notified::enable`, tokio's, on the `tokio` feature's shim of a notify's wait",
    ),
    (
        "into_panic",
        Some("R41"),
        "`JoinError::into_panic`, tokio's, on the `tokio` feature's shim",
    ),
    (
        "is_cancelled",
        Some("R41"),
        "`JoinError::is_cancelled`, tokio's, on the `tokio` feature's shim",
    ),
    (
        "is_finished",
        Some("R41"),
        "`JoinHandle::is_finished`, tokio's, on the `tokio` feature's shim",
    ),
    (
        "is_panic",
        Some("R41"),
        "`JoinError::is_panic`, tokio's, on the `tokio` feature's shim",
    ),
    (
        "notified",
        Some("R41"),
        "`Notify::notified`, tokio's, a point first on the `tokio` feature's shim",
    ),
    (
        "recv",
        Some("R41"),
        "`mpsc::Receiver::recv`, tokio's, a point first on the `tokio` feature's shim",
    ),
    (
        "reserve",
        Some("R41"),
        "`mpsc::Sender::reserve`, tokio's, a point first on the `tokio` feature's shim",
    ),
    (
        "send",
        Some("R41"),
        "`mpsc::Sender::send`, tokio's, a point first on the `tokio` feature's shim",
    ),
    (
        "spawn",
        Some("R41"),
        "`tokio::spawn`'s shim behind the `tokio` feature, a task the executor plays inside a play",
    ),
    (
        "subscribe",
        Some("R41"),
        "`watch::Sender::subscribe`, tokio's, giving the `tokio` feature's shim of a receiver",
    ),
    (
        "try_into_panic",
        Some("R41"),
        "`JoinError::try_into_panic`, tokio's, on the `tokio` feature's shim",
    ),
    (
        "unbounded_channel",
        Some("R41"),
        "`mpsc::unbounded_channel`, tokio's, made of the `tokio` feature's shims",
    ),
    (
        "AcquireError",
        Some("R41"),
        "tokio's, re-exported beside the `tokio` feature's shims so they stand for `tokio::sync`",
    ),
    (
        "JoinError",
        Some("R41"),
        "`tokio::task::JoinError`'s shim behind the `tokio` feature: a played task's panic or cancelling",
    ),
    (
        "JoinHandle",
        Some("R41"),
        "`tokio::task::JoinHandle`'s shim behind the `tokio` feature, the handle of a task the executor plays",
    ),
    (
        "MappedMutexGuard",
        Some("R41"),
        "tokio's, re-exported beside the `tokio` feature's shims so they stand for `tokio::sync`",
    ),
    (
        "Notified",
        Some("R41"),
        "`tokio::sync::futures::Notified`'s shim behind the `tokio` feature, a point before the wait",
    ),
    (
        "Notify",
        Some("R41"),
        "`tokio::sync::Notify`'s shim behind the `tokio` feature",
    ),
    (
        "OwnedMutexGuard",
        Some("R41"),
        "tokio's, re-exported beside the `tokio` feature's shims so they stand for `tokio::sync`",
    ),
    (
        "OwnedPermit",
        Some("R41"),
        "tokio's, re-exported beside the `tokio` feature's shims so they stand for `tokio::sync::mpsc`",
    ),
    (
        "OwnedSemaphorePermit",
        Some("R41"),
        "tokio's, re-exported beside the `tokio` feature's shims so they stand for `tokio::sync`",
    ),
    (
        "Permit",
        Some("R41"),
        "tokio's, re-exported beside the `tokio` feature's shims so they stand for `tokio::sync::mpsc`",
    ),
    (
        "Receiver",
        Some("R41"),
        "`mpsc`'s, `oneshot`'s and `watch`'s receivers' shims behind the `tokio` feature",
    ),
    (
        "Ref",
        Some("R41"),
        "tokio's, re-exported beside the `tokio` feature's shims so they stand for `tokio::sync::watch`",
    ),
    (
        "Semaphore",
        Some("R41"),
        "`tokio::sync::Semaphore`'s shim behind the `tokio` feature",
    ),
    (
        "SemaphorePermit",
        Some("R41"),
        "tokio's, re-exported beside the `tokio` feature's shims so they stand for `tokio::sync`",
    ),
    (
        "Sender",
        Some("R41"),
        "`mpsc`'s and `watch`'s senders' shims behind the `tokio` feature, and `oneshot`'s, tokio's own",
    ),
    (
        "TryAcquireError",
        Some("R41"),
        "tokio's, re-exported beside the `tokio` feature's shims so they stand for `tokio::sync`",
    ),
    (
        "UnboundedReceiver",
        Some("R41"),
        "`tokio::sync::mpsc::UnboundedReceiver`'s shim behind the `tokio` feature",
    ),
    (
        "UnboundedSender",
        Some("R41"),
        "tokio's, re-exported beside the `tokio` feature's shims so they stand for `tokio::sync::mpsc`",
    ),
    (
        "WeakSender",
        Some("R41"),
        "tokio's, re-exported beside the `tokio` feature's shims so they stand for `tokio::sync::mpsc`",
    ),
    (
        "error",
        Some("R41"),
        "`mpsc::error`, `oneshot::error` and `watch::error`, tokio's, re-exported beside the `tokio` feature's shims",
    ),
    (
        "mpsc",
        Some("R41"),
        "`proptastic::tokio::sync::mpsc`, the `tokio` feature's shims of `tokio::sync::mpsc`",
    ),
    (
        "oneshot",
        Some("R41"),
        "`proptastic::tokio::sync::oneshot`, the `tokio` feature's shims of `tokio::sync::oneshot`",
    ),
    (
        "tokio",
        Some("R41"),
        "`proptastic::tokio`, the `tokio` feature's shims of `tokio::sync` and `spawn`",
    ),
    (
        "watch",
        Some("R41"),
        "`proptastic::tokio::sync::watch`, the `tokio` feature's shims of `tokio::sync::watch`",
    ),
];

/// The test that holds each binding, difference and scenario Rust has that lists no items, as
/// `<file under the crate>#<test>`: an entry with items is held by its items being public.
pub const HELD: &[(&str, &str)] = &[
    (
        "C1",
        "tests/contract.rs#each_scenario_reports_what_the_contract_says",
    ),
    (
        "C2",
        "tests/contract.rs#each_scenario_reports_what_the_contract_says",
    ),
    (
        "C3",
        "tests/contract.rs#each_scenario_reports_what_the_contract_says",
    ),
    (
        "C4",
        "tests/contract.rs#each_scenario_reports_what_the_contract_says",
    ),
    (
        "C5",
        "tests/contract.rs#each_scenario_reports_what_the_contract_says",
    ),
    (
        "C6",
        "tests/contract.rs#each_scenario_reports_what_the_contract_says",
    ),
    (
        "C7",
        "tests/contract.rs#each_scenario_reports_what_the_contract_says",
    ),
    (
        "E1",
        "src/settings/tests.rs#the_settings_read_the_contracts_variables",
    ),
    (
        "E2",
        "src/identity.rs#the_contract_s_ids_name_the_binary_then_the_path",
    ),
    (
        "E3",
        "src/rerun/tests.rs#cargo_runs_the_one_test_in_its_own_test_binary",
    ),
    (
        "E4",
        "tests/files.rs#the_files_go_to_the_target_directory_the_binary_is_in",
    ),
    (
        "E5",
        "src/settings/tests.rs#rust_s_own_variables_force_colour_too",
    ),
    (
        "E6",
        "src/source_form/tests.rs#a_string_is_quoted_and_owned_in_source",
    ),
    ("E7", "tests/report.rs#what_a_reader_can_t_see_is_escaped"),
    // Each part: a pin put into a chain, laid out as rustfmt lays it, and refused where it can't
    // go. The pin is the CLI's, in its own crate.
    (
        "E20",
        "../proptastic-pin/src/rust/one_line/tests.rs#a_one_line_chain_breaks_before_the_pin_and_its_closure_moves_in",
    ),
    (
        "E20",
        "../proptastic-pin/src/rust/layout/tests.rs#each_pin_is_laid_out_as_rustfmt_lays_it_with_its_tokens",
    ),
    (
        "E20",
        "../proptastic-pin/src/rust/tests.rs#rusts_refusals_are_said_in_a_persons_words",
    ),
    (
        "E8",
        "tests/report.rs#the_attribute_names_each_draw_where_a_failure_names_one",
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
        "tests/report.rs#a_string_long_in_bytes_shrinks_to_everyday_characters",
    ),
    (
        "E21",
        "src/search/tests.rs#an_armed_property_searches_in_place_of_its_tries_and_claims_no_pass",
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
        "src/models/tests.rs#building_writes_each_graph_and_checking_finds_one_that_drifted",
    ),
    (
        "E32",
        "src/paths/tests.rs#each_profile_s_rules_are_the_contract_s",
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
    (
        "R9",
        "src/tla/tests.rs#a_spec_is_followed_by_named_steps_under_settings_that_hold",
    ),
    (
        "R2",
        "src/domains/doubles/tests.rs#f32_draws_by_the_same_laws_in_its_own_range",
    ),
    (
        "R6",
        "tests/report.rs#a_failure_shows_its_input_its_pin_where_it_failed_and_its_event",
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
        "src/threads/tests.rs#a_thread_stuck_where_proptastic_can_t_see_fails_saying_so",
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
        "tests/races.rs#a_step_that_panics_holding_a_lock_names_the_lock_it_poisoned",
    ),
    (
        "E19",
        "src/rerun/tests.rs#nextest_selects_the_test_by_its_binary_id_and_its_exact_path",
    ),
    (
        "R15",
        "src/search/tests.rs#the_search_taken_from_the_environment_is_for_its_property_once",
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
        "tests/report.rs#another_crate_s_type_s_pin_line_compiles_and_fails_as_it_did",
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
        "tests/report.rs#an_async_check_fails_as_a_sync_one_does_from_the_same_seed",
    ),
    (
        "R37",
        "tests/report.rs#async_steps_shrink_and_pin_as_steps_that_return_do",
    ),
    (
        "R38",
        "src/threads/tasks/tests.rs#the_lost_update_on_a_tokio_mutex_across_an_await_is_found_shrunk_and_pinned",
    ),
    // Each half: a try still waiting, and a play of tasks.
    (
        "R39",
        "src/property/tests/asynchronous.rs#a_try_still_waiting_when_its_time_is_up_fails_as_stuck_and_shrinks",
    ),
    (
        "R39",
        "src/threads/tasks/tests.rs#within_a_runtime_a_play_still_waiting_after_its_wait_fails_as_stuck",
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
];
