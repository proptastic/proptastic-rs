//! The manifest, `properties.json` in proptastic's directory, `proptastic.manifest/v1`: every
//! property a run has started since the directory was made, the newest run of each, in order of
//! `id` (decision 29). No host can tell a property from a plain test, so this is how the CLI knows
//! which tests are properties, and where each `forAll` is (`at`).
//!
//! The Rust library records each property as it starts with [`record`]: one property a line, in
//! order of `id`, each replacing the line its `id` had. Processes running at once, as nextest runs
//! them, and libtest's threads, take turns under a lock on `properties.lock` beside it.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};

use crate::Error;

/// The manifest's file name, in proptastic's directory.
pub const FILE: &str = "properties.json";

/// The lock writers take turns under, in proptastic's directory.
pub const LOCK: &str = "properties.lock";

/// The format and its major version.
pub const SCHEMA: &str = "proptastic.manifest/v1";

/// The manifest: which edition wrote it, and its properties in order of `id`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    /// The format and its major version, [`SCHEMA`].
    pub schema: String,
    /// The edition whose library wrote the manifest.
    pub edition: Edition,
    /// Every property a run has started, the newest run of each, in order of `id`.
    pub properties: Vec<Property>,
}

/// One property, as its newest run recorded it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Property {
    /// Its exact id in its host's form: Java `com.example.SortTest#sortKeepsSize()`.
    pub id: String,
    /// The test's class, module or file, as the host names it.
    pub class: String,
    /// The test's name, as a failure's header prints it, before any display name ([`display_names`]).
    pub method: String,
    /// The name the random stream is keyed on.
    pub signature: String,
    /// The key of its corpus: `id.` and its `.id`, or its class and signature.
    pub key: String,
    /// The domains' shape, whose fingerprint marks corpus entries stale.
    pub domains: String,
    /// This run's seed, `0x` and hex digits.
    pub seed: String,
    /// Where this run's seed came from.
    pub seeded: Seeded,
    /// The tries the run allows.
    pub tries: u64,
    /// The time budget, as said (`2s`).
    pub budget: Option<String>,
    /// The profile the run spent its tries under, as `PROPTASTIC_PROFILE` set it.
    pub profile: Profile,
    /// Where its `forAll` is called; `None` where the edition can't tell.
    pub at: Option<At>,
    /// The host's task that ran it, as the CLI runs it again (decision 75): a Gradle test task's
    /// name, `test` or `docsTest`; Maven's `test` under Surefire, `verify` under Failsafe. `None`
    /// where the edition can't tell, or in a manifest written before the library said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<String>,
}

/// Which edition wrote a file.
///
/// The family gains editions, and a reader of the files reads each new one's too, so a `match` on
/// this needs an arm for those to come.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum Edition {
    /// The Java edition, `io.proptastic:proptastic`.
    Java,
    /// The Rust edition, the `proptastic` crate.
    Rust,
    /// The Swift edition, the `proptastic-swift` package.
    Swift,
    /// The C# edition, the `Proptastic` NuGet package.
    Csharp,
}

/// Where a property's seed came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Seeded {
    /// The chain's `.seed`.
    Chain,
    /// `PROPTASTIC_SEED`.
    Setting,
    /// Drawn at random.
    Random,
}

/// The profile a property ran under.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Profile {
    /// A run on a person's machine, the default: quick enough to run with every change.
    Local,
    /// A run for a pull request, which spends more tries.
    Pr,
    /// A nightly run, which spends the most.
    Nightly,
}

/// A place in a test's source: the file as the edition's `identity` binding gives it, Java
/// `com/example/SortTest.java` under its source root, and the line.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct At {
    /// The file, as the edition's `identity` binding gives it.
    pub path: String,
    /// The line, counted from 1.
    pub line: u32,
}

impl Manifest {
    /// The property whose exact id is `id`.
    pub fn property(&self, id: &str) -> Option<&Property> {
        self.properties.iter().find(|property| property.id == id)
    }
}

/// The manifest in proptastic's directory `dir`, `None` when there's none yet: before the first
/// run, or when the run wrote no events.
///
/// # Errors
///
/// When a file there can't be read, or isn't one this reads, naming the file and what's wrong.
pub fn read(dir: &Path) -> Result<Option<Manifest>, Error> {
    let file = dir.join(FILE);
    let Some(text) = crate::read_if_there(&file)? else {
        return Ok(None);
    };
    parse(&text)
        .map(Some)
        .map_err(|problem| Error::new(&file, problem))
}

/// Records `property` in the manifest in proptastic's directory `dir`, written by `edition`: in its
/// place in order of `id`, over the line its `id` had, the rest kept as they were. A manifest that
/// can't be read as one is written afresh. Writers take turns under [`LOCK`].
///
/// # Errors
///
/// When the manifest or its lock can't be written, naming the file and what's wrong.
pub fn record(dir: &Path, edition: Edition, property: &Property) -> Result<(), Error> {
    record_taking(dir, edition, property, crate::lock::Lock::take)
}

/// [`record`], its turn taken by `take`.
fn record_taking(
    dir: &Path,
    edition: Edition,
    property: &Property,
    take: impl Fn(&Path) -> Result<crate::lock::Lock, Error>,
) -> Result<(), Error> {
    crate::folder::create_dir_all(dir).map_err(|error| Error::new(dir, error.to_string()))?;
    // This process's threads queue here, where a wait ends as soon as the turn does, before they
    // take their turn among the processes.
    let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
    let _turn = take(&dir.join(LOCK))?;
    let file = dir.join(FILE);
    let found = crate::read_if_there(&file)?.unwrap_or_default();
    let mut lines = Lines::known(last.take(), &found);
    lines.put(property);
    let text = lines.text(edition);
    crate::replace(&file, &text)?;
    *last = Some(Written { text, lines });
    Ok(())
}

/// What [`record`] last wrote in this process. A suite's properties each record themselves, so
/// reading the manifest as JSON for each one costs more with every property the suite has: while
/// the file still says what was written last, its lines are known without reading them.
static LAST: Mutex<Option<Written>> = Mutex::new(None);

/// A manifest's text as it was written, and its lines.
struct Written {
    text: String,
    lines: Lines,
}

/// A manifest's properties in order of `id`, each its `id` and its line.
struct Lines(Vec<(String, String)>);

impl Lines {
    /// The lines of the manifest `found`: those written `last`, while it's what `found` still says,
    /// else read from it.
    fn known(last: Option<Written>, found: &str) -> Self {
        match last {
            Some(last) if last.text == found => last.lines,
            _ => Self::of(found),
        }
    }

    /// The properties of the manifest `text`, the later of two with one `id`; none when it can't be
    /// read as one.
    fn of(text: &str) -> Self {
        let mut lines = Self(Vec::new());
        for property in parse(text).iter().flat_map(|found| &found.properties) {
            lines.put(property);
        }
        lines
    }

    /// Puts `property`'s line in its place, over any its `id` had.
    fn put(&mut self, property: &Property) {
        let from = self.0.partition_point(|(id, _)| *id < property.id);
        let to = self.0.partition_point(|(id, _)| *id <= property.id);
        let line = (property.id.clone(), json(property));
        self.0.splice(from..to, [line]);
    }

    fn text(&self, edition: Edition) -> String {
        let lines: Vec<&str> = self.0.iter().map(|(_, line)| line.as_str()).collect();
        written(SCHEMA, edition, &lines)
    }
}

/// A manifest's text as the libraries write it: the schema and the edition, then each property on
/// a line of its own, its fields in the contract's order.
pub fn text(manifest: &Manifest) -> String {
    let lines: Vec<String> = manifest.properties.iter().map(json).collect();
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    written(&manifest.schema, manifest.edition, &lines)
}

/// A manifest's text from its properties' `lines`.
fn written(schema: &str, edition: Edition, lines: &[&str]) -> String {
    format!(
        "{{\"schema\":{},\"edition\":{},\"properties\":[\n{}\n]}}\n",
        json(&schema),
        json(&edition),
        lines.join(",\n")
    )
}

/// `value` as JSON. serde_json fails only on a map whose keys aren't text, and nothing written here
/// is a map.
fn json<T: Serialize>(value: &T) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

/// A manifest's text.
///
/// # Errors
///
/// When `text` isn't a manifest this reads, saying why.
pub fn parse(text: &str) -> Result<Manifest, String> {
    let manifest: Manifest = serde_json::from_str(text)
        .map_err(|error| format!("isn't a manifest proptastic can read: {error}"))?;
    if manifest.schema != SCHEMA {
        return Err(format!(
            "is a {} manifest, and this proptastic reads {SCHEMA}",
            manifest.schema
        ));
    }
    Ok(manifest)
}

/// The names the tests' frameworks show for a manifest's properties (decision 180), each by its
/// property's exact id: JUnit's `@DisplayName`, a TestNG `@Test`'s `description`, Swift Testing's
/// `@Test("…")`. A property whose code gives none isn't in it, nor is any in a manifest written
/// before decision 180, and libtest gives none. Read apart from [`Property`], which a user of this
/// crate may build whole, so it keeps the fields it had at 1.1.0.
pub type DisplayNames = BTreeMap<String, String>;

/// The [`DisplayNames`] of the manifest in proptastic's directory `dir`; none when there's no
/// manifest yet.
///
/// # Errors
///
/// When a file there can't be read, or isn't one this reads, naming the file and what's wrong.
pub fn read_display_names(dir: &Path) -> Result<DisplayNames, Error> {
    let file = dir.join(FILE);
    let Some(text) = crate::read_if_there(&file)? else {
        return Ok(DisplayNames::new());
    };
    display_names(&text).map_err(|problem| Error::new(&file, problem))
}

/// The [`DisplayNames`] of a manifest's text, which must be one [`parse`] reads.
///
/// # Errors
///
/// When `text` isn't a manifest this reads, saying why.
pub fn display_names(text: &str) -> Result<DisplayNames, String> {
    /// A manifest's properties, only as far as their display names.
    #[derive(Deserialize)]
    struct Named {
        properties: Vec<NamedProperty>,
    }

    #[derive(Deserialize)]
    struct NamedProperty {
        id: String,
        #[serde(default, rename = "displayName")]
        display_name: Option<String>,
    }

    parse(text)?;
    let named: Named = serde_json::from_str(text)
        .map_err(|error| format!("isn't a manifest proptastic can read: {error}"))?;
    Ok(named
        .properties
        .into_iter()
        .filter_map(|property| Some((property.id, property.display_name?)))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    const ONE: &str = r#"{"schema":"proptastic.manifest/v1","edition":"rust","properties":[
{"id":"sort::keeps_size","class":"sort","method":"keeps_size","signature":"keeps_size","key":"id.size","domains":"vecs(u8)","seed":"0x1","seeded":"chain","tries":0,"budget":"2s","profile":"nightly","at":null,"later":true}
]}"#;

    #[test]
    fn a_manifest_is_read_with_its_properties() {
        let manifest = parse(ONE).unwrap();
        assert_eq!(manifest.edition, Edition::Rust);
        let property = manifest.property("sort::keeps_size").unwrap();
        assert_eq!(property.seeded, Seeded::Chain);
        assert_eq!(property.profile, Profile::Nightly);
        assert_eq!(property.budget.as_deref(), Some("2s"));
        assert_eq!(property.at, None);
        assert!(manifest.property("sort::other").is_none());
    }

    #[test]
    fn another_major_version_or_a_broken_file_is_said() {
        let later = ONE.replace("manifest/v1", "manifest/v2");
        assert_eq!(
            parse(&later).unwrap_err(),
            "is a proptastic.manifest/v2 manifest, and this proptastic reads proptastic.manifest/v1"
        );
        assert!(
            parse("{")
                .unwrap_err()
                .starts_with("isn't a manifest proptastic can read: ")
        );
        assert!(parse(&ONE.replace("\"chain\"", "\"guessed\"")).is_err());
    }

    fn property(id: &str) -> Property {
        let mut property = parse(ONE).unwrap().properties.remove(0);
        property.id = id.to_string();
        property
    }

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "proptastic-recording-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn a_manifest_is_written_a_property_a_line_as_it_is_read() {
        let manifest = Manifest {
            schema: SCHEMA.into(),
            edition: Edition::Rust,
            properties: vec![property("a::b"), property("a::c")],
        };
        let text = text(&manifest);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(
            lines[0],
            r#"{"schema":"proptastic.manifest/v1","edition":"rust","properties":["#
        );
        assert!(lines[1].starts_with(r#"{"id":"a::b","class":"sort","method":"#));
        assert!(lines[1].ends_with(r#""at":null},"#), "{}", lines[1]);
        assert!(lines[2].ends_with("null}"), "{}", lines[2]);
        assert_eq!(lines[3..], ["]}"]);
        assert!(text.ends_with("]}\n"));
        assert_eq!(parse(&text).unwrap(), manifest);
    }

    #[test]
    fn recording_a_property_puts_it_in_order_over_its_line() {
        let dir = scratch("order");
        record(&dir, Edition::Rust, &property("b")).unwrap();
        record(&dir, Edition::Rust, &property("a")).unwrap();
        assert_eq!(read_ids(&dir), ["a", "b"]);
        let mut again = property("b");
        again.seed = "0x2".into();
        record(&dir, Edition::Rust, &again).unwrap();
        let read = read(&dir).unwrap().unwrap();
        let ids: Vec<&str> = read.properties.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, ["a", "b"]);
        assert_eq!(read.property("b").unwrap().seed, "0x2");
        assert!(!dir.join(LOCK).exists());
        std::fs::write(dir.join(FILE), "not a manifest").unwrap();
        record(&dir, Edition::Rust, &property("c")).unwrap();
        assert_eq!(read_ids(&dir), ["c"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    fn read_ids(dir: &Path) -> Vec<String> {
        let manifest = read(dir).unwrap().unwrap();
        manifest.properties.into_iter().map(|p| p.id).collect()
    }

    #[test]
    fn what_was_written_last_is_read_only_where_the_file_says_otherwise() {
        let kept = Lines(vec![("kept".to_owned(), "a line".to_owned())]);
        let last = || {
            Some(Written {
                text: "as written".to_owned(),
                lines: Lines(kept.0.clone()),
            })
        };
        assert_eq!(Lines::known(last(), "as written").0, kept.0);
        assert!(Lines::known(last(), "changed since").0.is_empty());
        assert!(Lines::known(None, "as written").0.is_empty());
    }

    /// Another process's property, recorded between two of this one's, is kept.
    #[test]
    fn a_property_another_process_records_between_two_is_kept() {
        let dir = scratch("between");
        record(&dir, Edition::Rust, &property("b")).unwrap();
        let file = dir.join(FILE);
        let theirs = std::fs::read_to_string(&file)
            .unwrap()
            .replace("\"id\":\"b\"", "\"id\":\"c\"");
        std::fs::write(&file, theirs).unwrap();
        record(&dir, Edition::Rust, &property("a")).unwrap();
        assert_eq!(read_ids(&dir), ["a", "c"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Records five properties of `thread`'s own.
    fn record_five(dir: &Path, thread: usize) {
        for each in 0..5 {
            let id = format!("t{thread}::p{each}");
            record(dir, Edition::Rust, &property(&id)).unwrap();
        }
    }

    #[test]
    fn threads_recording_at_once_each_keep_their_line() {
        let dir = scratch("threads");
        let threads: Vec<_> = (0..8)
            .map(|thread| {
                let dir = dir.clone();
                std::thread::spawn(move || record_five(&dir, thread))
            })
            .collect();
        for thread in threads {
            thread.join().unwrap();
        }
        assert_eq!(read_ids(&dir).len(), 40);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_manifest_out_of_order_is_written_in_order_the_later_of_two_kept() {
        let dir = scratch("unordered");
        std::fs::create_dir_all(&dir).unwrap();
        let mut later = property("c");
        later.tries += 1;
        let lines = [property("c"), property("a"), later.clone()];
        let lines: Vec<String> = lines.iter().map(json).collect();
        let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
        std::fs::write(dir.join(FILE), written(SCHEMA, Edition::Rust, &lines)).unwrap();
        record(&dir, Edition::Rust, &property("b")).unwrap();
        let kept = read(&dir).unwrap().unwrap().properties;
        assert_eq!(kept, [property("a"), property("b"), later]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_manifest_that_can_t_be_read_as_text_is_an_error_and_left() {
        let dir = scratch("not-text");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join(FILE);
        std::fs::write(&file, [0xff]).unwrap();
        assert!(record(&dir, Edition::Rust, &property("a")).is_err());
        assert_eq!(std::fs::read(&file).unwrap(), [0xff]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_manifest_that_can_t_be_written_is_an_error() {
        let dir = scratch("unwritten");
        std::fs::write(&dir, "a file where the directory should be").unwrap();
        assert_eq!(
            record(&dir, Edition::Rust, &property("a"))
                .unwrap_err()
                .file,
            dir
        );
        std::fs::remove_file(&dir).unwrap();
        std::fs::create_dir_all(dir.join(FILE)).unwrap();
        assert_eq!(
            record(&dir, Edition::Rust, &property("a"))
                .unwrap_err()
                .file,
            dir.join(FILE)
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn no_manifest_is_none_and_a_broken_one_names_its_file() {
        let dir = std::env::temp_dir().join(format!("proptastic-manifest-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(read(&dir).unwrap(), None);
        std::fs::write(dir.join(FILE), "[]").unwrap();
        let error = read(&dir).unwrap_err();
        assert_eq!(error.file, dir.join(FILE));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn display_names_are_read_by_id_where_the_code_gives_one() {
        let named = ONE.replace(
            r#""later":true}"#,
            r#""displayName":"sorting keeps \"size\""},
{"id":"sort::plain","class":"sort","method":"plain","signature":"plain","key":"id.plain","domains":"","seed":"0x1","seeded":"random","tries":1,"budget":null,"profile":"local","at":null}"#,
        );
        let names = display_names(&named).unwrap();
        assert_eq!(
            names,
            DisplayNames::from([("sort::keeps_size".into(), "sorting keeps \"size\"".into())])
        );
        assert_eq!(display_names(ONE).unwrap(), DisplayNames::new());
        assert!(display_names(&ONE.replace("manifest/v1", "manifest/v2")).is_err());
        assert!(
            display_names(&named.replace(r#""displayName":"#, r#""displayName":1,"x":"#)).is_err()
        );
        let dir = scratch("display-names");
        assert_eq!(read_display_names(&dir).unwrap(), DisplayNames::new());
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(FILE), &named).unwrap();
        assert_eq!(read_display_names(&dir).unwrap(), names);
        std::fs::write(dir.join(FILE), "[]").unwrap();
        assert_eq!(read_display_names(&dir).unwrap_err().file, dir.join(FILE));
        std::fs::remove_file(dir.join(FILE)).unwrap();
        std::fs::create_dir(dir.join(FILE)).unwrap();
        assert_eq!(read_display_names(&dir).unwrap_err().file, dir.join(FILE));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The tests that start a process or wait on the clock: the end-to-end tier.
    mod e2e;
}
