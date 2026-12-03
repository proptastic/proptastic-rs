//! The counterexamples, `counterexamples/<property>.txt` in proptastic's directory: the one a
//! property's last run saved, replayed first next time, and deleted once the property passes or
//! the example is pinned. The library writes one file a property:
//!
//! ```text
//! id=c4f1a2b9e
//! seed=2192184830180269574
//! choices=1/1 0/4294967295 0/1
//! ```
//!
//! The seed is a 64-bit number written signed, as Java's `long` prints it. The id is the one the
//! library worked out when it saved the file, and is the one to trust ([`crate::id`]).

use std::path::{Path, PathBuf};

use crate::Error;
use crate::choices::Choices;

/// The counterexamples' directory, in proptastic's directory.
pub const DIR: &str = "counterexamples";

/// A saved counterexample.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Counterexample {
    /// Its file.
    pub file: PathBuf,
    /// Its id as the file holds it; `None` in a file from before ids.
    pub id: Option<String>,
    /// The seed of the run that found it.
    pub seed: u64,
    /// The shrunk choices, which replay it.
    pub choices: Choices,
}

impl Counterexample {
    /// Its id: the one the file holds, else decision 52's for `property`, the exact id of the
    /// property it was saved for, as the library would have written it.
    pub fn id_or_computed(&self, property: &str) -> String {
        self.id
            .clone()
            .unwrap_or_else(|| crate::id::compute(property, self.choices.text()))
    }

    /// The seed as a failure prints it: `0x` and hex digits.
    pub fn seed_text(&self) -> String {
        format!("{:#x}", self.seed)
    }
}

/// The counterexample's file of the property whose exact id is `property`, in proptastic's
/// directory `dir`.
pub fn file(dir: &Path, property: &str) -> PathBuf {
    let name = crate::file_name(property, &['.', '_', '-']);
    dir.join(DIR).join(format!("{name}.txt"))
}

/// The counterexample saved for the property whose exact id is `property`, `None` when there's
/// none.
pub fn read(dir: &Path, property: &str) -> Result<Option<Counterexample>, Error> {
    let file = file(dir, property);
    let Some(text) = crate::read_if_there(&file)? else {
        return Ok(None);
    };
    parse(&text, &file)
        .map(Some)
        .map_err(|problem| Error::new(&file, problem))
}

/// Every counterexample saved in proptastic's directory `dir`, in order of their files' names. A
/// file's name doesn't say its property's exact id, so the manifest's ids find theirs by
/// [`file`].
pub fn read_all(dir: &Path) -> Result<Vec<Counterexample>, Error> {
    let saved = dir.join(DIR);
    let files = crate::files_in(&saved, "txt")?;
    files
        .iter()
        .map(|file| {
            let text = std::fs::read_to_string(file)
                .map_err(|error| Error::new(file, error.to_string()))?;
            parse(&text, file).map_err(|problem| Error::new(file, problem))
        })
        .collect()
}

/// A counterexample file's text; `file` is where it was read from.
pub fn parse(text: &str, file: &Path) -> Result<Counterexample, String> {
    let mut id = None;
    let mut seed = None;
    let mut choices = None;
    for line in text.lines() {
        if let Some(said) = line.strip_prefix("id=") {
            let said = said.trim();
            if !crate::id::is_counterexample_id(said) {
                return Err(format!(
                    "`id={said}` isn't a counterexample's id, a c and eight hex digits"
                ));
            }
            id = Some(said.to_string());
        } else if let Some(said) = line.strip_prefix("seed=") {
            seed = Some(seed_of(said.trim())?);
        } else if let Some(said) = line.strip_prefix("choices=") {
            choices = Some(Choices::parse(said)?);
        }
    }
    let (Some(seed), Some(choices)) = (seed, choices) else {
        return Err("isn't a counterexample: it needs a seed= and a choices= line".to_string());
    };
    Ok(Counterexample {
        file: file.to_path_buf(),
        id,
        seed,
        choices,
    })
}

/// A seed as the file writes it, signed as Java's `long` prints it, or unsigned.
fn seed_of(said: &str) -> Result<u64, String> {
    said.parse::<u64>()
        .or_else(|_| said.parse::<i64>().map(i64::cast_unsigned))
        .map_err(|_| format!("`seed={said}` isn't a seed, a 64-bit number"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(text: &str) -> Result<Counterexample, String> {
        parse(text, Path::new("c.txt"))
    }

    #[test]
    fn a_counterexample_is_read_with_its_id_seed_and_choices() {
        let saved = parsed("id=cd0f159a6\r\nseed=-1\r\nchoices=199/4294967295\r\n").unwrap();
        assert_eq!(saved.id.as_deref(), Some("cd0f159a6"));
        assert_eq!(saved.seed, u64::MAX);
        assert_eq!(saved.seed_text(), "0xffffffffffffffff");
        assert_eq!(saved.choices.text(), "199/4294967295");
        assert_eq!(saved.id_or_computed("renamed#since()"), "cd0f159a6");
    }

    #[test]
    fn a_file_from_before_ids_gets_the_id_the_library_would_have_written() {
        let saved = parsed("seed=18446744073709551615\nchoices=199/4294967295\n").unwrap();
        assert_eq!(saved.id, None);
        assert_eq!(saved.seed, u64::MAX);
        assert_eq!(
            saved.id_or_computed("com.example.SortProperties#smallNumbersOnly()"),
            "cd0f159a6"
        );
    }

    #[test]
    fn what_isnt_a_counterexample_is_said() {
        let said = |text| parsed(text).unwrap_err();
        assert_eq!(
            said("seed=1\n"),
            "isn't a counterexample: it needs a seed= and a choices= line"
        );
        assert_eq!(
            said("id=c12\nseed=1\nchoices=\n"),
            "`id=c12` isn't a counterexample's id, a c and eight hex digits"
        );
        assert_eq!(
            said("seed=0x1\nchoices=\n"),
            "`seed=0x1` isn't a seed, a 64-bit number"
        );
        assert!(said("seed=1\nchoices=x\n").contains("isn't a choice"));
    }

    #[test]
    fn counterexamples_are_read_from_their_files() {
        let dir = std::env::temp_dir().join(format!("proptastic-saved-{}", std::process::id()));
        assert_eq!(read_all(&dir).unwrap(), vec![]);
        assert_eq!(read(&dir, "a.B#c()").unwrap(), None);
        let file = file(&dir, "a.B#c()");
        assert_eq!(file, dir.join("counterexamples/a.B_c__.txt"));
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, "seed=1\nchoices=1/1\n").unwrap();
        std::fs::write(dir.join("counterexamples/a.lock"), "").unwrap();
        assert_eq!(read(&dir, "a.B#c()").unwrap().unwrap().file, file);
        assert_eq!(read_all(&dir).unwrap().len(), 1);
        std::fs::write(dir.join("counterexamples/broken.txt"), "seed=1\n").unwrap();
        assert!(read_all(&dir).is_err());
        std::fs::write(&file, "").unwrap();
        assert!(read(&dir, "a.B#c()").is_err());
        std::fs::remove_dir_all(&dir).unwrap();
        std::fs::write(&dir, "a file where the directory should be").unwrap();
        assert!(read_all(&dir).is_err());
        std::fs::remove_file(&dir).unwrap();
    }
}
