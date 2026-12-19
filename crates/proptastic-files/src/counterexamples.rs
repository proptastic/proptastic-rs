//! The counterexamples, `counterexamples/<name>.txt` in proptastic's directory, the name the
//! property's [`crate::name`]: the one a property's last run saved, replayed first next time, and
//! deleted once the property passes or the example is pinned. The library writes one file a
//! property:
//!
//! ```text
//! id=c4f1a2b9e
//! seed=2192184830180269574
//! choices=1/1 0/4294967295 0/1
//! ```
//!
//! A counterexample that drew a value in a region zone has a `tzdb=` line after `choices=`, the
//! version of the tz database the zone's rules came from, so a replay under another version can
//! say so (decision 91).
//!
//! The seed is a 64-bit number written signed, as Java's `long` prints it. The id is the one the
//! library made when it first saved the file, and is kept from then on: it's the one to trust
//! ([`crate::id`]). A file with an `id=` that isn't one, choices that break their grammar
//! ([`crate::choices`]) or a `format=` line is refused (the contract's decision 67).
//!
//! The library saves through [`save`], the one place ids are made: saving over a file that holds
//! the same choices, value for value, keeps its id, as when a replay finds it again; other choices
//! are another counterexample, with an id of its own.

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
    /// The version of the tz database its region zones' rules came from, `2026f`; `None` when it
    /// drew no value in a region zone.
    pub tzdb: Option<String>,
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
    dir.join(DIR).join(format!("{}.txt", crate::name(property)))
}

/// The counterexample saved for the property whose exact id is `property`, `None` when there's
/// none.
///
/// # Errors
///
/// When a file there can't be read, or isn't one this reads, naming the file and what's wrong.
pub fn read(dir: &Path, property: &str) -> Result<Option<Counterexample>, Error> {
    let file = file(dir, property);
    let Some(text) = crate::read_if_there(&file)? else {
        return Ok(None);
    };
    parse(&text, &file)
        .map(Some)
        .map_err(|problem| Error::new(&file, problem))
}

/// The id a counterexample of the property whose exact id is `property`, with `choices`, has: the
/// one its saved file holds when that file's choices are these, value for value (or, in a file from
/// before ids, the hash of its `choices=` line as written), else a new one
/// ([`crate::id::compute`]), as a writer writes the choices.
pub fn id_for(dir: &Path, property: &str, choices: &Choices) -> String {
    read(dir, property)
        .ok()
        .flatten()
        .filter(|saved| values(&saved.choices) == values(choices))
        .map(|saved| saved.id_or_computed(property))
        .unwrap_or_else(|| crate::id::compute(property, &choices.to_string()))
}

fn values(choices: &Choices) -> Vec<u64> {
    choices
        .choices()
        .iter()
        .map(|choice| choice.value)
        .collect()
}

/// A counterexample file's text: `id=`, `seed=` and `choices=`, then `tzdb=` when it drew a value
/// in a region zone, each ended by a line feed. The seed is written signed, as Java's `long`
/// prints it, and the choices as a writer writes them.
pub fn text(id: &str, seed: u64, choices: &Choices, tzdb: Option<&str>) -> String {
    // Its bits as a signed number (`cast_signed` is 1.87's, past the library's 1.85).
    let signed = seed as i64;
    let tzdb = tzdb.map_or_else(String::new, |tzdb| format!("tzdb={tzdb}\n"));
    format!("id={id}\nseed={signed}\nchoices={choices}\n{tzdb}")
}

/// Saves a counterexample of the property whose exact id is `property` in proptastic's directory
/// `dir`, over the one saved before: with that one's id when it holds the same choices, else a new
/// one ([`id_for`]). `tzdb` is the tz database's version when it drew a value in a region zone.
///
/// # Errors
///
/// When the file or its directory can't be written, naming the file and what's wrong.
pub fn save(
    dir: &Path,
    property: &str,
    seed: u64,
    choices: &Choices,
    tzdb: Option<&str>,
) -> Result<Counterexample, Error> {
    let id = id_for(dir, property, choices);
    let file = file(dir, property);
    crate::replace(&file, &text(&id, seed, choices, tzdb))?;
    Ok(Counterexample {
        file,
        id: Some(id),
        seed,
        choices: Choices::from(choices.choices().to_vec()),
        tzdb: tzdb.map(String::from),
    })
}

/// Deletes the counterexample saved for the property whose exact id is `property`, once it passes:
/// none there is no error.
///
/// # Errors
///
/// When the file is there and can't be removed.
pub fn delete(dir: &Path, property: &str) -> Result<(), Error> {
    let file = file(dir, property);
    match std::fs::remove_file(&file) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            Err(Error::new(&file, error.to_string()))
        }
        _ => Ok(()),
    }
}

/// What [`read_all`] found: the counterexamples read, and each file it refused, which counts as
/// none saved, its problem said for a warning that names it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Saved {
    /// The counterexamples read, in order of their files' names.
    pub counterexamples: Vec<Counterexample>,
    /// Each file that couldn't be read or was refused, with its problem, for a warning that names
    /// it.
    pub refused: Vec<Error>,
}

/// Every counterexample saved in proptastic's directory `dir`, in order of their files' names. A
/// file's name doesn't say its property's exact id, so the manifest's ids find theirs by
/// [`file()`]. A file it can't read, or refuses, is skipped and kept in [`Saved::refused`]: the
/// contract treats a refused file as none saved, so one file never hides the rest. Only a
/// directory it can't list is an error.
///
/// # Errors
///
/// When the directory can't be listed.
pub fn read_all(dir: &Path) -> Result<Saved, Error> {
    let saved = dir.join(DIR);
    let files = crate::files_in(&saved, "txt")?;
    let mut found = Saved::default();
    for file in &files {
        let parsed = std::fs::read_to_string(file)
            .map_err(|error| error.to_string())
            .and_then(|text| parse(&text, file));
        match parsed {
            Ok(counterexample) => found.counterexamples.push(counterexample),
            Err(problem) => found.refused.push(Error::new(file, problem)),
        }
    }
    Ok(found)
}

/// A counterexample file's text; `file` is where it was read from. A line feed ends each line,
/// and a carriage return before it is taken too. A line it doesn't know is skipped, but a file
/// with a `format=` line is refused: a later form of the file adds one, and this reads only the
/// first (decision 67).
///
/// # Errors
///
/// When the text isn't a counterexample this reads, or has a `format=` line, saying why.
pub fn parse(text: &str, file: &Path) -> Result<Counterexample, String> {
    let mut id = None;
    let mut seed = None;
    let mut choices = None;
    let mut tzdb = None;
    for line in text.lines() {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if let Some(said) = line.strip_prefix("id=") {
            if !crate::id::is_counterexample_id(said) {
                return Err(format!(
                    "`id={said}` isn't a counterexample's id, a c and eight lower-case hex digits"
                ));
            }
            id = Some(said.to_string());
        } else if let Some(said) = line.strip_prefix("seed=") {
            seed = Some(seed_of(said)?);
        } else if let Some(said) = line.strip_prefix("choices=") {
            choices = Some(Choices::parse(said)?);
        } else if let Some(said) = line.strip_prefix("tzdb=") {
            tzdb = Some(said.to_string());
        } else if let Some(said) = line.strip_prefix("format=") {
            return Err(format!(
                "`format={said}` is a later form of a counterexample's file than this proptastic \
                 reads"
            ));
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
        tzdb,
    })
}

/// A seed as the file writes it, a signed decimal as Java's `long` prints it, or unsigned: ASCII
/// digits after an optional `-`, never a `+`.
fn seed_of(said: &str) -> Result<u64, String> {
    let digits = said.strip_prefix('-').unwrap_or(said);
    let plain = !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit());
    plain
        .then(|| {
            said.parse::<u64>()
                .ok()
                // A negative seed is its two's complement, bit for bit (`cast_unsigned`
                // is 1.87's, past the library's 1.85).
                .or_else(|| said.parse::<i64>().ok().map(|seed| seed as u64))
        })
        .flatten()
        .ok_or_else(|| format!("`seed={said}` isn't a seed, a 64-bit number"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::id::compute;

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
    fn a_counterexample_in_a_region_zone_is_read_with_its_tzdb() {
        let saved = parsed("id=cd0f159a6\nseed=1\nchoices=0/1\ntzdb=2026f\n").unwrap();
        assert_eq!(saved.tzdb.as_deref(), Some("2026f"));
        assert_eq!(parsed("seed=1\nchoices=0/1\n").unwrap().tzdb, None);
    }

    #[test]
    fn a_counterexample_in_a_region_zone_is_saved_with_its_tzdb_after_its_choices() {
        let dir = scratch("tzdb");
        let saved = save(&dir, "a.B#c()", 5, &choices("1/1"), Some("2026f")).unwrap();
        let text = std::fs::read_to_string(&saved.file).unwrap();
        let id = compute("a.B#c()", "1/1");
        assert_eq!(text, format!("id={id}\nseed=5\nchoices=1/1\ntzdb=2026f\n"));
        assert_eq!(saved.tzdb.as_deref(), Some("2026f"));
        assert_eq!(read(&dir, "a.B#c()").unwrap().unwrap(), saved);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_line_it_doesnt_know_is_skipped_and_a_lone_line_end_is_read() {
        let saved =
            parsed("later=1\nid=cd0f159a6\nseed=-9223372036854775808\nchoices=0/1").unwrap();
        assert_eq!(saved.seed, 1 << 63);
        assert_eq!(saved.choices.text(), "0/1");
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
        let said = |text: &str| parsed(text).unwrap_err();
        assert_eq!(
            said("seed=1\n"),
            "isn't a counterexample: it needs a seed= and a choices= line"
        );
        assert_eq!(
            said("id=c12\nseed=1\nchoices=\n"),
            "`id=c12` isn't a counterexample's id, a c and eight lower-case hex digits"
        );
        for id in [
            "C4F1A2B9E",
            "c4F1a2b9e",
            " c4f1a2b9e",
            "c4f1a2b9e ",
            "c4f1a2b9",
            "",
        ] {
            assert!(
                said(&format!("id={id}\nseed=1\nchoices=\n"))
                    .contains("isn't a counterexample's id"),
                "{id:?}"
            );
        }
        assert_eq!(
            said("format=2\nid=c4f1a2b9e\nseed=1\nchoices=0/1\n"),
            "`format=2` is a later form of a counterexample's file than this proptastic reads"
        );
        assert!(said("seed=+1\nchoices=\n").contains("isn't a seed"));
        assert!(said("seed=-\nchoices=\n").contains("isn't a seed"));
        assert!(said("seed=1\nchoices= 0/1\n").contains("a space too many"));
        assert_eq!(
            said("seed=0x1\nchoices=\n"),
            "`seed=0x1` isn't a seed, a 64-bit number"
        );
        assert!(said("seed=1\nchoices=x\n").contains("isn't a choice"));
    }

    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("proptastic-saving-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn choices(text: &str) -> Choices {
        Choices::parse(text).unwrap()
    }

    #[test]
    fn a_saved_counterexample_is_written_as_it_is_read() {
        let dir = scratch("written");
        let saved = save(
            &dir,
            "a.B#c()",
            u64::MAX,
            &choices("199/4294967295 1"),
            None,
        )
        .unwrap();
        let text = std::fs::read_to_string(&saved.file).unwrap();
        let id = compute("a.B#c()", "199/4294967295 1/18446744073709551615");
        assert_eq!(
            text,
            format!("id={id}\nseed=-1\nchoices=199/4294967295 1/18446744073709551615\n")
        );
        assert_eq!(saved.file, file(&dir, "a.B#c()"));
        assert_eq!(read(&dir, "a.B#c()").unwrap().unwrap(), saved);
        assert_eq!(text_of(1 << 63), "seed=-9223372036854775808");
        assert_eq!(text_of(5), "seed=5");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    fn text_of(seed: u64) -> String {
        text("c00000000", seed, &choices(""), None)
            .lines()
            .nth(1)
            .unwrap()
            .to_string()
    }

    #[test]
    fn saving_the_same_choices_again_keeps_the_id() {
        let dir = scratch("kept");
        let file = file(&dir, "a.B#c()");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, "id=c12345678\nseed=1\nchoices=3/9 4/9\n").unwrap();
        assert_eq!(id_for(&dir, "a.B#c()", &choices("3/10 4/10")), "c12345678");
        let again = save(&dir, "a.B#c()", 2, &choices("3/10 4/10"), None).unwrap();
        assert_eq!(again.id.as_deref(), Some("c12345678"));
        assert_eq!(read(&dir, "a.B#c()").unwrap().unwrap().seed, 2);
        let other = save(&dir, "a.B#c()", 2, &choices("3/10 5/10"), None).unwrap();
        assert_eq!(other.id, Some(compute("a.B#c()", "3/10 5/10")));
        let fewer = id_for(&dir, "a.B#c()", &choices("3/10"));
        assert_eq!(fewer, compute("a.B#c()", "3/10"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_file_from_before_ids_keeps_the_id_its_choices_hash_to() {
        let dir = scratch("before-ids");
        let file = file(&dir, "a.B#c()");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, "seed=1\nchoices=3\n").unwrap();
        // the id hashes the text as that file wrote it, not as a writer writes it now
        let kept = save(&dir, "a.B#c()", 1, &choices("3/1"), None).unwrap();
        assert_eq!(kept.id, Some(compute("a.B#c()", "3")));
        let again = save(&dir, "a.B#c()", 1, &choices("3/1"), None).unwrap();
        assert_eq!(again.id, kept.id);
        std::fs::write(&file, "id=bad\nseed=1\nchoices=3/1\n").unwrap();
        assert_eq!(
            id_for(&dir, "a.B#c()", &choices("3/1")),
            compute("a.B#c()", "3/1")
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_passing_property_s_counterexample_is_deleted() {
        let dir = scratch("deleted");
        assert_eq!(delete(&dir, "a.B#c()"), Ok(()));
        save(&dir, "a.B#c()", 1, &choices("1/1"), None).unwrap();
        assert_eq!(delete(&dir, "a.B#c()"), Ok(()));
        assert_eq!(read(&dir, "a.B#c()").unwrap(), None);
        std::fs::create_dir_all(file(&dir, "a.B#c()")).unwrap();
        let error = delete(&dir, "a.B#c()").unwrap_err();
        assert_eq!(error.file, file(&dir, "a.B#c()"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_counterexample_that_can_t_be_saved_is_an_error() {
        let dir = scratch("unsaved");
        std::fs::write(&dir, "a file where the directory should be").unwrap();
        let error = save(&dir, "a.B#c()", 1, &choices("1/1"), None).unwrap_err();
        assert_eq!(error.file, file(&dir, "a.B#c()"));
        std::fs::remove_file(&dir).unwrap();
    }

    #[test]
    fn counterexamples_are_read_from_their_files() {
        let dir = std::env::temp_dir().join(format!("proptastic-saved-{}", std::process::id()));
        assert_eq!(read_all(&dir).unwrap(), Saved::default());
        assert_eq!(read(&dir, "a.B#c()").unwrap(), None);
        let file = file(&dir, "a.B#c()");
        assert_eq!(file, dir.join("counterexamples/a.B_c__-934498b3.txt"));
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, "seed=1\nchoices=1/1\n").unwrap();
        std::fs::write(dir.join("counterexamples/a.lock"), "").unwrap();
        assert_eq!(read(&dir, "a.B#c()").unwrap().unwrap().file, file);
        assert_eq!(read_all(&dir).unwrap().counterexamples.len(), 1);
        let broken = dir.join("counterexamples").join("broken.txt");
        std::fs::write(&broken, "seed=1\n").unwrap();
        let found = read_all(&dir).unwrap();
        assert_eq!(found.counterexamples.len(), 1);
        assert_eq!(found.refused.len(), 1);
        assert_eq!(found.refused[0].file, broken);
        assert_eq!(
            found.refused[0].to_string(),
            format!(
                "{}: isn't a counterexample: it needs a seed= and a choices= line",
                broken.display()
            )
        );
        std::fs::write(dir.join("counterexamples/not-text.txt"), [0xff, 0xfe]).unwrap();
        assert_eq!(read_all(&dir).unwrap().refused.len(), 2);
        std::fs::write(&file, "").unwrap();
        assert!(read(&dir, "a.B#c()").is_err());
        std::fs::remove_dir_all(&dir).unwrap();
        std::fs::write(&dir, "a file where the directory should be").unwrap();
        assert!(read_all(&dir).is_err());
        std::fs::remove_file(&dir).unwrap();
    }
}
