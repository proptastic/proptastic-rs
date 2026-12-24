//! The Rust edition keeps proptastic's contract, `contract/v1.json`, pinned at the repository's
//! root (`contract/pin.json`). Every word Rust has, in snake case, is a public name here, and every
//! public name an author writes is one of the contract's words or types, an item of a difference
//! registered for Rust, or one of Rust's own, listed in `contract/ledger.rs` with the difference
//! that covers it. No word another edition registers, or the contract holds back, is here, and no
//! planned one is built yet.
//!
//! The public names are read from the sources (`contract/surface.rs`), as rustfmt lays them out:
//! rustdoc's JSON would say them without reading layout, but it needs a nightly toolchain and
//! its format moves with each release, and the library is built on stable from 1.85.
//!
//! Each binding, difference and conformance scenario the contract marks `implemented` for Rust is
//! held here: by its items being public, or by the test `ledger::HELD` names. One the contract
//! still marks `pending` that is held is printed, not failed, so the contract can catch up; one
//! that isn't held has none of its items built.
//!
//! The rest is the contract's data, held against the library: the named alphabets, the types the
//! `types` binding names and the scalars drawn by type, the schemas the files are written to, the
//! conformance scenarios' reports, and the golden choices. The settings, the golden ids, corpus
//! names and file names, and the golden identifiers go through the library's own reader, store and
//! checks, which only its unit tests reach: `settings::tests::the_settings_read_the_contracts_variables`,
//! `files::tests`' `each_golden_*` (the `goldenIds` binding, E23), and
//! `domains::identifiers::tests::each_golden_identifier_is_its_body_and_its_check` (decision 98).
#![expect(
    clippy::unwrap_used,
    reason = "a helper here asserts as the tests it serves do: a value that isn't there fails the test"
)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use proptastic::domains::alphabets;
use proptastic::{Choices, Domain, Source, any, doubles, floats, integers, lists, strings};
use serde_json::Value;
use sha2::Digest;

#[path = "contract/conformance.rs"]
mod conformance;

#[path = "contract/ledger.rs"]
mod ledger;

#[path = "contract/surface.rs"]
mod surface;

use surface::Surface;

const EDITION: &str = "rust";

fn crate_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn contract() -> Value {
    serde_json::from_str(&read(&crate_dir().join("../../contract/v1.json"))).unwrap()
}

fn surface() -> Surface {
    Surface::of(&crate_dir().join("src"))
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
}

fn array(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

fn strings_of(value: &Value) -> Vec<String> {
    array(value).iter().map(|item| text(item).into()).collect()
}

/// `forAll` as Rust cases it: `for_all`.
fn snake(word: &str) -> String {
    let mut cased = String::new();
    for c in word.chars() {
        if c.is_ascii_uppercase() {
            cased.push('_');
        }
        cased.push(c.to_ascii_lowercase());
    }
    cased
}

/// The contract's words, in snake case, or its types.
fn listed(contract: &Value, list: &str) -> BTreeSet<String> {
    let cased = |item: &Value| match list {
        "words" => snake(text(&item["word"])),
        _ => text(&item["type"]).to_string(),
    };
    array(&contract[list]).iter().map(cased).collect()
}

/// Whether `difference` binds `edition`: a difference every edition binds, or one for it.
fn binds(difference: &Value, edition: &str) -> bool {
    difference["each"] == true
        || strings_of(&difference["editions"])
            .iter()
            .any(|e| e == edition)
}

/// The items of `kind`, `word`, `type` or `package`, of the differences for Rust, if `rust`, or
/// for the other editions, each as Rust names it.
fn registered(contract: &Value, kind: &str, rust: bool) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for difference in array(&contract["differences"]) {
        if binds(difference, EDITION) != rust {
            continue;
        }
        for item in strings_of(&difference["items"]) {
            if let Some(name) = item
                .strip_prefix(kind)
                .and_then(|rest| rest.strip_prefix(':'))
            {
                names.insert(cased(kind, name));
            }
        }
    }
    names
}

/// An item's name as Rust has it: a word in snake case, a package by its last part.
fn cased(kind: &str, name: &str) -> String {
    match kind {
        "word" => snake(name),
        "package" => name.rsplit("::").next().unwrap_or(name).to_string(),
        _ => name.to_string(),
    }
}

/// `word:for_all` for an item `word:forAll`: an item as Rust's public names are written.
fn item_cased(item: &str) -> String {
    let (kind, name) = item.split_once(':').unwrap();
    format!("{kind}:{}", cased(kind, name))
}

/// Every public name of the kinds an item names, `word:`, `type:` and `package:`, as items.
fn public_items(surface: &Surface) -> BTreeSet<String> {
    let words = surface.functions.iter().map(|name| format!("word:{name}"));
    let types = surface.types.iter().map(|name| format!("type:{name}"));
    let packages = surface.modules.iter().map(|name| format!("package:{name}"));
    words.chain(types).chain(packages).collect()
}

#[test]
fn the_rust_edition_binds_each_difference_every_edition_binds() {
    let contract = contract();
    let rust = &contract["editions"][EDITION];
    let bound: BTreeSet<&String> = rust["bindings"].as_object().unwrap().keys().collect();
    let each: BTreeSet<String> = array(&contract["differences"])
        .iter()
        .filter(|difference| difference["each"] == true)
        .map(|difference| text(&difference["binding"]).to_string())
        .collect();
    assert_eq!(bound, each.iter().collect(), "Rust's bindings");
    let states = strings_of(&contract["adoption"]["states"]);
    for (id, entry) in rust["adoption"].as_object().unwrap() {
        assert!(states.contains(&text(&entry["state"]).to_string()), "{id}");
    }
}

/// Every word of the contract is a public name, in snake case, but those Rust hasn't built yet.
#[test]
fn every_word_rust_has_is_a_public_name() {
    let contract = contract();
    let surface = surface();
    let words = listed(&contract, "words");
    let unbuilt: BTreeSet<String> = ledger::UNBUILT_WORDS
        .iter()
        .map(|(word, ..)| (*word).to_string())
        .collect();
    let missing: Vec<&String> = words
        .difference(&unbuilt)
        .filter(|word| !surface.functions.contains(*word))
        .collect();
    assert!(
        missing.is_empty(),
        "the contract's words Rust doesn't have: build them, or list them in ledger::UNBUILT_WORDS \
         with what brings them: {missing:?}"
    );
    let stale: Vec<&String> = unbuilt
        .iter()
        .filter(|word| !words.contains(*word) || surface.functions.contains(*word))
        .collect();
    assert!(
        stale.is_empty(),
        "ledger::UNBUILT_WORDS lists words that are built, or aren't the contract's: {stale:?}"
    );
}

/// Each word Rust hasn't built has a difference for Rust that says why: one the contract has, so
/// Rust's adoption counts it, and that binds Rust; an absent one lists the word.
#[test]
fn every_unbuilt_word_is_a_registered_difference() {
    let contract = contract();
    for (word, id, _) in ledger::UNBUILT_WORDS {
        let difference = array(&contract["differences"])
            .iter()
            .find(|difference| difference["id"] == *id);
        let Some(difference) = difference else {
            panic!("{word}'s {id} isn't one of the contract's differences: register it");
        };
        assert!(binds(difference, EDITION), "{word}'s {id} isn't Rust's");
        if difference["kind"] == "absent" {
            let items: Vec<String> = strings_of(&difference["items"])
                .iter()
                .map(|item| item_cased(item))
                .collect();
            assert!(
                items.contains(&format!("word:{word}")),
                "{word}'s {id} is absent, so it lists word:{word}: {items:?}"
            );
        }
    }
}

/// The names the contract knows for Rust: its words and types, the items of Rust's differences,
/// and the types the domain functions return, R8's package `proptastic::domains`.
fn known(contract: &Value, surface: &Surface) -> BTreeSet<String> {
    let mut known = listed(contract, "words");
    known.extend(listed(contract, "types"));
    for kind in ["word", "type", "package"] {
        known.extend(registered(contract, kind, true));
    }
    known.extend(surface.domain_types.iter().cloned());
    known
}

/// Every public function, method, type and module is a word, a type, an item of a difference for
/// Rust, or one of Rust's own, which says the difference that covers it.
#[test]
fn every_public_name_is_a_word_a_type_or_a_registered_difference() {
    let contract = contract();
    let surface = surface();
    let known = known(&contract, &surface);
    let own: BTreeSet<&str> = ledger::OWN.iter().map(|(name, ..)| *name).collect();
    let public: BTreeSet<&String> = surface
        .functions
        .iter()
        .chain(&surface.types)
        .chain(&surface.modules)
        .collect();
    let unknown: Vec<&&String> = public
        .iter()
        .filter(|name| !known.contains(**name) && !own.contains(name.as_str()))
        .collect();
    assert!(
        unknown.is_empty(),
        "public names the contract doesn't have: add them to its words or types, register them \
         as a Rust difference's items, or list them in ledger::OWN with why: {unknown:?}"
    );
    for (name, difference, _) in ledger::OWN {
        let name = (*name).to_string();
        assert!(
            public.contains(&name),
            "ledger::OWN lists {name}, which isn't public"
        );
        assert!(
            !known.contains(&name),
            "ledger::OWN lists {name}, which the contract has"
        );
        if let Some(id) = difference {
            let found = array(&contract["differences"])
                .iter()
                .find(|d| d["id"] == *id);
            assert!(found.is_some_and(|d| binds(d, EDITION)), "{name}'s {id}");
        }
    }
}

/// The names Rust has that no difference registers yet, printed for the contract to register.
#[test]
fn rusts_own_names_no_difference_registers_are_said() {
    let unregistered: Vec<String> = ledger::OWN
        .iter()
        .filter(|(_, difference, _)| difference.is_none())
        .map(|(name, _, why)| format!("  {name}: {why}"))
        .collect();
    println!(
        "Rust's public names no difference registers yet:\n{}",
        unregistered.join("\n")
    );
}

/// Every type of the contract's is public, but those Rust hasn't built or binds in another form.
#[test]
fn the_contracts_types_rust_has_are_public() {
    let contract = contract();
    let surface = surface();
    let types = listed(&contract, "types");
    let unbuilt: BTreeSet<String> = ledger::UNBUILT_TYPES
        .iter()
        .map(|(name, _)| (*name).to_string())
        .collect();
    let missing: Vec<&String> = types
        .difference(&unbuilt)
        .filter(|name| !surface.types.contains(*name))
        .collect();
    assert!(
        missing.is_empty(),
        "the contract's types Rust lacks: {missing:?}"
    );
    let stale: Vec<&String> = unbuilt
        .iter()
        .filter(|name| !types.contains(*name) || surface.types.contains(*name))
        .collect();
    assert!(
        stale.is_empty(),
        "ledger::UNBUILT_TYPES lists built types: {stale:?}"
    );
}

/// No word or type another edition's difference registers, nor one the contract holds back from
/// 1.0, is public here, unless it's also a word every edition shares.
#[test]
fn no_other_editions_name_is_here() {
    let contract = contract();
    let surface = surface();
    let shared = listed(&contract, "words");
    let mut elsewhere: BTreeSet<String> = registered(&contract, "word", false)
        .difference(&registered(&contract, "word", true))
        .filter(|word| !shared.contains(*word))
        .cloned()
        .collect();
    elsewhere.extend(
        strings_of(&contract["notInV1"])
            .iter()
            .map(|word| snake(word)),
    );
    let here: Vec<&String> = elsewhere.intersection(&surface.functions).collect();
    assert!(here.is_empty(), "words other editions keep: {here:?}");
    let (theirs, ours) = (
        registered(&contract, "type", false),
        registered(&contract, "type", true),
    );
    let here: Vec<&String> = theirs
        .difference(&ours)
        .filter(|name| surface.types.contains(*name))
        .collect();
    assert!(here.is_empty(), "types other editions keep: {here:?}");
}

/// A word the contract marks planned is decided and in no edition yet (decision 78).
#[test]
fn a_planned_word_isnt_built_yet() {
    let contract = contract();
    let surface = surface();
    let built: Vec<String> = array(&contract["words"])
        .iter()
        .filter(|word| word["status"] == "planned")
        .map(|word| snake(text(&word["word"])))
        .filter(|word| surface.functions.contains(word))
        .collect();
    assert!(
        built.is_empty(),
        "planned words Rust has: drop their \"status\": \"planned\" (decision 78): {built:?}"
    );
}

/// Each difference's items, by its id, as Rust names them.
fn items(contract: &Value) -> BTreeMap<String, Vec<String>> {
    array(&contract["differences"])
        .iter()
        .map(|difference| {
            let named = strings_of(&difference["items"])
                .into_iter()
                .map(|i| item_cased(&i));
            (text(&difference["id"]).to_string(), named.collect())
        })
        .collect()
}

/// Whether an entry with `items` is held by them: it names a word or a type, and each is public
/// but those `ledger::UNBUILT_ITEMS` lists, and a scalar, which the scalars' test holds.
fn held_by_items(items: &[String], public: &BTreeSet<String>) -> bool {
    let unbuilt: BTreeSet<String> = ledger::UNBUILT_ITEMS
        .iter()
        .map(|(item, _)| item_cased(item))
        .collect();
    let names = |item: &&String| item.starts_with("word:") || item.starts_with("type:");
    items.iter().any(|item| names(&item))
        && items
            .iter()
            .filter(|item| !unbuilt.contains(*item) && !item.starts_with("scalar:"))
            .all(|item| public.contains(item))
}

/// Each entry of Rust's adoption, by id, and whether it's held here: by `ledger::HELD`'s test,
/// or by its items.
fn held(contract: &Value, surface: &Surface) -> BTreeMap<String, bool> {
    let public = public_items(surface);
    let items = items(contract);
    let adoption = contract["editions"][EDITION]["adoption"]
        .as_object()
        .unwrap();
    adoption
        .keys()
        .map(|id| {
            let listed = ledger::HELD.iter().any(|(held, _)| held == id);
            let named = items.get(id).map_or(&[][..], Vec::as_slice);
            (id.clone(), listed || held_by_items(named, &public))
        })
        .collect()
}

/// Each entry the contract marks implemented for Rust is held here, and each test `ledger::HELD`
/// names is there.
#[test]
fn each_entry_rust_has_implemented_is_held() {
    let contract = contract();
    let held = held(&contract, &surface());
    let adoption = &contract["editions"][EDITION]["adoption"];
    let unheld: Vec<&String> = held
        .iter()
        .filter(|(id, held)| adoption[id.as_str()]["state"] == "implemented" && !**held)
        .map(|(id, _)| id)
        .collect();
    assert!(
        unheld.is_empty(),
        "implemented in the contract, and held by nothing here: list the test that holds each in \
         ledger::HELD: {unheld:?}"
    );
    for (id, place) in ledger::HELD {
        assert!(
            held.contains_key(*id),
            "ledger::HELD's {id} isn't in Rust's adoption"
        );
        let (file, test) = place.split_once('#').unwrap();
        let source = read(&crate_dir().join(file));
        assert!(
            source.contains(&format!("fn {test}(")),
            "{id}: {place} isn't a test"
        );
    }
}

/// D9: each word Rust has is shown at work in the doc comment of a public declaration that spells
/// it, under `# Examples`, as docs.rs readers look for it, in a block rustdoc compiles and runs as
/// a test, so the reference shows only code that runs.
#[test]
fn each_word_has_an_example_where_it_is_declared() {
    let contract = contract();
    let surface = surface();
    let unbuilt: BTreeSet<&str> = ledger::UNBUILT_WORDS
        .iter()
        .map(|(word, ..)| *word)
        .collect();
    let missing: Vec<String> = listed(&contract, "words")
        .into_iter()
        .filter(|word| !unbuilt.contains(word.as_str()) && !surface.exemplified.contains(word))
        .collect();
    assert!(
        missing.is_empty(),
        "words with no example under `# Examples` in a doc comment of a public declaration \
         that spells them: {missing:?}"
    );
}

/// D7: the API reference is docs.rs's, which builds each release crates.io takes, at the address
/// the contract names, `{version}` the release; the crate's README links it.
#[test]
fn the_api_reference_is_docs_rs_s_for_each_release() {
    let contract = contract();
    let reference = text(&contract["editions"][EDITION]["docs"]["reference"]);
    assert_eq!(
        reference,
        "https://docs.rs/proptastic/{version}/proptastic/"
    );
    let readme = read(&crate_dir().join("README.md"));
    assert!(readme.contains("(https://docs.rs/proptastic)"), "{readme}");
}

/// D10: CI builds the API reference with the script that reads its pages and fails on one that
/// cites the contract by number, which no reader can look up.
#[test]
fn the_reference_build_refuses_a_contract_number() {
    let github = crate_dir().join("../../.github");
    let ci = read(&github.join("workflows/ci.yml"));
    assert!(ci.contains("run: sh .github/crates-docs.sh\n"), "{ci}");
    let script = read(&github.join("crates-docs.sh"));
    let refusal = script.split_once("if [ -n \"$cited\" ]; then").unwrap().1;
    assert!(script.contains(r"\bdecisions? \d+"), "{script}");
    assert!(refusal.contains("exit 1"), "{refusal}");
}

/// A pending entry nothing here holds has none of its items built, so a planned name isn't built
/// before its entry says so.
#[test]
fn a_pending_entry_has_none_of_its_items_built() {
    let contract = contract();
    let surface = surface();
    let held = held(&contract, &surface);
    let public = public_items(&surface);
    let adoption = &contract["editions"][EDITION]["adoption"];
    for (id, items) in items(&contract) {
        if adoption[id.as_str()]["state"] != "pending" || held[&id] {
            continue;
        }
        let built: Vec<&String> = items.iter().filter(|i| public.contains(*i)).collect();
        assert!(built.is_empty(), "{id} is pending, but {built:?} are built");
    }
}

/// The entries the contract still marks pending for Rust that the library already holds, printed
/// so the contract can mark them implemented: never a failure, as the contract moves after.
#[test]
fn adoption_the_contract_has_yet_to_catch_up_with_is_said() {
    let contract = contract();
    let adoption = &contract["editions"][EDITION]["adoption"];
    let mut drift: Vec<String> = held(&contract, &surface())
        .into_iter()
        .filter(|(id, held)| *held && adoption[id.as_str()]["state"] == "pending")
        .map(|(id, _)| id)
        .collect();
    // E3 before E17: by the letter, then the number.
    drift.sort_by_key(|id| {
        (
            id[..1].to_string(),
            id[1..].parse::<u32>().unwrap_or_default(),
        )
    });
    println!(
        "pending for Rust in the contract, and held here: {}",
        drift.join(", ")
    );
}

/// Each named alphabet is the constant of that name in `proptastic::domains::alphabets`,
/// character for character, and there are no others (E27, decision 96).
#[test]
fn the_alphabets_are_the_contracts() {
    let contract = contract();
    let ours = BTreeMap::from([
        ("ALPHANUMERIC", alphabets::ALPHANUMERIC),
        ("DIGITS", alphabets::DIGITS),
        ("HEX_DIGITS", alphabets::HEX_DIGITS),
        ("LETTERS", alphabets::LETTERS),
        ("LOWERCASE", alphabets::LOWERCASE),
        ("PRINTABLE_ASCII", alphabets::PRINTABLE_ASCII),
        ("UPPERCASE", alphabets::UPPERCASE),
        ("WHITESPACE", alphabets::WHITESPACE),
    ]);
    let theirs: BTreeMap<&str, &str> = contract["strings"]["alphabets"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(name, characters)| (name.as_str(), text(characters)))
        .collect();
    assert_eq!(ours, theirs);
    let constants: BTreeSet<String> = surface().constants;
    let named: BTreeSet<String> = ours.keys().map(|name| (*name).to_string()).collect();
    assert_eq!(constants, named);
}

/// What one draw of `domain` makes from the choices `text`.
fn drawn<T>(domain: impl Domain<T>, text: &str) -> T {
    Source::replay(&Choices::parse(text).unwrap()).draw(domain)
}

/// The types the `types` binding names are the ones the domains draw (E28): this compiles only
/// if they are. And each of the contract's scalars with a Rust type and no feature is drawn by
/// type, `char` as the `character` binding has it (E26).
#[test]
fn each_type_the_types_binding_names_is_drawn() {
    let _: f64 = drawn(doubles::<f64>(), "");
    let _: f32 = drawn(floats(), "");
    let _: Vec<i32> = drawn(lists(integers::<i32>()), "");
    let _: std::collections::HashSet<i32> = drawn(proptastic::sets(integers::<i32>()), "");
    let _: std::collections::HashMap<i32, String> =
        drawn(proptastic::maps(integers::<i32>(), strings()), "");
    let _: Option<i32> = drawn(proptastic::optionals(integers::<i32>()), "");
    let _: std::collections::BTreeSet<i32> = drawn(any(), "");
    let _: std::collections::BTreeMap<i32, i32> = drawn(any(), "");
    let mut by_type = BTreeSet::new();
    macro_rules! scalars {
        ($($scalar:ident),*) => {$(
            let _: $scalar = drawn(any::<$scalar>(), "");
            by_type.insert(stringify!($scalar).to_string());
        )*};
    }
    scalars!(
        i8, i16, i32, i64, i128, u8, u16, u32, u64, u128, isize, usize, f32, f64, char
    );
    let contract = contract();
    let native: BTreeSet<String> = array(&contract["scalars"]["rows"])
        .iter()
        .filter(|row| row[EDITION]["feature"].is_null())
        .map(|row| text(&row[EDITION]["type"]).to_string())
        .collect();
    assert_eq!(by_type, native);
}

/// Each of the contract's scalars behind a Rust feature the library declares is drawn by type
/// with that feature on, and nothing else is drawn behind one. A build without the feature, as a
/// plain `cargo test` is, skips the scalars it can't draw and says so; CI's builds with every
/// feature set `PROPTASTIC_TEST_FEATURES=required`, so there none is skipped.
#[test]
fn each_scalar_behind_a_feature_is_drawn_with_it() {
    let contract = contract();
    let declared = features();
    let behind: BTreeMap<String, String> = array(&contract["scalars"]["rows"])
        .iter()
        .filter(|row| declared.contains(text(&row[EDITION]["feature"])))
        .map(|row| {
            let feature = text(&row[EDITION]["feature"]).to_string();
            (text(&row[EDITION]["type"]).to_string(), feature)
        })
        .collect();
    let drawn = drawn_behind_features();
    let unknown: Vec<&String> = drawn.keys().filter(|s| !behind.contains_key(*s)).collect();
    assert!(
        unknown.is_empty(),
        "drawn behind a feature the contract's scalars don't give it: {unknown:?}"
    );
    let off: Vec<String> = behind
        .iter()
        .filter(|(scalar, _)| !drawn.contains_key(*scalar))
        .map(|(scalar, feature)| format!("{scalar} (`{feature}`)"))
        .collect();
    if off.is_empty() {
        return;
    }
    let required =
        std::env::var_os("PROPTASTIC_TEST_FEATURES").is_some_and(|value| value == "required");
    assert!(
        !required,
        "PROPTASTIC_TEST_FEATURES=required, and this build has no {}: run the tests with every \
         feature, `just test --all-features`",
        off.join(", ")
    );
    println!(
        "skipped, their features off in this build: {}",
        off.join(", ")
    );
}

/// The scalars this build draws by type behind a feature, each with its feature.
fn drawn_behind_features() -> BTreeMap<String, String> {
    let drawn: Vec<(&str, &str)> = vec![
        #[cfg(feature = "jiff")]
        {
            let _: jiff::civil::Date = drawn(any(), "");
            ("jiff::civil::Date", "jiff")
        },
        #[cfg(feature = "jiff")]
        {
            let _: jiff::civil::Time = drawn(any(), "");
            ("jiff::civil::Time", "jiff")
        },
        #[cfg(feature = "jiff")]
        {
            let _: jiff::civil::DateTime = drawn(any(), "");
            ("jiff::civil::DateTime", "jiff")
        },
        #[cfg(feature = "jiff")]
        {
            let _: jiff::Timestamp = drawn(any(), "");
            ("jiff::Timestamp", "jiff")
        },
        #[cfg(feature = "jiff")]
        {
            let _: jiff::SignedDuration = drawn(any(), "");
            ("jiff::SignedDuration", "jiff")
        },
        #[cfg(feature = "jiff")]
        {
            let _: jiff::tz::Offset = drawn(any(), "");
            ("jiff::tz::Offset", "jiff")
        },
        #[cfg(feature = "num-bigint")]
        {
            let _: num_bigint::BigInt = drawn(any(), "");
            ("num_bigint::BigInt", "num-bigint")
        },
        #[cfg(feature = "rust_decimal")]
        {
            let _: rust_decimal::Decimal = drawn(any(), "");
            ("rust_decimal::Decimal", "rust_decimal")
        },
    ];
    drawn
        .into_iter()
        .map(|(scalar, feature)| (scalar.to_string(), feature.to_string()))
        .collect()
}

/// The library's features, as its `Cargo.toml` declares them: those it has built so far.
fn features() -> BTreeSet<String> {
    let manifest = read(&crate_dir().join("Cargo.toml"));
    let section = manifest.split("\n[features]\n").nth(1).unwrap_or_default();
    let body = section.split("\n[").next().unwrap_or_default();
    body.lines()
        .filter_map(|line| line.split_once(" = "))
        .map(|(name, _)| name.trim().to_string())
        .collect()
}

fn schema_file(name: &str) -> PathBuf {
    crate_dir().join(format!("../proptastic-files/tests/schema/{name}-v1.json"))
}

fn schema(name: &str) -> Value {
    serde_json::from_str(&read(&schema_file(name))).unwrap()
}

/// The schemas the library's files are held to, the copies `proptastic-files` checks against,
/// are the contract's, by their hashes, and each says the format the contract names.
#[test]
fn each_schema_is_the_one_the_contract_pins() {
    let contract = contract();
    for name in ["events", "manifest"] {
        let copy = std::fs::read(schema_file(name)).unwrap();
        let sum = format!("{:x}", sha2::Sha256::digest(&copy));
        assert_eq!(contract["schemas"][name]["sha256"], sum, "{name}");
    }
    let events = &contract["schemas"]["events"]["id"];
    assert_eq!(&schema("events")["$defs"]["schema"]["const"], events);
    let manifest = &contract["schemas"]["manifest"]["id"];
    assert_eq!(
        &schema("manifest")["properties"]["schema"]["const"],
        manifest
    );
}

/// Each file a scenario's run wrote under `dir` is its schema's: its event, and the manifest,
/// which a failing example leaves no line in; whether there was a manifest.
fn valid_files(id: &str, dir: &Path) -> bool {
    let validator = |name: &str| jsonschema::validator_for(&schema(name)).unwrap();
    let errors = |name: &str, file: &Path| -> Vec<String> {
        let written: Value = serde_json::from_str(&read(file)).unwrap();
        let validator = validator(name);
        validator
            .iter_errors(&written)
            .map(|e| e.to_string())
            .collect()
    };
    let events: Vec<PathBuf> = std::fs::read_dir(dir.join("events"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(events.len(), 1, "{id}'s events");
    assert_eq!(errors("events", &events[0]), [""; 0], "{id}'s event");
    let manifest = dir.join("properties.json");
    let listed = manifest.is_file();
    if listed {
        assert_eq!(errors("manifest", &manifest), [""; 0], "{id}'s manifest");
    }
    listed
}

#[test]
fn the_masks_are_the_contracts() {
    let masks: Vec<String> = array(&contract()["conformance"]["masks"])
        .iter()
        .map(|mask| text(&mask["mask"]).to_string())
        .collect();
    assert_eq!(masks, conformance::MASKS);
}

#[test]
fn each_scenario_is_a_rust_property() {
    let ids: BTreeSet<String> = array(&contract()["conformance"]["scenarios"])
        .iter()
        .map(|scenario| text(&scenario["id"]).to_string())
        .collect();
    let ours: BTreeSet<String> = conformance::SCENARIOS
        .iter()
        .map(|(id, _)| (*id).to_string())
        .collect();
    assert_eq!(ours, ids);
}

/// The masks leave what every edition shares of a report, whatever the edition prints around it.
#[test]
fn the_masks_leave_what_every_edition_shares() {
    let report = "sort_keeps_size failed after 1,024 tries (seed 0x5eed)\n  \
                  shrunk counterexample: xs = [0, 0], limit = 3\n                 \
                  pin it: .example((vec![0_i32, 0_i32], 3_i32))\n              \
                  failed at: src/lib.rs:4\n                  \
                  rerun: PROPTASTIC_SEED=0x5eed cargo test\n                  \
                  saved: target/proptastic/events/e.json";
    assert_eq!(
        conformance::masked(report),
        [
            "<test> failed after <tries> (seed <seed>)",
            "  shrunk counterexample: [0, 0], 3",
            "                 pin it: <pin>",
        ]
    );
    assert_eq!(
        conformance::masked("one failed after 1 try (seed 0x1)"),
        ["<test> failed after <tries> (seed <seed>)"]
    );
}

/// The golden ids' choices draw what each golden says, through Rust's own domains.
#[test]
fn the_golden_choices_draw_what_they_say() {
    let contract = contract();
    let golden = |property: &str| {
        let found = array(&contract["counterexamples"]["ids"]["golden"])
            .iter()
            .find(|golden| golden["property"] == property)
            .unwrap();
        Source::replay(&Choices::parse(text(&found["choices"])).unwrap())
    };
    let mut negatives = golden("com.example.MathTest#subtractionUndoesAddition()");
    assert_eq!(negatives.draw(integers::<i32>()), -1);
    assert_eq!(negatives.draw(integers::<i32>()), i32::MIN);
    let mut name = golden("com.example.NameTest#namesRoundTrip()");
    assert_eq!(name.draw(strings()), "\u{e9}\n\"\u{1f600}");
    let mut sorted = golden("com.example.SortTest#sortKeepsSize()");
    assert_eq!(sorted.draw(lists(integers::<i32>())), [0, 0]);
}

/// The tests that start a process or wait on the clock: the end-to-end tier.
#[path = "contract/e2e.rs"]
mod e2e;
