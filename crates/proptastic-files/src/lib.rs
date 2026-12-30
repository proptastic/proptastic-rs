//! The files proptastic's libraries leave, read for the CLI and written for the Rust library. A run
//! of a project's properties leaves them, and the CLI drives the host build and reads them, so it
//! never has to parse a test runner's output:
//!
//! - the manifest, `properties.json`, which properties there are and where ([`manifest`]);
//! - the events, `events/<name>.json`, each property's last outcome ([`events`]);
//! - the counterexamples, `counterexamples/<name>.txt`, what a run saved to replay
//!   ([`counterexamples`]), each with its id ([`id`]);
//! - the corpus, `.proptastic/corpus/<name>/`, inputs worth trying first ([`corpus`]);
//! - the proposals, `.proptastic/proposals.yaml`, examples waiting for a person ([`proposals`]);
//! - the inputs a coverage-guided search kept, `.proptastic/fuzz/<name>/` ([`fuzz`]).
//!
//! Beside them is the one rule both name a test binary by where cargo's names can't tell: which
//! source files a crate's root reaches through its `mod` lines ([`modules`]), and the one way both
//! read a length of time, `2s` or ISO-8601's `PT2S` ([`duration`]).
//!
//! `<name>` is the property's [`name`], made from its id, or its corpus key, by the one rule every
//! edition keeps. The first three are in proptastic's directory in the build's output (`build/proptastic` under
//! Gradle, `target/proptastic` under Maven, or `PROPTASTIC_DIR`), which the host's crate finds; the
//! last two are under the project. Each reader takes the directory it reads from. Reading is pure:
//! no process is started and nothing is written.
//!
//! The Rust library writes every one of them through the writers here, beside the readers, so
//! what it writes is what the CLI reads (the plan's D12). Each file is written whole to a temporary
//! file beside it and moved into place, so a reader never sees half of one; the manifest, which
//! every test process shares, is rewritten under a lock ([`manifest::record`]).
//!
//! The manifest and the events are read as their schemas in proptastic's contract say, and within
//! v1 those only gain fields: a field this doesn't know is ignored, and an event whose reason it
//! doesn't know is [`events::Event::Other`]. The tests hold the readers to the schemas, closed.

// On docs.rs (`--cfg docsrs`, nightly): an item only some systems or features have says which.
#![cfg_attr(docsrs, feature(doc_cfg))]

use std::fmt;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

pub mod choices;
pub mod corpus;
pub mod counterexamples;
pub mod duration;
pub mod escaping;
pub mod events;
pub mod folder;
pub mod fuzz;
pub mod id;
mod lock;
pub mod manifest;
pub mod modules;
pub mod proposals;
pub mod time;
pub mod token;

/// A file that's there but can't be read as what it should be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    /// The file.
    pub file: PathBuf,
    /// What's wrong with it, in a person's words.
    pub problem: String,
}

impl Error {
    pub(crate) fn new(file: &Path, problem: impl Into<String>) -> Self {
        Self {
            file: file.to_path_buf(),
            problem: problem.into(),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.file.display(), self.problem)
    }
}

impl std::error::Error for Error {}

/// The text of `file`, or `None` when there's no such file: a file that's there and can't be read
/// is an error.
pub(crate) fn read_if_there(file: &Path) -> Result<Option<String>, Error> {
    match std::fs::read_to_string(file) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(Error::new(file, error.to_string())),
    }
}

/// Writes `text` to `file`, the directories above it made first: to a temporary file beside it,
/// then moved over it, so a reader, in this process or another, sees the old file or the new one,
/// never half of one. The temporary file's name ends `.tmp`, which no reader reads.
pub(crate) fn replace(file: &Path, text: &str) -> Result<(), Error> {
    let fail = |error: std::io::Error| Error::new(file, error.to_string());
    let dir = file.parent().unwrap_or(Path::new("."));
    folder::create_dir_all(dir).map_err(fail)?;
    let temp = dir.join(temporary_name(file));
    std::fs::write(&temp, text).map_err(fail)?;
    std::fs::rename(&temp, file).map_err(|error| {
        let _ = std::fs::remove_file(&temp);
        fail(error)
    })
}

/// A name no other writer, in this process or another, gives its temporary file at the same time:
/// the file's own, the process, and a count.
fn temporary_name(file: &Path) -> String {
    static WRITES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let count = WRITES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    format!(".{name}.{}.{count}.tmp", std::process::id())
}

/// The files in `dir` whose extension is `extension`, in order of their names; none when there's
/// no such directory.
pub(crate) fn files_in(dir: &Path, extension: &str) -> Result<Vec<PathBuf>, Error> {
    no_file_above(dir)?;
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(Error::new(dir, error.to_string())),
    };
    let mut files: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && path.extension().is_some_and(|found| found == extension))
        .collect();
    files.sort();
    Ok(files)
}

/// Refuses `dir` when a file is where one of the directories above it should be, so it can't be
/// there, rather than reading it as missing: Linux says "not a directory", but Windows says "not
/// found" as for a directory that's simply missing, so the nearest path that is there is asked.
pub(crate) fn no_file_above(dir: &Path) -> Result<(), Error> {
    let nearest = dir
        .ancestors()
        .skip(1)
        .find(|above| above.symlink_metadata().is_ok());
    match nearest {
        Some(above) if !above.is_dir() => Err(Error::new(
            dir,
            format!("can't be a directory: {} is a file", above.display()),
        )),
        _ => Ok(()),
    }
}

/// The most characters of an id a name's readable part keeps.
const LONGEST: usize = 80;

/// The names Windows keeps for devices: no file or folder there may have one before a dot.
const DEVICES: [&str; 4] = ["CON", "PRN", "AUX", "NUL"];

/// The name of every file or folder named after a property, made from its exact id or its corpus
/// key, safe on every system and no other property's (the contract's `names`, decision 90):
/// `bank.BankAccountTest_aTransferWithAFeeKeepsTheTotal__-64373114`. It's a readable part, `-`,
/// and the first 8 hex digits of the SHA-256 of the id exactly.
///
/// - The readable part keeps ASCII letters, digits, `.`, `_` and `-`, and writes `_` for anything
///   else, a character at a time, so no name holds a separator or a character a system refuses.
/// - It keeps the id's last 80 characters at most, the end being where the test's name is.
/// - It starts with `_` when it would be empty, start with `.`, which hides a file, or `-`, which
///   a command reads as an option, or when its text before the first `.` is a Windows device's
///   name, `CON`, `NUL`, `COM1` and the rest, in any case.
/// - The hash tells apart ids the readable part can't: `a b` and `a_b`, or `Foo` and `foo` on a
///   system that ignores case.
pub fn name(id: &str) -> String {
    let safe: Vec<char> = id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || ['.', '_', '-'].contains(&c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    let mut readable: String = safe[safe.len().saturating_sub(LONGEST)..].iter().collect();
    if readable.is_empty() || readable.starts_with(['.', '-']) || is_device(&readable) {
        readable.insert(0, '_');
    }
    let hash: String = Sha256::digest(id.as_bytes())
        .iter()
        .take(4)
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!("{readable}-{hash}")
}

/// Whether `readable`'s text before its first `.` is a name Windows keeps for a device.
fn is_device(readable: &str) -> bool {
    let stem = readable
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_uppercase();
    DEVICES.contains(&stem.as_str())
        || ["COM", "LPT"].iter().any(|port| {
            stem.strip_prefix(port)
                .is_some_and(|digit| digit.len() == 1 && digit.bytes().all(|b| b.is_ascii_digit()))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_keeps_only_safe_characters_and_adds_the_hash() {
        assert_eq!(
            name("com.example.A#b(int)"),
            "com.example.A_b_int_-5561a283"
        );
        assert!(name("ü").starts_with("_-"));
        assert!(name("").starts_with("_-"));
    }

    #[test]
    fn a_name_is_never_hidden_an_option_or_a_device() {
        for (id, readable) in [
            (".config", "_.config-"),
            ("-rf", "_-rf-"),
            ("con.Device", "_con.Device-"),
            ("LPT9", "_LPT9-"),
            ("com0.x", "_com0.x-"),
            ("COM10", "COM10-"),
            ("CONSOLE", "CONSOLE-"),
        ] {
            assert!(name(id).starts_with(readable), "{id}: {}", name(id));
        }
    }

    #[test]
    fn a_long_id_keeps_its_end() {
        let id = format!("com.example.{}.SettlementTest#settles()", "a".repeat(200));
        let named = name(&id);
        assert!(named.starts_with(&format!("{}.SettlementTest_settles__-", "a".repeat(55))));
        assert_eq!(named.len(), 80 + 9);
    }

    #[test]
    fn names_differ_where_ids_do_even_ignoring_case() {
        assert_ne!(name("Foo#a b()"), name("Foo#a_b()"));
        assert_ne!(
            name("com.example.Foo#check()").to_lowercase(),
            name("com.example.foo#check()").to_lowercase()
        );
    }

    #[test]
    fn an_error_names_its_file() {
        let error = Error::new(Path::new("a/b.json"), "not JSON");
        assert_eq!(error.to_string(), "a/b.json: not JSON");
    }

    #[test]
    fn a_missing_file_is_none_and_a_directory_is_an_error() {
        let here = Path::new(env!("CARGO_MANIFEST_DIR"));
        assert_eq!(read_if_there(&here.join("no-such-file")).unwrap(), None);
        assert!(read_if_there(&here.join("src")).is_err());
    }

    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("proptastic-replace-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn leftovers(dir: &Path) -> Vec<PathBuf> {
        let entries = std::fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().path());
        entries
            .filter(|path| path.extension().is_some_and(|e| e == "tmp"))
            .collect()
    }

    #[test]
    fn a_file_is_replaced_whole() {
        let dir = scratch("whole");
        let file = dir.join("below").join("a.json");
        replace(&file, "one").unwrap();
        replace(&file, "two").unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "two");
        assert_eq!(leftovers(&dir.join("below")), [] as [PathBuf; 0]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_file_whose_temporary_file_can_t_be_written_is_an_error() {
        let dir = scratch("too-long");
        // Its own name fits, but not with the temporary file's around it.
        let file = dir.join("a".repeat(250));
        assert_eq!(replace(&file, "text").unwrap_err().file, file);
        assert!(!file.exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_file_that_can_t_be_moved_into_place_is_an_error_and_leaves_nothing() {
        let dir = scratch("unmoved");
        let file = dir.join("taken");
        std::fs::create_dir_all(file.join("inside")).unwrap();
        assert_eq!(replace(&file, "text").unwrap_err().file, file);
        assert_eq!(leftovers(&dir), [] as [PathBuf; 0]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_directory_under_a_file_is_refused_and_a_missing_one_empty() {
        let here = Path::new(env!("CARGO_MANIFEST_DIR"));
        assert_eq!(
            files_in(&here.join("no-such-dir"), "json").unwrap(),
            [] as [PathBuf; 0]
        );
        assert!(no_file_above(&here.join("no-such-dir").join("below")).is_ok());
        let under_a_file = here.join("Cargo.toml").join("events").join("below");
        let error = files_in(&under_a_file, "json").unwrap_err();
        assert_eq!(error.file, under_a_file);
        assert_eq!(
            error.problem,
            format!(
                "can't be a directory: {} is a file",
                here.join("Cargo.toml").display()
            )
        );
    }

    #[test]
    fn a_directory_that_is_a_file_is_an_error_not_empty() {
        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
        let error = files_in(&file, "json").unwrap_err();
        assert_eq!(error.file, file);
    }
}
