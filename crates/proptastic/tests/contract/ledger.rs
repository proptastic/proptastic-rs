//! What the contract test can't read from the contract or the code: the words Rust hasn't built
//! yet, its own public names, and the tests that hold each binding, difference and scenario it
//! has. Each list is checked both ways, so an entry that goes stale fails as a missing one does.

/// The contract's words Rust hasn't built yet, in snake case, each with what brings it. One that
/// is built fails until it's taken off.
pub const UNBUILT_WORDS: &[(&str, &str)] = &[
    (
        "average_size",
        "a collection's average size, not yet in a slice",
    ),
    (
        "big_integers",
        "the scalars' `bigint` row, behind the `num-bigint` feature",
    ),
    ("date_times", "the value types, PD7 (E24)"),
    ("dates", "the value types, PD7 (E24)"),
    ("decimals", "the value types, PD7 (E24)"),
    (
        "drop",
        "handles (decision 105), planned with the step builder (E12)",
    ),
    ("durations", "the value types, PD7 (E24)"),
    ("every", "the value types, PD7 (E24)"),
    (
        "excluding",
        "the value types, PD7 (E24), through `IntoExcluding` (R3)",
    ),
    (
        "from_state",
        "handles (decision 105), planned with the step builder (E12)",
    ),
    (
        "handle",
        "handles (decision 105), planned with the step builder (E12)",
    ),
    (
        "handles",
        "handles (decision 105), planned with the step builder (E12)",
    ),
    ("in_serials", "the `serials` feature, PD7 (E24)"),
    ("in_zones", "the value types, PD7 (E24)"),
    ("instants", "the value types, PD7 (E24)"),
    (
        "keep",
        "handles (decision 105), planned with the step builder (E12)",
    ),
    ("offsets", "the value types, PD7 (E24)"),
    ("on", "the value types, PD7 (E24)"),
    (
        "paths",
        "the `paths` module (decision 120), behind the `paths` feature (E32), not yet in a slice",
    ),
    ("places", "the value types, PD7 (E24)"),
    ("times", "the value types, PD7 (E24)"),
    ("uuids", "the value types, PD7 (E24)"),
    ("zones", "the value types, PD7 (E24)"),
];

/// The contract's types Rust hasn't built, or binds in another form, each with why.
pub const UNBUILT_TYPES: &[(&str, &str)] = &[
    (
        "Argument",
        "handles (decision 105), planned with the step builder (E12)",
    ),
    ("Compares", "the comparison hooks, RL19 and RL20 (R14)"),
    (
        "Handle",
        "R10: the attribute `#[handle(\"account\")]` stands in its place",
    ),
    (
        "Handles",
        "handles (decision 105), planned with the step builder (E12)",
    ),
    (
        "PathProfile",
        "the `paths` module (decision 120), behind the `paths` feature (E32), not yet in a slice",
    ),
    (
        "Points",
        "R13: `proptastic::sync`'s types call the crate's own points, as no rewriter outside it does",
    ),
    ("Probes", "coverage probes, RL19 (R14)"),
    ("Serial", "the `serials` feature, PD7 (E24)"),
    (
        "StepBuilder",
        "R10: the attribute macro `#[step_builder]` stands in its place",
    ),
];

/// Items an implemented difference lists that Rust hasn't built, each with why.
pub const UNBUILT_ITEMS: &[(&str, &str)] = &[(
    "type:IntoExcluding",
    "R3's third helper comes with `.excluding(…)`, the value types' (E24, PD7)",
)];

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
        "choice",
        None,
        "`Source::choice`, the one draw a hand-written `Domain` makes",
    ),
    (
        "choices",
        None,
        "`Source::choices`, the choices a source drew",
    ),
    (
        "domains_under",
        Some("R4"),
        "the `internet` module's host names under the test's own top-level domains: Java overloads `domains`, Rust names it (R4)",
    ),
    (
        "emails_at",
        Some("R4"),
        "the `internet` module's emails under the test's own hosts: Java overloads `emails`, Rust names it (R4)",
    ),
    (
        "even",
        None,
        "`Source::even`, a choice drawn evenly, for a hand-written `Domain`",
    ),
    (
        "failure",
        None,
        "`CheckResult::failure`: a check returns `()` or a `Result`",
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
    (
        "flag",
        None,
        "`Source::flag`, a choice of two, for a hand-written `Domain`",
    ),
    ("flat", Some("R3"), "`Form::flat`, a literal on one line"),
    (
        "holds",
        Some("E25"),
        "`Arbitrary::holds`, the types a type holds, for `.with`",
    ),
    ("into_domain", Some("R3"), "`IntoDomain`'s one method"),
    ("is_empty", None, "`Run::is_empty`: whether steps drew none"),
    ("len", None, "`Run::len`: how many steps were drawn"),
    (
        "random",
        None,
        "`Source::random`, a source to draw from outside a property",
    ),
    (
        "replay",
        None,
        "`Source::replay`, a source that draws saved choices again",
    ),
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
        "step_builder",
        Some("R10"),
        "the attribute macro on a trait of steps, `StepBuilder`'s",
    ),
    (
        "text",
        Some("R3"),
        "`Form::text`, a literal a hand-written `SourceForm` writes",
    ),
    (
        "unpadded",
        None,
        "`InBase64::unpadded`: base64 without `=`, as Java's encoder `withoutPadding()` writes it",
    ),
    (
        "url_safe",
        None,
        "`InBase64::url_safe`: the URL-safe alphabet, as Java's `getUrlEncoder()` writes it",
    ),
    (
        "call_once",
        Some("R13"),
        "`Once::call_once`, std's, a point on a schedule",
    ),
    (
        "call_once_force",
        Some("R13"),
        "`Once::call_once_force`, std's, a point on a schedule",
    ),
    (
        "clear_poison",
        Some("R13"),
        "std's `clear_poison` on `Mutex` and `RwLock`",
    ),
    (
        "compare_exchange",
        Some("R13"),
        "an atomic's, std's, a point on a schedule",
    ),
    (
        "compare_exchange_weak",
        Some("R13"),
        "an atomic's, std's, a point on a schedule",
    ),
    (
        "fence",
        Some("R13"),
        "`atomic::fence`, std's, a point on a schedule",
    ),
    (
        "fetch_add",
        Some("R13"),
        "an atomic's, std's, a point on a schedule",
    ),
    (
        "fetch_and",
        Some("R13"),
        "an atomic's, std's, a point on a schedule",
    ),
    (
        "fetch_max",
        Some("R13"),
        "an atomic's, std's, a point on a schedule",
    ),
    (
        "fetch_min",
        Some("R13"),
        "an atomic's, std's, a point on a schedule",
    ),
    (
        "fetch_nand",
        Some("R13"),
        "an atomic's, std's, a point on a schedule",
    ),
    (
        "fetch_not",
        Some("R13"),
        "`AtomicBool::fetch_not`, std's, a point on a schedule",
    ),
    (
        "fetch_or",
        Some("R13"),
        "an atomic's, std's, a point on a schedule",
    ),
    (
        "fetch_sub",
        Some("R13"),
        "an atomic's, std's, a point on a schedule",
    ),
    (
        "fetch_update",
        Some("R13"),
        "an atomic's, std's, a point on a schedule",
    ),
    (
        "fetch_xor",
        Some("R13"),
        "an atomic's, std's, a point on a schedule",
    ),
    (
        "get_mut",
        Some("R13"),
        "std's, on the locks and atomics, through the only reference",
    ),
    ("into_inner", Some("R13"), "std's, on the locks and atomics"),
    ("is_completed", Some("R13"), "`Once::is_completed`, std's"),
    (
        "is_poisoned",
        Some("R13"),
        "std's `is_poisoned` on `Mutex` and `RwLock`",
    ),
    (
        "load",
        Some("R13"),
        "an atomic's, std's, a point on a schedule",
    ),
    (
        "new",
        Some("R13"),
        "std's constructors, each naming what it makes by its place",
    ),
    (
        "notify_all",
        Some("R13"),
        "`Condvar::notify_all`, std's, a point on a schedule",
    ),
    (
        "notify_one",
        Some("R13"),
        "`Condvar::notify_one`, std's, a point on a schedule",
    ),
    (
        "read",
        Some("R13"),
        "`RwLock::read`, std's, a point on a schedule",
    ),
    (
        "store",
        Some("R13"),
        "an atomic's, std's, a point on a schedule",
    ),
    (
        "swap",
        Some("R13"),
        "an atomic's, std's, a point on a schedule",
    ),
    (
        "timed_out",
        Some("R13"),
        "`WaitTimeoutResult::timed_out`, std's",
    ),
    (
        "try_read",
        Some("R13"),
        "`RwLock::try_read`, std's, a point on a schedule",
    ),
    (
        "try_write",
        Some("R13"),
        "`RwLock::try_write`, std's, a point on a schedule",
    ),
    (
        "urls_at",
        Some("R4"),
        "the `internet` module's URLs under the test's own hosts: Java overloads `urls`, Rust names it (R4)",
    ),
    (
        "wait",
        Some("R13"),
        "`Condvar::wait`, std's, letting its lock go on a schedule",
    ),
    (
        "wait_timeout",
        Some("R13"),
        "`Condvar::wait_timeout`, std's, timed out on a schedule when no thread can go on",
    ),
    (
        "wait_timeout_while",
        Some("R13"),
        "`Condvar::wait_timeout_while`, std's",
    ),
    ("wait_while", Some("R13"), "`Condvar::wait_while`, std's"),
    (
        "write",
        Some("R13"),
        "`RwLock::write`, std's, a point on a schedule",
    ),
    // Types beside the domains'.
    (
        "ByType",
        Some("E25"),
        "what `Arbitrary::arbitrary` draws a type's fields through",
    ),
    (
        "CheckResult",
        None,
        "what a check returns: `()` or a `Result`",
    ),
    (
        "Choice",
        None,
        "one of a try's choices, from `proptastic-files`",
    ),
    (
        "Choices",
        None,
        "a try's choices, from `proptastic-files`, which a `Source` replays",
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
        "IpAddresses",
        Some("R8"),
        "what `ip_addresses()` returns, in `proptastic::internet`",
    ),
    ("Mutex", Some("E14"), "what `lock(name)` returns"),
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
    ("Property", None, "what `for_all(…)` returns, the chain"),
    (
        "Run",
        None,
        "the steps a stateful property drew, as its check takes them",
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
        "Threads",
        Some("E13"),
        "the domain `.threads(n)` draws threads of steps from",
    ),
    (
        "Arc",
        Some("R13"),
        "std's, re-exported so `proptastic::sync` stands for `std::sync`",
    ),
    (
        "Condvar",
        Some("R13"),
        "std's, swapped in by `cfg(proptastic)`",
    ),
    (
        "LockResult",
        Some("R13"),
        "std's, re-exported so `proptastic::sync` stands for `std::sync`",
    ),
    (
        "Once",
        Some("R13"),
        "std's, swapped in by `cfg(proptastic)`",
    ),
    (
        "PoisonError",
        Some("R13"),
        "std's, re-exported so `proptastic::sync` stands for `std::sync`",
    ),
    (
        "RwLock",
        Some("R13"),
        "std's, swapped in by `cfg(proptastic)`",
    ),
    ("RwLockReadGuard", Some("R13"), "what `RwLock::read` holds"),
    (
        "RwLockWriteGuard",
        Some("R13"),
        "what `RwLock::write` holds",
    ),
    (
        "TryLockError",
        Some("R13"),
        "std's, re-exported so `proptastic::sync` stands for `std::sync`",
    ),
    (
        "TryLockResult",
        Some("R13"),
        "std's, re-exported so `proptastic::sync` stands for `std::sync`",
    ),
    (
        "Urls",
        Some("R8"),
        "what `urls()` and `urls_at(…)` return, in `proptastic::internet`",
    ),
    (
        "WaitTimeoutResult",
        Some("R13"),
        "what a timed wait gives, as std's can't be made outside std",
    ),
    (
        "Weak",
        Some("R13"),
        "std's, re-exported so `proptastic::sync` stands for `std::sync`",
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
        "atomic",
        Some("R13"),
        "`proptastic::sync::atomic`, std's atomics swapped in by `cfg(proptastic)`",
    ),
    (
        "internet",
        Some("E24"),
        "`proptastic::internet`, the `internet` module (decision 94)",
    ),
    (
        "sync",
        Some("R13"),
        "std's synchronisation, swapped in by `cfg(proptastic)`, and `lock(name)`'s `Mutex`",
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
    (
        "E8",
        "tests/contract.rs#each_scenario_reports_what_the_contract_says",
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
        "E23",
        "src/files/tests.rs#each_golden_id_is_the_one_the_store_saves",
    ),
    (
        "E25",
        "src/arbitrary/tests.rs#with_gives_a_field_its_own_domain_at_any_depth",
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
        "src/models/tests.rs#the_graphs_tlc_dumps_are_those_the_java_edition_committed",
    ),
    ("R1", "src/domain/tests.rs#a_tuple_draws_each_part_in_order"),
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
        "src/steps/tests/built.rs#a_trait_s_methods_are_steps_pinned_as_their_own_calls",
    ),
    (
        "E16",
        "src/domains/strings/matching/tests.rs#every_draw_matches_in_full",
    ),
    (
        "R10",
        "src/steps/tests/built.rs#a_trait_s_methods_are_steps_pinned_as_their_own_calls",
    ),
    (
        "E14",
        "tests/races.rs#a_step_that_panics_holding_a_lock_names_the_lock_it_poisoned",
    ),
    (
        "R13",
        "src/sync/atomics/tests.rs#on_a_schedule_each_operation_is_a_point_named_by_its_place",
    ),
];
