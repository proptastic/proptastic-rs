//! The files proptastic's libraries leave, read for the CLI. A run of a project's properties
//! leaves them, and the CLI drives the host build and reads them, so it never has to parse a test
//! runner's output:
//!
//! - the manifest, `properties.json`, which properties there are and where ([`manifest`]);
//! - the events, `events/<property>.json`, each property's last outcome ([`events`]);
//! - the counterexamples, `counterexamples/<property>.txt`, what a run saved to replay
//!   ([`counterexamples`]), each with its id ([`id`]);
//! - the corpus, `.proptastic/corpus/`, inputs worth trying first ([`corpus`]);
//! - the proposals, `.proptastic/proposals.yaml`, examples waiting for a person ([`proposals`]).
//!
//! The first three are in proptastic's directory in the build's output (`build/proptastic` under
//! Gradle, `target/proptastic` under Maven, or `PROPTASTIC_DIR`), which the host's crate finds; the
//! last two are under the project. Each reader takes the directory it reads from. Reading is pure:
//! no process is started and nothing is written.
//!
//! The manifest and the events are read as their schemas in proptastic's contract say, and within
//! v1 those only gain fields: a field this doesn't know is ignored, and an event whose reason it
//! doesn't know is [`events::Event::Other`]. The tests hold the readers to the schemas, closed.

use std::fmt;
use std::path::{Path, PathBuf};

pub mod choices;
pub mod corpus;
pub mod counterexamples;
pub mod events;
pub mod id;
pub mod manifest;
pub mod proposals;
pub mod time;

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

/// The files in `dir` whose extension is `extension`, in order of their names; none when there's
/// no such directory.
pub(crate) fn files_in(dir: &Path, extension: &str) -> Result<Vec<PathBuf>, Error> {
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

/// `name` with every character outside `kept` and ASCII letters and digits made `_`, as the
/// library names a property's file.
pub(crate) fn file_name(name: &str, kept: &[char]) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || kept.contains(&c) {
                c
            } else {
                '_'
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_name_keeps_only_what_the_library_keeps() {
        assert_eq!(
            file_name("com.example.A#b(int)", &['.', '_', '-']),
            "com.example.A_b_int_"
        );
        assert_eq!(
            file_name("com.example.A#b(int)", &['.', '_', '-', '#']),
            "com.example.A#b_int_"
        );
        assert_eq!(file_name("ü", &[]), "_");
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
}
