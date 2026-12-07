//! The paths module: each profile draws its hostile names and only those, ordinary paths still come
//! up, its edges are paths its plain draws reach, a failure shrinks to the smallest name that still
//! fails, and the same choices draw what Java's edition draws (decision 120). Each name is
//! recognised here by rules written apart from the module's.

use std::collections::{BTreeSet, HashMap};
use std::sync::LazyLock;

use proptastic_files::escaping::escaped;
use regex::Regex;
use serde_json::Value;

use super::hazards::{COMPOSED, DECOMPOSED, DEVICES, Hazard, IGNORABLES, LONGEST};
use super::*;
use crate::domains::{Measure, replayed, sampled, shares_held};
use crate::settings::Settings;
use crate::{Choices, for_all};

mod goldens;

const PROFILES: [PathProfile; 3] = [
    PathProfile::Posix,
    PathProfile::Windows,
    PathProfile::Portable,
];

/// What a name is to a file system, by rules of the test's own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    DotDot,
    GitCase,
    GitIgnorable,
    GitShort,
    Device,
    Trailing,
    Normalization,
    Separators,
    Long,
}

/// A Windows device name, in capitals, compiled once: a test reads every name it draws with it.
fn device_name() -> &'static Regex {
    static DEVICE_NAME: LazyLock<Regex> =
        LazyLock::new(|| Regex::new("^(?:CON|PRN|AUX|NUL|COM[1-9]|LPT[1-9])$").unwrap());
    &DEVICE_NAME
}

/// `name` without its format characters: what HFS+ compares.
fn visible(name: &str) -> String {
    name.chars().filter(|each| !escaped(*each)).collect()
}

/// Whether `name`'s part before its first dot is a device name, in any case.
fn is_device(name: &str) -> bool {
    let base = name.split('.').next().unwrap_or_default();
    device_name().is_match(&base.to_uppercase())
}

/// Whether `name` has an accented letter, composed or with a combining mark.
fn accented(name: &str) -> bool {
    let combining = |each: char| ('\u{300}'..='\u{36F}').contains(&each);
    name.chars()
        .any(|each| combining(each) || (each.is_alphabetic() && !each.is_ascii()))
}

/// The kinds of hostile name `name` is, `other` being the separator its path isn't joined with.
fn kinds_of_name(name: &str, other: &str) -> BTreeSet<Kind> {
    let visible = visible(name);
    let held = [
        (Kind::DotDot, name == ".."),
        (
            Kind::GitCase,
            name.eq_ignore_ascii_case(".git") && name != ".git",
        ),
        (
            Kind::GitIgnorable,
            visible != name && visible.eq_ignore_ascii_case(".git"),
        ),
        (Kind::GitShort, name.eq_ignore_ascii_case("git~1")),
        (Kind::Device, is_device(name)),
        (
            Kind::Trailing,
            name != ".." && (name.ends_with('.') || name.ends_with(' ')),
        ),
        (Kind::Normalization, accented(name)),
        (Kind::Separators, name.contains(other)),
        (Kind::Long, name.chars().count() > 255),
    ];
    held.into_iter()
        .filter(|(_, holds)| *holds)
        .map(|(kind, _)| kind)
        .collect()
}

/// The kinds of hostile name `path`'s names are, under `profile`.
fn kinds(path: &str, profile: PathProfile) -> BTreeSet<Kind> {
    let (separator, other) = separators(profile);
    path.split(separator)
        .flat_map(|name| kinds_of_name(name, other))
        .collect()
}

/// The separator `profile` joins with, and the other.
fn separators(profile: PathProfile) -> (&'static str, &'static str) {
    match profile {
        PathProfile::Windows => ("\\", "/"),
        PathProfile::Posix | PathProfile::Portable => ("/", "\\"),
    }
}

/// 2000 paths `profile` draws at random.
fn drawn(profile: PathProfile) -> Vec<String> {
    sampled(paths_under(profile), 0x5eed, 2_000)
}

/// Whether `profile`'s plain draw reaches `path`: its choices for it draw it again.
fn reaches(profile: PathProfile, path: &str) -> bool {
    let domain = paths_under(profile);
    let Some(plain) = domain.plain_choices(&path.to_string()) else {
        return false;
    };
    replayed(domain, &text_of(&plain)).0 == path
}

/// `choices` as choices' text, `0 3 1`.
fn text_of(choices: &[u64]) -> String {
    let texts: Vec<String> = choices.iter().map(u64::to_string).collect();
    texts.join(" ")
}

/// The counterexample and pin lines of a property over `profile`'s paths that fails where `holds`
/// doesn't, each without its label.
fn failure(profile: PathProfile, id: &str, holds: fn(&str) -> bool) -> (String, String) {
    let dir = std::env::temp_dir().join(format!("proptastic-paths-{}-{id}", std::process::id()));
    let variables = HashMap::from([
        ("PROPTASTIC_DIR", dir.display().to_string()),
        ("PROPTASTIC_CORPUS", "off".to_string()),
        ("PROPTASTIC_REPLAY", "false".to_string()),
        ("PROPTASTIC_SEED", "0x5eed".to_string()),
    ]);
    let settings = Settings::read(&|name| variables.get(name).cloned());
    let ended = for_all(paths_under(profile))
        .id(id)
        .run(settings, |path: String| assert!(holds(&path), "{path:?}"));
    let _ = std::fs::remove_dir_all(dir);
    let message = ended.unwrap_err();
    let line = |label: &str| {
        let found = message.lines().find_map(|line| line.split_once(label));
        found.unwrap().1.trim().to_string()
    };
    (line("counterexample:"), line("pin it:"))
}

#[test]
fn posix_draws_case_ignorables_normalization_backslashes_and_long_names() {
    use Kind::*;
    let drawn = drawn(PathProfile::Posix);
    let kinds: BTreeSet<Kind> = drawn
        .iter()
        .flat_map(|path| kinds(path, PathProfile::Posix))
        .collect();
    let wanted = [
        DotDot,
        GitCase,
        GitIgnorable,
        Normalization,
        Separators,
        Long,
    ];
    assert_eq!(kinds, BTreeSet::from(wanted));
}

#[test]
fn windows_draws_short_names_devices_and_trailing_dots_but_no_ignorables() {
    use Kind::*;
    let drawn = drawn(PathProfile::Windows);
    let kinds: BTreeSet<Kind> = drawn
        .iter()
        .flat_map(|path| kinds(path, PathProfile::Windows))
        .collect();
    let wanted = [
        DotDot,
        GitCase,
        GitShort,
        Device,
        Trailing,
        Normalization,
        Separators,
        Long,
    ];
    assert_eq!(kinds, BTreeSet::from(wanted));
}

#[test]
fn portable_draws_every_hostile_name_and_is_what_paths_draws() {
    use Kind::*;
    let drawn = drawn(PathProfile::Portable);
    let kinds: BTreeSet<Kind> = drawn
        .iter()
        .flat_map(|path| kinds(path, PathProfile::Portable))
        .collect();
    let every = [
        DotDot,
        GitCase,
        GitIgnorable,
        GitShort,
        Device,
        Trailing,
        Normalization,
        Separators,
        Long,
    ];
    assert_eq!(kinds, BTreeSet::from(every));
    assert_eq!(sampled(paths(), 0x5eed, 2_000), drawn);
}

#[test]
fn ordinary_paths_still_come_up_with_up_to_five_names() {
    for profile in PROFILES {
        let drawn = drawn(profile);
        let ordinary = drawn.iter().filter(|path| kinds(path, profile).is_empty());
        assert!(ordinary.count() > drawn.len() / 2, "{profile:?}");
        let (separator, _) = separators(profile);
        let names = |path: &&String| path.split(separator).count();
        assert!(drawn.iter().all(|path| names(&path) <= 5), "{profile:?}");
        assert!(drawn.iter().any(|path| names(&path) == 5), "{profile:?}");
    }
}

#[test]
fn each_edge_is_drawn_and_is_a_path_the_plain_draw_reaches() {
    for profile in PROFILES {
        let edges = Rules::of(profile).edges;
        let drawn = drawn(profile);
        for edge in edges {
            assert!(reaches(profile, edge), "{profile:?}: {edge:?}");
            assert!(
                drawn.iter().any(|path| path == edge),
                "{profile:?}: {edge:?}"
            );
        }
    }
}

#[test]
fn an_edge_says_the_choices_its_plain_draw_draws_it_from() {
    let mut source = crate::Source::replay(&Choices::parse("1 7").unwrap());
    assert_eq!(source.draw(paths()), "aux.txt");
    let plain = source.drawn().plain.unwrap();
    let values: Vec<u64> = plain.iter().map(|choice| choice.value).collect();
    assert_eq!(text_of(&values), "0 0 0 1 4 2 1 1 19 1 23 1 19 0");
}

#[test]
fn the_plain_draw_reaches_each_path_drawn() {
    for profile in PROFILES {
        for path in drawn(profile) {
            assert!(reaches(profile, &path), "{profile:?}: {path:?}");
        }
    }
}

#[test]
fn the_plain_draw_says_nothing_of_a_path_it_can_t_draw() {
    let long = "a".repeat(301);
    let unreachable = [
        "",
        "a/a/a/a/a/a",
        "A",
        ".git",
        "Con",
        "a.text",
        &long,
        "a\\a\\a",
        ".g\u{200C}\u{200C}it",
        "gi~1",
        "a.  . ",
    ];
    let portable = paths();
    for path in unreachable {
        let plain = portable.plain_choices(&path.to_string());
        assert_eq!(plain, None, "{path:?}");
    }
    for path in ["CON", "git~1", "a."] {
        assert!(!reaches(PathProfile::Posix, path), "{path:?}");
    }
    assert!(reaches(PathProfile::Posix, &"a".repeat(256)));
    assert!(reaches(PathProfile::Posix, &"a".repeat(300)));
}

#[test]
fn the_same_choices_draw_what_java_s_edition_draws() {
    let drawn = [
        (PathProfile::Posix, goldens::POSIX_DRAWS),
        (PathProfile::Windows, goldens::WINDOWS_DRAWS),
        (PathProfile::Portable, goldens::PORTABLE_DRAWS),
    ];
    for (profile, goldens) in drawn {
        for (choices, wanted) in goldens {
            let path = replayed(paths_under(profile), choices).0;
            assert_eq!(path, *wanted, "{profile:?}: {choices}");
        }
    }
}

#[test]
fn the_plain_choices_are_java_s() {
    let plain = [
        (PathProfile::Posix, goldens::POSIX_PLAIN),
        (PathProfile::Windows, goldens::WINDOWS_PLAIN),
        (PathProfile::Portable, goldens::PORTABLE_PLAIN),
    ];
    for (profile, goldens) in plain {
        for (path, wanted) in goldens {
            let said = paths_under(profile).plain_choices(&(*path).to_string());
            let said = said.map(|choices| text_of(&choices));
            assert_eq!(said.as_deref(), *wanted, "{profile:?}: {path:?}");
        }
    }
}

#[test]
fn a_path_shrinks_toward_a() {
    for profile in PROFILES {
        let id = format!("any_{profile:?}_path_fails").to_lowercase();
        let (counterexample, pin) = failure(profile, &id, |_| false);
        assert_eq!(counterexample, "\"a\"", "{profile:?}");
        assert_eq!(pin, ".example(\"a\".to_string())", "{profile:?}");
    }
}

/// A guard that knows the device names but not that an extension leaves each a device.
fn refuses_devices(path: &str) -> bool {
    let devices = device_name();
    path.split('/')
        .any(|name| devices.is_match(&name.to_uppercase()))
}

#[test]
fn a_device_with_an_extension_shrinks_to_the_first_device_and_the_shortest_extension() {
    let holds = |path: &str| {
        refuses_devices(path) || !kinds(path, PathProfile::Portable).contains(&Kind::Device)
    };
    let (counterexample, _) = failure(PathProfile::Portable, "devices", holds);
    assert_eq!(counterexample, "\"CON.a\"");
}

#[test]
fn dot_git_in_another_case_shrinks_to_one_capital() {
    let holds = |path: &str| !kinds(path, PathProfile::Windows).contains(&Kind::GitCase);
    let (counterexample, _) = failure(PathProfile::Windows, "git_case", holds);
    assert_eq!(counterexample, "\".Git\"");
}

#[test]
fn an_ignorable_code_point_is_escaped_in_the_pin_line() {
    let holds = |path: &str| !kinds(path, PathProfile::Posix).contains(&Kind::GitIgnorable);
    let (counterexample, pin) = failure(PathProfile::Posix, "git_ignorable", holds);
    assert_eq!(counterexample, "\"\\u{200c}.git\"");
    assert_eq!(pin, ".example(\"\\u{200c}.git\".to_string())");
}

/// The domains catalogue's shares for `paths()`, as Java's edition measures them over 40,000 draws
/// from `0x5eed` (its `docs/src/data/drawing.json`): `..` 6.7%, a `.git` in disguise 17.8%, a
/// device 7.1%, another hostile name 12.5%, ordinary names only 55.9%, each path counted by the
/// first that holds; and 1.7 names a path.
#[test]
fn the_shares_are_the_catalogue_s() {
    let drawn = sampled(paths(), 0x5eed, 40_000);
    let names = |path: &String| -> Vec<String> { path.split('/').map(str::to_string).collect() };
    let dot_dot = |path: &String| names(path).iter().any(|name| name == "..");
    let disguised = |path: &String| names(path).iter().any(|name| disguised_git(name));
    let device = |path: &String| names(path).iter().any(|name| is_device(name));
    let other = |path: &String| names(path).iter().any(|name| other_hostile(name));
    let any = |_: &String| true;
    let measures: [Measure<'_, String>; 5] = [
        (&dot_dot, 6.7),
        (&disguised, 17.8),
        (&device, 7.1),
        (&other, 12.5),
        (&any, 55.9),
    ];
    shares_held(&drawn, &measures);
    let average = drawn.iter().map(|path| names(path).len()).sum::<usize>() as f64 / 40_000.0;
    assert!((average - 1.7).abs() < 0.05, "{average}");
}

/// The catalogue's `.git` in disguise: `.Git`, `git~1`, `.git.` or an ignorable code point.
fn disguised_git(name: &str) -> bool {
    let trimmed = name.trim_end_matches(|each: char| escaped(each) || each == '.' || each == ' ');
    let visible = visible(trimmed);
    name != ".git" && (visible.eq_ignore_ascii_case(".git") || name.eq_ignore_ascii_case("git~1"))
}

/// The catalogue's other hostile names: trailing dots, an accent, a `\`, past 255 characters.
fn other_hostile(name: &str) -> bool {
    name.ends_with('.')
        || name.ends_with(' ')
        || !name.is_ascii()
        || name.contains('\\')
        || name.chars().count() > 255
}

/// The contract's `paths` section.
fn contract() -> Value {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contract/v1.json");
    let contract: Value = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    contract["paths"].clone()
}

/// `value`'s texts.
fn texts(value: &Value) -> Vec<String> {
    let each = value.as_array().unwrap().iter();
    each.map(|text| text.as_str().unwrap().to_string())
        .collect()
}

/// `text`, hex code points between spaces, `0065 0301`, as the string they make.
fn from_hex(text: &str) -> String {
    let point = |hex: &str| char::from_u32(u32::from_str_radix(hex, 16).unwrap()).unwrap();
    text.split(' ').map(point).collect()
}

#[test]
fn each_profile_s_rules_are_the_contract_s() {
    let contract = contract();
    assert_eq!(contract["longest"], LONGEST);
    assert_eq!(texts(&contract["devices"]), DEVICES);
    let ignorables: String = IGNORABLES.iter().collect();
    assert_eq!(
        from_hex(&texts(&contract["ignorables"]).join(" ")),
        ignorables
    );
    for (at, letter) in contract["letters"].as_array().unwrap().iter().enumerate() {
        assert_eq!(from_hex(letter["nfc"].as_str().unwrap()), COMPOSED[at]);
        assert_eq!(from_hex(letter["nfd"].as_str().unwrap()), DECOMPOSED[at]);
    }
    assert_eq!(
        contract["letters"].as_array().unwrap().len(),
        COMPOSED.len()
    );
    let profiles = contract["profiles"].as_object().unwrap();
    assert_eq!(profiles.len(), PROFILES.len());
    for profile in PROFILES {
        let rules = Rules::of(profile);
        let said = &profiles[&format!("{profile:?}").to_lowercase()];
        assert_eq!(said["separator"], rules.separator, "{profile:?}");
        assert_eq!(said["other"], rules.other, "{profile:?}");
        let hazards: Vec<&str> = rules.hazards.iter().map(|hazard| hazard.word()).collect();
        assert_eq!(texts(&said["hazards"]), hazards, "{profile:?}");
        assert_eq!(texts(&said["edges"]), rules.edges, "{profile:?}");
    }
}

#[test]
fn each_ignorable_is_a_format_character_and_each_letter_one_code_point_or_two() {
    assert!(IGNORABLES.iter().all(|point| escaped(*point)));
    for (composed, decomposed) in COMPOSED.iter().zip(DECOMPOSED) {
        assert_eq!(composed.chars().count(), 1);
        let mut parts = decomposed.chars();
        assert!(parts.next().unwrap().is_ascii_lowercase());
        assert!(parts.all(|mark| ('\u{300}'..='\u{36F}').contains(&mark)));
    }
}

#[test]
fn every_hazard_has_its_word() {
    let words: BTreeSet<&str> = Rules::of(PathProfile::Portable)
        .hazards
        .iter()
        .map(|hazard| hazard.word())
        .collect();
    assert_eq!(words.len(), 9);
    assert!(
        Rules::of(PathProfile::Portable)
            .hazards
            .contains(&Hazard::Long)
    );
}

/// The spans a path drawn from `text`'s choices records, then bytes drawn after it in the same
/// draw, as their text.
fn spans_with_bytes_after(text: &str) -> String {
    let choices = Choices::parse(text).unwrap();
    let mut source = crate::Source::spanned(choices.choices());
    let path_then_bytes = crate::domain(|source| {
        let path = source.draw(paths());
        (path, source.draw(crate::lists(crate::integers::<u8>())))
    });
    source.draw_in(crate::spans::Label::Draw, &path_then_bytes);
    source.drawn().spans.text()
}

#[test]
fn a_path_s_names_are_a_list_that_ends_with_its_last_name() {
    // `a/b`, then bytes: its list ends at the flag that ends it, beside the bytes', not around it.
    assert_eq!(
        spans_with_bytes_after("0 0 0 0 0 1 1 0 0 0 0 1 7 0"),
        "draw[0,14){list[1,11){element[1,5) element[5,10)} list[11,14){element[11,13)}}"
    );
}

#[test]
fn a_name_that_almost_holds_a_hazard_is_no_hostile_name() {
    let unreachable = [
        "A\u{E9}".to_string(),
        "abcdefghie\u{301}".to_string(),
        format!("{}A", "a".repeat(255)),
        format!("{}\u{E9}", "a".repeat(255)),
    ];
    for path in unreachable {
        assert_eq!(paths().plain_choices(&path), None, "{path:?}");
    }
}
