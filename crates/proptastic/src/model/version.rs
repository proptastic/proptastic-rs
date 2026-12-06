//! Which version of a Lean model a property followed, when its first line gives none (decision 37):
//! its Lake package's `version`, else `sha256:` and the first 8 hex digits of a SHA-256 over its
//! sources, which changes whenever they do. The sources are each `.lean` file outside `.lake`, the
//! lakefile, `lean-toolchain` and `lake-manifest.json`, each as its path from the project, with
//! `/`, then its bytes, in path order, as Java hashes them.

use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

/// The files beside the `.lean` ones that make a Lake project's sources.
const NAMED: [&str; 4] = [
    "lakefile.toml",
    "lakefile.lean",
    "lean-toolchain",
    "lake-manifest.json",
];

/// How many of the hash's hex digits a version shows.
const SHOWN_DIGITS: usize = 8;

/// A Lake project's version: its package's `version`, else a hash of its sources. None when
/// there's no lakefile there to read.
pub(crate) fn lake(project: &Path) -> Option<String> {
    let toml = std::fs::read_to_string(project.join("lakefile.toml"));
    let lean = std::fs::read_to_string(project.join("lakefile.lean"));
    let given = match (&toml, &lean) {
        (Ok(toml), _) => from_toml(toml),
        (Err(_), Ok(lean)) => from_lean(lean),
        (Err(_), Err(_)) => return None,
    };
    given.or_else(|| Some(hash(project, &sources(project))))
}

/// `version = "0.1.0"` at the start of a line of a lakefile.toml, before its first table, where
/// the package's own settings are.
pub(crate) fn from_toml(text: &str) -> Option<String> {
    text.lines()
        .take_while(|line| !line.starts_with('['))
        .find_map(|line| {
            let rest = line.strip_prefix("version")?.trim_start();
            quoted(rest.strip_prefix('=')?.trim_start())
        })
}

/// `version := v!"0.1.0"` in a lakefile.lean, `version` a word of its own.
pub(crate) fn from_lean(text: &str) -> Option<String> {
    text.match_indices("version").find_map(|(at, _)| {
        let word = !text[..at]
            .chars()
            .next_back()
            .is_some_and(|c| c.is_alphanumeric() || c == '_');
        let rest = text[at + "version".len()..].trim_start();
        let given = rest.strip_prefix(":=")?.trim_start().strip_prefix("v!")?;
        quoted(given).filter(|_| word)
    })
}

/// The text between a leading `"` and the next, when there is some.
fn quoted(text: &str) -> Option<String> {
    let inside = text.strip_prefix('"')?;
    let (version, _) = inside.split_once('"')?;
    (!version.is_empty()).then(|| version.to_string())
}

/// Each source of the Lake project at `project`, outside `.lake`, in no order.
fn sources(project: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut waiting = vec![project.to_path_buf()];
    while let Some(directory) = waiting.pop() {
        // A directory gone since it was found has nothing in it.
        for entry in std::fs::read_dir(&directory)
            .into_iter()
            .flatten()
            .flatten()
        {
            let path = entry.path();
            if path.file_name().is_some_and(|name| name == ".lake") {
                continue;
            }
            if path.is_dir() {
                waiting.push(path);
            } else if is_source(&path) {
                found.push(path);
            }
        }
    }
    found
}

/// Whether `file` is one of a Lake project's sources: a `.lean` file, or one of [`NAMED`].
fn is_source(file: &Path) -> bool {
    let lean = file
        .extension()
        .is_some_and(|extension| extension == "lean");
    let named = file
        .file_name()
        .is_some_and(|name| NAMED.iter().any(|named| name == *named));
    lean || named
}

/// `sha256:954f65bb`: each file's path from `root` and its bytes, in path order.
pub(crate) fn hash(root: &Path, files: &[PathBuf]) -> String {
    let mut named: Vec<(String, &PathBuf)> = files
        .iter()
        .map(|file| (relative(root, file), file))
        .collect();
    named.sort();
    let mut digest = Sha256::new();
    for (path, file) in named {
        digest.update(path.as_bytes());
        digest.update(std::fs::read(file).unwrap_or_default());
    }
    let hex: String = digest
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!("sha256:{}", &hex[..SHOWN_DIGITS])
}

/// `file`'s path from `root`, its parts joined by `/` on every system, so the hash is the same.
fn relative(root: &Path, file: &Path) -> String {
    let inside = file.strip_prefix(root).unwrap_or(file);
    let parts: Vec<String> = inside
        .iter()
        .map(|part| part.to_string_lossy().into_owned())
        .collect();
    parts.join("/")
}
