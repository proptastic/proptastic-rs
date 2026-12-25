//! The inputs a coverage-guided search kept, in a fuzz-only area beside the corpus,
//! `.proptastic/fuzz/<name>/` under the project, `<name>` the property's [`name`](crate::name), so
//! the next search of the property starts from them (decision 56). Each is a file named by the
//! first 16 hex digits of its choices' SHA-256, holding one line, `choices=` and the choices' text,
//! as the Java edition's worker writes them. It isn't the corpus, which every run replays: a search
//! keeps far more than a run should.
//!
//! A property keeps at most `PROPTASTIC_FUZZ_KEEP` inputs, and past that the least useful go first
//! (decision 99): the inputs already there that the search didn't keep, as they reached nothing the
//! rest didn't; then those it kept that were first to reach the fewest features, the longest
//! first, then the latest. A search that found a counterexample stopped before it ran every input
//! there, so those it didn't keep stay, and only its own past the cap go.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::Error;
use crate::choices::Choices;

/// Where the inputs are kept under the project.
pub const DIR: &str = ".proptastic/fuzz";

/// The line an input's file holds, before its choices.
const CHOICES: &str = "choices=";

/// What one search kept, in the order it kept them, with how many features each was the first to
/// reach, and whether it found a counterexample.
#[derive(Debug, Clone, Copy)]
pub struct Searched<'a> {
    /// The inputs the search kept, as their choices, in the order it kept them.
    pub kept: &'a [Choices],
    /// How many features each kept input was the first to reach, by its place in
    /// [`kept`](Searched::kept).
    pub reached: &'a [usize],
    /// Whether the search found a counterexample.
    pub found: bool,
}

/// The directory under `root` of the property whose id is `id`.
pub fn dir(root: &Path, id: &str) -> PathBuf {
    root.join(crate::name(id))
}

/// The inputs kept in the property's directory `dir`, in order of their files' names; none when
/// there's no such directory. A file that isn't an input is left out, as the corpus leaves one out.
///
/// # Errors
///
/// When `dir` can't be listed, or an input there can't be read.
pub fn read(dir: &Path) -> Result<Vec<Choices>, Error> {
    let mut read = Vec::new();
    for file in crate::files_in(dir, "txt")? {
        let text =
            std::fs::read_to_string(&file).map_err(|error| Error::new(&file, error.to_string()))?;
        let choices = text
            .lines()
            .find_map(|line| line.strip_prefix(CHOICES))
            .and_then(|line| Choices::parse(line).ok());
        read.extend(choices);
    }
    Ok(read)
}

/// The file's name an input is kept under: `<hash>.txt`.
pub fn file_name(choices: &Choices) -> String {
    let hash: String = Sha256::digest(choices.text().as_bytes())
        .iter()
        .take(8)
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!("{hash}.txt")
}

/// Writes what `search` kept into the property's directory `dir`, each input once, at most `cap`
/// of them there after it, the directory made as the first is written; with a cap of 0, nothing,
/// and what's there is left. A file that can't be removed is left past the cap: the next search
/// starts from one more input.
///
/// # Errors
///
/// When the file or its directory can't be written, naming the file and what's wrong.
pub fn write(dir: &Path, search: &Searched<'_>, cap: usize) -> Result<(), Error> {
    if cap == 0 {
        return Ok(());
    }
    let there: Vec<String> = crate::files_in(dir, "txt")?
        .iter()
        .filter_map(|file| file.file_name())
        .map(|name| name.to_string_lossy().into_owned())
        .collect();
    let searched = most_useful_first(search);
    let keep = kept(&searched, &there, search.found, cap);
    for name in there.iter().filter(|name| !keep.contains(name.as_str())) {
        let _ = std::fs::remove_file(dir.join(name));
    }
    for (name, choices) in searched.iter().filter(|(name, _)| keep.contains(name)) {
        crate::replace(&dir.join(name), &format!("{CHOICES}{}\n", choices.text()))?;
    }
    Ok(())
}

/// Writes `choices`, an input that ran past its limit, under `files`, proptastic's directory, as
/// `fuzz/hang-<hash>`, the hash the first 8 hex digits of its SHA-256: the file, which holds the
/// choices' text and a line's end, as the Java edition's worker writes it (decision 70).
///
/// # Errors
///
/// When the file or its directory can't be written, naming the file and what's wrong.
pub fn write_hang(files: &Path, choices: &Choices) -> Result<PathBuf, Error> {
    let hash = file_name(choices);
    let file = files.join("fuzz").join(format!("hang-{}", &hash[..8]));
    crate::replace(&file, &format!("{}\n", choices.text()))?;
    Ok(file)
}

/// The search's inputs by their files' names, each once, the most useful first: the most features
/// first reached, then the shortest choices' text, then the earliest kept.
fn most_useful_first<'a>(search: &Searched<'a>) -> Vec<(String, &'a Choices)> {
    let mut places: Vec<usize> = (0..search.kept.len()).collect();
    places.sort_by_key(|&place| {
        let reached = search.reached.get(place).copied().unwrap_or(0);
        (
            std::cmp::Reverse(reached),
            search.kept[place].text().len(),
            place,
        )
    });
    let mut named = BTreeSet::new();
    places
        .into_iter()
        .map(|place| &search.kept[place])
        .map(|choices| (file_name(choices), choices))
        .filter(|(name, _)| named.insert(name.clone()))
        .collect()
}

/// The names to keep: after a search that ran to its end, its own first, then those there it
/// didn't keep, in order of their names, at most `cap`; after one that found a counterexample,
/// every one there, then its own while they fit.
fn kept(
    searched: &[(String, &Choices)],
    there: &[String],
    found: bool,
    cap: usize,
) -> BTreeSet<String> {
    let mut keep: BTreeSet<String> = if found {
        there.iter().cloned().collect()
    } else {
        searched
            .iter()
            .map(|(name, _)| name.clone())
            .take(cap)
            .collect()
    };
    let others: Vec<String> = if found {
        searched.iter().map(|(name, _)| name.clone()).collect()
    } else {
        there.to_vec()
    };
    for name in others {
        if keep.len() >= cap {
            break;
        }
        keep.insert(name);
    }
    keep
}

#[cfg(test)]
mod tests {
    use super::*;

    static COUNT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

    /// A fresh property's directory under a project's `.proptastic/fuzz`, not made yet.
    fn property_dir() -> PathBuf {
        let project = std::env::temp_dir().join(format!(
            "proptastic-fuzz-{}-{}",
            std::process::id(),
            COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&project);
        dir(&project.join(DIR), "tests::a_search")
    }

    fn choices(text: &str) -> Choices {
        Choices::parse(text).unwrap()
    }

    #[test]
    fn a_hang_is_written_as_javas_worker_writes_it() {
        let files = property_dir();
        let file = write_hang(&files, &choices("202/255 254/255")).unwrap();
        assert_eq!(file, files.join("fuzz/hang-27e6b597"));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "202/255 254/255\n");
        // A file where the directory would go: the error names what couldn't be written.
        let error = write_hang(&file, &choices("1/1")).unwrap_err();
        assert!(error.to_string().contains("hang-"), "{error}");
    }

    /// The choices kept in `dir`, as their text, in order of their files' names.
    fn texts(dir: &Path) -> Vec<String> {
        read(dir)
            .unwrap()
            .iter()
            .map(|kept| kept.text().to_string())
            .collect()
    }

    fn sorted(mut texts: Vec<&str>) -> Vec<String> {
        texts.sort_by_key(|text| file_name(&choices(text)));
        texts.into_iter().map(str::to_string).collect()
    }

    #[test]
    fn a_kept_input_is_its_choices_line_in_a_file_named_by_their_hash() {
        let dir = property_dir();
        let kept = [choices("1/1 7/9"), choices("0/1")];
        let search = Searched {
            kept: &kept,
            reached: &[3, 1],
            found: false,
        };
        write(&dir, &search, 10).unwrap();
        let file = dir.join(file_name(&kept[0]));
        assert_eq!(std::fs::read_to_string(file).unwrap(), "choices=1/1 7/9\n");
        // The Java edition's worker names it the same: SHA-256 of the text, 8 bytes in hex.
        // As the Java edition's worker names it: the SHA-256 of the text, its first 8 bytes in hex.
        assert_eq!(file_name(&kept[0]), "1e755e5b31454841.txt");
        assert_eq!(texts(&dir), sorted(vec!["1/1 7/9", "0/1"]));
        let home = dir.ancestors().nth(2).unwrap();
        assert!(home.join(".gitignore").is_file(), "{}", home.display());
    }

    #[test]
    fn the_same_input_kept_twice_counts_once_toward_the_cap() {
        let dir = property_dir();
        let kept = [choices("1/9"), choices("1/9"), choices("2/9")];
        let search = Searched {
            kept: &kept,
            reached: &[5, 4, 1],
            found: false,
        };
        write(&dir, &search, 2).unwrap();
        assert_eq!(texts(&dir), sorted(vec!["1/9", "2/9"]));
    }

    #[test]
    fn a_file_that_cant_be_read_or_written_is_an_error() {
        let dir = property_dir();
        let kept = [choices("1/9")];
        let search = Searched {
            kept: &kept,
            reached: &[1],
            found: false,
        };
        std::fs::create_dir_all(dir.join(file_name(&kept[0]))).unwrap();
        assert!(write(&dir, &search, 10).is_err());
        std::fs::write(dir.join("0000000000000000.txt"), [0xFF, 0xFE]).unwrap();
        assert!(read(&dir).is_err());
    }

    #[test]
    fn a_cap_of_0_keeps_nothing_and_makes_no_folder() {
        let dir = property_dir();
        let kept = [choices("1/1")];
        let search = Searched {
            kept: &kept,
            reached: &[1],
            found: false,
        };
        write(&dir, &search, 0).unwrap();
        assert!(!dir.exists());
        assert_eq!(read(&dir).unwrap(), Vec::<Choices>::new());
        // What's there already stays.
        write(&dir, &search, 1).unwrap();
        let other = [choices("2/9")];
        let none = Searched {
            kept: &other,
            reached: &[1],
            found: false,
        };
        write(&dir, &none, 0).unwrap();
        assert_eq!(texts(&dir), ["1/1"]);
    }

    #[test]
    fn past_the_cap_the_inputs_that_reached_the_most_stay_then_the_shortest_then_the_first() {
        let dir = property_dir();
        let kept = [
            choices("1/9"),
            choices("2/9 2/9"),
            choices("3/9"),
            choices("4/9"),
            choices("5/9 5/9"),
        ];
        let search = Searched {
            kept: &kept,
            reached: &[1, 4, 1, 1, 4],
            found: false,
        };
        write(&dir, &search, 3).unwrap();
        assert_eq!(texts(&dir), sorted(vec!["2/9 2/9", "5/9 5/9", "1/9"]));
    }

    #[test]
    fn a_search_to_its_end_drops_what_it_didnt_keep_first() {
        let dir = property_dir();
        let before = [choices("1/9"), choices("2/9")];
        let first = Searched {
            kept: &before,
            reached: &[1, 1],
            found: false,
        };
        write(&dir, &first, 3).unwrap();
        let after = [choices("7/9"), choices("8/9"), choices("1/9")];
        let second = Searched {
            kept: &after,
            reached: &[2, 2, 1],
            found: false,
        };
        write(&dir, &second, 3).unwrap();
        assert_eq!(texts(&dir), sorted(vec!["7/9", "8/9", "1/9"]));
        // Under the cap, what was there stays beside what's new.
        let third = Searched {
            kept: &[choices("9/9")],
            reached: &[1],
            found: false,
        };
        write(&dir, &third, 5).unwrap();
        assert_eq!(texts(&dir), sorted(vec!["7/9", "8/9", "1/9", "9/9"]));
    }

    #[test]
    fn a_search_that_found_one_keeps_everything_there_and_its_own_while_they_fit() {
        let dir = property_dir();
        let before = [choices("1/9"), choices("2/9")];
        let first = Searched {
            kept: &before,
            reached: &[1, 1],
            found: false,
        };
        write(&dir, &first, 3).unwrap();
        let found = [choices("7/9"), choices("8/9")];
        let second = Searched {
            kept: &found,
            reached: &[1, 3],
            found: true,
        };
        write(&dir, &second, 3).unwrap();
        assert_eq!(texts(&dir), sorted(vec!["1/9", "2/9", "8/9"]));
    }

    #[test]
    fn an_input_kept_twice_is_one_file_and_a_file_that_isnt_one_is_left_out() {
        let dir = property_dir();
        let kept = [choices("1/9"), choices("1/9")];
        let search = Searched {
            kept: &kept,
            reached: &[1, 0],
            found: false,
        };
        write(&dir, &search, 10).unwrap();
        std::fs::write(dir.join("0000000000000000.txt"), "not=an input\n").unwrap();
        std::fs::write(dir.join("1111111111111111.txt"), "choices=x\n").unwrap();
        assert_eq!(texts(&dir), ["1/9"]);
    }

    #[test]
    fn a_folder_that_cant_be_read_or_made_is_an_error() {
        let dir = property_dir();
        let project = dir.ancestors().nth(3).unwrap().to_path_buf();
        std::fs::create_dir_all(&project).unwrap();
        std::fs::write(project.join(".proptastic"), "a file").unwrap();
        assert!(read(&dir).is_err());
        let search = Searched {
            kept: &[choices("1/9")],
            reached: &[1],
            found: false,
        };
        assert!(write(&dir, &search, 10).is_err());
    }
}
