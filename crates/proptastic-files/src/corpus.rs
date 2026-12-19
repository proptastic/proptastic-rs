//! The corpus, `.proptastic/corpus/` under the project (`PROPTASTIC_CORPUS`): inputs worth trying
//! first, a cache a fuzz run rebuilds. One directory a property, named by its key: its own `.id`,
//! `id.` first, or its class and signature. Each entry is a file named by its choices' hash, so the
//! same input found twice is one entry:
//!
//! ```text
//! proptastic.corpus/v1
//! choices=1/1 124/255 0/1
//! domain=3f1c0a9e2b7d4c65
//! input=xs = [124]
//! ```
//!
//! `domain` is the fingerprint of the property's domains when the entry was found or last caught
//! something: under another fingerprint the entry is stale, as its choices now decode to another
//! input. `property.txt` in the directory names the key and the domains' shape, so a directory no
//! property uses any more, an orphan, can be found.
//!
//! The Rust library keeps its corpus with [`describe`], [`add`] and [`rekey`], and on a mutant's
//! run appends to mutastic's record of which entry caught which mutant ([`measured`], the file
//! `PROPTASTIC_CORPUS_MATRIX` names). A write that fails is said to the library, which never fails
//! a test for it.

use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::Error;
use crate::choices::Choices;

/// Where the corpus is under the project, unless `PROPTASTIC_CORPUS` says.
pub const DIR: &str = ".proptastic/corpus";

/// An entry's first line: the format and its major version.
pub const HEADER: &str = "proptastic.corpus/v1";

/// A directory's description of its property.
pub const DESCRIPTION: &str = "property.txt";

/// One property's directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kept {
    /// The property's directory, under the corpus directory.
    pub dir: PathBuf,
    /// What `property.txt` says, `None` when there's none.
    pub property: Option<Description>,
    /// Its entries, in the order the library replays them: fewer choices first, then smaller.
    pub entries: Vec<Entry>,
}

/// `property.txt`: the property's key, its domains' fingerprint and their shape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Description {
    /// The property's key, which names its directory: its own `.id`, `id.` first, or its class and
    /// signature.
    pub key: String,
    /// The fingerprint of the property's domains, as [`fingerprint`] works it out from `shape`.
    pub domain: String,
    /// The domains' shape, as the manifest's `domains` gives it.
    pub shape: String,
}

/// One input kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Its file's name without `.txt`: 16 hex digits of the hash of its `choices=` line.
    pub hash: String,
    /// The choices that replay the input.
    pub choices: Choices,
    /// The fingerprint of the domains it was found under; empty in an entry from before them.
    pub domain: String,
    /// The input as the failure printed it, for a person; empty when the file has none.
    pub input: String,
}

impl Entry {
    /// Whether the property's domains, whose fingerprint is now `fingerprint`, have changed since
    /// this entry was found or last caught something.
    pub fn stale_under(&self, fingerprint: &str) -> bool {
        self.domain != fingerprint
    }
}

/// The directory of the property whose corpus key is `key`, under the corpus `root`: its
/// [`crate::name`], safe on every system and no other key's.
pub fn dir(root: &Path, key: &str) -> PathBuf {
    root.join(crate::name(key))
}

/// The fingerprint of domains of `shape`, as the manifest's `domains` gives it: the first 16 hex
/// digits of the SHA-256 of `proptastic.domains/v1 ` and the shape.
pub fn fingerprint(shape: &str) -> String {
    hex16(&format!("proptastic.domains/v1 {shape}"))
}

/// An entry's name, without `.txt`: the first 16 hex digits of the SHA-256 of its `choices=` line,
/// the choices' text as written (`counterexamples.corpusNames` in the contract). A name is read
/// from its file, never worked out again, so this is for an entry being saved.
pub fn hash(choices: &Choices) -> String {
    hex16(&format!("choices={}", choices.text()))
}

fn hex16(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .take(8)
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Every property's directory under the corpus `root`, in order of their names; none when there's
/// no corpus.
///
/// # Errors
///
/// When a directory under `root` can't be listed, or a description there can't be read.
pub fn read(root: &Path) -> Result<Vec<Kept>, Error> {
    crate::no_file_above(root)?;
    let entries = match std::fs::read_dir(root) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(Error::new(root, error.to_string())),
    };
    let mut dirs: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    dirs.sort();
    dirs.iter().map(|dir| read_kept(dir)).collect()
}

/// The property's directory `dir`: its description and its entries. A file that isn't an entry,
/// half-written or foreign, is left out, as the library leaves it out.
///
/// # Errors
///
/// When `dir` can't be listed, or its description can't be read.
pub fn read_kept(dir: &Path) -> Result<Kept, Error> {
    let property = crate::read_if_there(&dir.join(DESCRIPTION))?.map(|text| describe_text(&text));
    let mut entries = Vec::new();
    for file in crate::files_in(dir, "txt")? {
        let Some(hash) = file.file_stem().and_then(|stem| stem.to_str()) else {
            continue;
        };
        if hash == "property" {
            continue;
        }
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        if let Some(entry) = entry(hash, &text) {
            entries.push(entry);
        }
    }
    entries.sort_by(|a, b| shortlex(&a.choices, &b.choices).then_with(|| a.hash.cmp(&b.hash)));
    Ok(Kept {
        dir: dir.to_path_buf(),
        property,
        entries,
    })
}

/// An entry file's text, `None` when it holds no choices it can read: none, or choices that break
/// their grammar ([`crate::choices`]). A carriage return before a line feed is taken.
pub fn entry(hash: &str, text: &str) -> Option<Entry> {
    let field = |name: &str| {
        text.lines()
            .map(|line| line.strip_suffix('\r').unwrap_or(line))
            .find_map(|line| line.strip_prefix(name))
    };
    let choices = Choices::parse(field("choices=")?).ok()?;
    Some(Entry {
        hash: hash.to_string(),
        choices,
        domain: field("domain=").unwrap_or_default().trim().to_string(),
        input: field("input=")
            .unwrap_or_default()
            .trim()
            .replace("\\n", "\n"),
    })
}

/// Writes `property.txt` in the property's directory `dir`, unless it already says this: the key,
/// the domains' fingerprint and their shape.
///
/// # Errors
///
/// When the file or its directory can't be written, naming the file and what's wrong.
pub fn describe(dir: &Path, key: &str, fingerprint: &str, shape: &str) -> Result<(), Error> {
    let file = dir.join(DESCRIPTION);
    let said = format!("key={key}\ndomain={fingerprint}\nshape={shape}\n");
    if crate::read_if_there(&file).ok().flatten().as_deref() == Some(said.as_str()) {
        return Ok(());
    }
    crate::replace(&file, &said)
}

/// An entry file's text: the header, its choices as a writer writes them, the fingerprint of the
/// domains it was found under, and the input as the failure printed it, each line break `\n`.
pub fn entry_text(choices: &Choices, input: &str, fingerprint: &str) -> String {
    let input = input.replace('\n', "\\n");
    format!("{HEADER}\nchoices={choices}\ndomain={fingerprint}\ninput={input}\n")
}

/// Adds an input found under domains with `fingerprint` to the property's directory `dir`, unless
/// it's there already under it. One there under another fingerprint, stale, is written again under
/// this one: it has earned its place under the domains as they are. A file of its name that isn't
/// an entry is left as it is. Whether it was new or re-stamped.
///
/// # Errors
///
/// When the file or its directory can't be written, naming the file and what's wrong.
pub fn add(dir: &Path, choices: &Choices, input: &str, fingerprint: &str) -> Result<bool, Error> {
    let hash = hash(choices);
    let file = dir.join(format!("{hash}.txt"));
    if let Some(text) = crate::read_if_there(&file)? {
        let fresh = entry(&hash, &text).is_none_or(|there| !there.stale_under(fingerprint));
        if fresh {
            return Ok(false);
        }
    }
    crate::replace(&file, &entry_text(choices, input, fingerprint))?;
    Ok(true)
}

/// Writes `entry`, in the property's directory `dir`, again under `fingerprint`, the rest of it as
/// it was: its choices still decode the same under domains that changed in some other way, so it's
/// still the input it was.
///
/// # Errors
///
/// When the file or its directory can't be written, naming the file and what's wrong.
pub fn rekey(dir: &Path, entry: &Entry, fingerprint: &str) -> Result<(), Error> {
    let file = dir.join(format!("{}.txt", entry.hash));
    let text =
        std::fs::read_to_string(&file).map_err(|error| Error::new(&file, error.to_string()))?;
    let mut lines: Vec<&str> = text
        .lines()
        .filter(|line| !line.starts_with("domain="))
        .collect();
    let after_choices = lines
        .iter()
        .position(|line| line.starts_with("choices="))
        .map_or(lines.len(), |at| at + 1);
    let domain = format!("domain={fingerprint}");
    lines.insert(after_choices, &domain);
    crate::replace(&file, &format!("{}\n", lines.join("\n")))
}

/// What a mutant did against one entry, as mutastic's record says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Against {
    /// The entry failed the property: it caught the mutant.
    Caught,
    /// The entry passed the property: the mutant survived it.
    Passed,
    /// An assumption threw the entry away.
    Discarded,
}

/// A line of mutastic's record, `PROPTASTIC_CORPUS_MATRIX`, which `corpus --prune` keeps a minimal
/// cover from: tab-separated, the property's key, the entry's hash, the mutant, how it fared, and
/// whether the entry is `stale` or `fresh` under `fingerprint`, then a line feed.
pub fn measured(
    key: &str,
    entry: &Entry,
    mutant: &str,
    against: Against,
    fingerprint: &str,
) -> String {
    let against = match against {
        Against::Caught => "caught",
        Against::Passed => "passed",
        Against::Discarded => "discarded",
    };
    let stale = if entry.stale_under(fingerprint) {
        "stale"
    } else {
        "fresh"
    };
    format!("{key}\t{}\t{mutant}\t{against}\t{stale}\n", entry.hash)
}

/// Appends `lines` to mutastic's record `file`, in one write, so processes appending at once never
/// interleave their lines.
///
/// # Errors
///
/// When the file or its directory can't be written, naming the file and what's wrong.
pub fn append(file: &Path, lines: &str) -> Result<(), Error> {
    use std::io::Write;
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(file)
        .and_then(|mut open| open.write_all(lines.as_bytes()))
        .map_err(|error| Error::new(file, error.to_string()))
}

fn describe_text(text: &str) -> Description {
    let field = |name: &str| {
        text.lines()
            .find_map(|line| line.strip_prefix(name))
            .unwrap_or_default()
            .to_string()
    };
    Description {
        key: field("key="),
        domain: field("domain="),
        shape: field("shape="),
    }
}

/// Fewer choices first, then the lower value at the first place they differ.
fn shortlex(a: &Choices, b: &Choices) -> std::cmp::Ordering {
    let values = |choices: &Choices| -> Vec<u64> {
        choices
            .choices()
            .iter()
            .map(|choice| choice.value)
            .collect()
    };
    a.len()
        .cmp(&b.len())
        .then_with(|| values(a).cmp(&values(b)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entry_is_read_from_its_file() {
        let text = "proptastic.corpus/v1\nchoices=1/1 124/255 0/1\ndomain=3f1c\ninput=a\\nb\n";
        let entry = entry("246d", text).unwrap();
        assert_eq!(entry.choices.len(), 3);
        assert_eq!(entry.input, "a\nb");
        assert!(!entry.stale_under("3f1c"));
        assert!(entry.stale_under("0000"));
        let bare = super::entry("x", "choices=\n").unwrap();
        assert_eq!((bare.domain.as_str(), bare.input.as_str()), ("", ""));
        assert_eq!(super::entry("x", "domain=1\n"), None);
        assert_eq!(super::entry("x", "choices=a\n"), None);
        assert_eq!(super::entry("x", "choices= 0/1\n"), None);
        let crlf = super::entry("x", "choices=0/1\r\ndomain=3f1c\r\n").unwrap();
        assert_eq!((crlf.choices.text(), crlf.domain.as_str()), ("0/1", "3f1c"));
    }

    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("proptastic-keeping-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join(".proptastic").join("corpus").join("id.k-12345678")
    }

    fn remove(dir: &Path) {
        std::fs::remove_dir_all(dir.ancestors().nth(3).unwrap()).unwrap();
    }

    fn choices(text: &str) -> Choices {
        Choices::parse(text).unwrap()
    }

    #[test]
    fn an_entry_is_written_as_it_is_read() {
        let text = entry_text(&choices("1/1 124"), "xs = [124]\nys = []", "3f1c");
        assert_eq!(
            text,
            "proptastic.corpus/v1\nchoices=1/1 124/18446744073709551615\ndomain=3f1c\ninput=xs = \
             [124]\\nys = []\n"
        );
        let read = entry("h", &text).unwrap();
        assert_eq!(read.input, "xs = [124]\nys = []");
        assert_eq!(read.domain, "3f1c");
    }

    #[test]
    fn an_input_is_added_once_and_re_stamped_when_stale() {
        let dir = scratch("added");
        let found = choices("1/1 124/255 0/1");
        assert_eq!(add(&dir, &found, "xs = [124]", "aaaa"), Ok(true));
        let file = dir.join(format!("{}.txt", hash(&found)));
        assert!(file.is_file());
        let gitignore = dir.ancestors().nth(2).unwrap().join(".gitignore");
        assert_eq!(
            std::fs::read_to_string(gitignore).unwrap(),
            crate::folder::GITIGNORE
        );
        assert_eq!(add(&dir, &found, "xs = [124]", "aaaa"), Ok(false));
        assert_eq!(add(&dir, &found, "xs = [0]", "bbbb"), Ok(true));
        let kept = read_kept(&dir).unwrap();
        assert_eq!(kept.entries.len(), 1);
        assert_eq!(kept.entries[0].domain, "bbbb");
        assert_eq!(kept.entries[0].input, "xs = [0]");
        std::fs::write(&file, "half an entry").unwrap();
        assert_eq!(add(&dir, &found, "xs = [124]", "cccc"), Ok(false));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "half an entry");
        std::fs::remove_file(&file).unwrap();
        std::fs::create_dir_all(&file).unwrap();
        assert_eq!(add(&dir, &found, "", "cccc").unwrap_err().file, file);
        remove(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn an_input_that_can_t_be_written_is_an_error() {
        use std::os::unix::fs::PermissionsExt;
        let dir = scratch("read-only");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();
        let error = add(&dir, &choices("0/1"), "", "aaaa").unwrap_err();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(
            error.file,
            dir.join(format!("{}.txt", hash(&choices("0/1"))))
        );
        remove(&dir);
    }

    #[test]
    fn a_description_that_can_t_be_read_is_an_error() {
        let dir = scratch("unreadable");
        std::fs::create_dir_all(dir.join(DESCRIPTION)).unwrap();
        assert_eq!(read_kept(&dir).unwrap_err().file, dir.join(DESCRIPTION));
        remove(&dir);
    }

    #[test]
    fn a_rekeyed_entry_keeps_all_but_its_fingerprint() {
        let dir = scratch("rekeyed");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("e.txt");
        std::fs::write(
            &file,
            "proptastic.corpus/v1\r\nchoices=0/1\r\ndomain=old\r\ninput=x\r\n",
        )
        .unwrap();
        let stale = entry("e", &std::fs::read_to_string(&file).unwrap()).unwrap();
        rekey(&dir, &stale, "new").unwrap();
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            "proptastic.corpus/v1\nchoices=0/1\ndomain=new\ninput=x\n"
        );
        std::fs::write(&file, "input=x\nchoices=0/1").unwrap();
        rekey(&dir, &stale, "new").unwrap();
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            "input=x\nchoices=0/1\ndomain=new\n"
        );
        std::fs::write(&file, "").unwrap();
        rekey(&dir, &stale, "new").unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "domain=new\n");
        std::fs::remove_file(&file).unwrap();
        assert_eq!(rekey(&dir, &stale, "new").unwrap_err().file, file);
        remove(&dir);
    }

    #[test]
    fn a_mutant_s_record_is_a_tab_separated_line_an_entry() {
        let fresh = entry("246d", "choices=0/1\ndomain=3f1c\n").unwrap();
        assert_eq!(
            measured("id.k", &fresh, "m1234abcd", Against::Caught, "3f1c"),
            "id.k\t246d\tm1234abcd\tcaught\tfresh\n"
        );
        assert_eq!(
            measured("id.k", &fresh, "m1", Against::Passed, "0000"),
            "id.k\t246d\tm1\tpassed\tstale\n"
        );
        assert_eq!(
            measured("id.k", &fresh, "m1", Against::Discarded, "3f1c"),
            "id.k\t246d\tm1\tdiscarded\tfresh\n"
        );
        let dir = scratch("matrix");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("matrix.tsv");
        append(&file, "a\n").unwrap();
        append(&file, "b\tc\n").unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "a\nb\tc\n");
        assert_eq!(append(&dir, "a\n").unwrap_err().file, dir);
        remove(&dir);
    }

    #[test]
    fn a_directory_is_named_by_its_key() {
        assert_eq!(
            dir(Path::new("c"), "com.example.A#b(int)"),
            Path::new("c/com.example.A_b_int_-5561a283")
        );
    }

    #[test]
    fn entries_come_shortest_first_then_smallest() {
        let root = std::env::temp_dir().join(format!("proptastic-corpus-{}", std::process::id()));
        let kept = root.join("id.k");
        std::fs::create_dir_all(&kept).unwrap();
        for (name, choices) in [("a", "5/9"), ("b", "1/9 1/9"), ("c", "2/9"), ("d", "2/9")] {
            std::fs::write(
                kept.join(format!("{name}.txt")),
                format!("choices={choices}\n"),
            )
            .unwrap();
        }
        std::fs::write(kept.join("half.txt"), "proptastic.corpus/v1\n").unwrap();
        std::fs::write(kept.join("e.tmp"), "choices=0/1\n").unwrap();
        std::fs::write(root.join("stray.txt"), "").unwrap();
        let read = read(&root).unwrap();
        assert_eq!(read.len(), 1);
        assert_eq!(read[0].property, None);
        let order: Vec<&str> = read[0].entries.iter().map(|e| e.hash.as_str()).collect();
        assert_eq!(order, ["c", "d", "a", "b"]);
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(super::read(&root).unwrap(), vec![]);
        std::fs::write(&root, "a file where the corpus should be").unwrap();
        assert!(super::read(&root).is_err());
        let under_it = root.join("below");
        assert_eq!(
            super::read(&under_it).unwrap_err().problem,
            format!("can't be a directory: {} is a file", root.display())
        );
        std::fs::remove_file(&root).unwrap();
    }

    /// The tests that start a process or wait on the clock: the end-to-end tier.
    mod e2e;
}
