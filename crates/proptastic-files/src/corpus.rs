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
    pub dir: PathBuf,
    /// What `property.txt` says, `None` when there's none.
    pub property: Option<Description>,
    /// Its entries, in the order the library replays them: fewer choices first, then smaller.
    pub entries: Vec<Entry>,
}

/// `property.txt`: the property's key, its domains' fingerprint and their shape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Description {
    pub key: String,
    pub domain: String,
    pub shape: String,
}

/// One input kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Its file's name without `.txt`: 16 hex digits of the hash of its `choices=` line.
    pub hash: String,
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
pub fn read_kept(dir: &Path) -> Result<Kept, Error> {
    let property = crate::read_if_there(&dir.join(DESCRIPTION))?.map(|text| describe(&text));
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

fn describe(text: &str) -> Description {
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
}
