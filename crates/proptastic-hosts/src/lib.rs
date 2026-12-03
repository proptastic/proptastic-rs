//! How proptastic's CLI runs a project's tests: through the build's own test runner, the host,
//! which no other crate knows. A host says where each module keeps proptastic's files, writes the
//! command that runs every test or only the properties chosen, forced to run when the build would
//! call the tests up to date, and runs it with the settings as `PROPTASTIC_*` variables, the one
//! channel every host passes on to its tests (the contract's decisions 49 and 50).
//!
//! - [`gradle`]: Gradle, `./gradlew test --rerun`, a property by `--tests 'Class.method'`.
//! - [`process`]: the command run, its output shown or kept, and how it exited.
//!
//! Maven comes next, as its own module beside Gradle's.

use std::path::{Path, PathBuf};

pub mod gradle;
pub mod process;

/// A module of the build with proptastic's files: where it is, where proptastic writes for it,
/// and the build's name for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Module {
    /// Its directory.
    pub dir: PathBuf,
    /// proptastic's directory for it, where the manifest, the events and counterexamples are:
    /// `build/proptastic` under Gradle, or `PROPTASTIC_DIR`.
    pub files: PathBuf,
    /// The build's name for it: Gradle's project path, `:core`, or `:` for the build's root.
    pub path: String,
}

/// A command a host runs: its program, the words after it, and the directory it runs in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invocation {
    /// The program and any words before its arguments: `/work/shop/gradlew`, or `sh` and the
    /// wrapper when it isn't executable, or `gradle` from the PATH.
    pub program: Vec<String>,
    /// The words after it.
    pub args: Vec<String>,
    /// Where it runs.
    pub dir: PathBuf,
}

impl Invocation {
    /// The command as a person types it from `here`: the wrapper as `./gradlew` from its own
    /// directory, else by its path from `here`; `-p` and the directory it runs in when that isn't
    /// `here`; each word quoted for a shell where it needs it.
    pub fn shown(&self, here: &Path) -> String {
        let mut words: Vec<String> = Vec::new();
        let (last, before) = match self.program.split_last() {
            Some((last, before)) => (last.as_str(), before),
            None => ("", &[][..]),
        };
        words.extend(before.iter().map(|word| quoted(word)));
        let program = Path::new(last);
        if program.is_absolute() {
            words.push(quoted(&from(here, program, true)));
        } else {
            words.push(quoted(last));
        }
        if self.dir != here {
            words.push("-p".to_string());
            words.push(quoted(&from(here, &self.dir, false)));
        }
        words.extend(self.args.iter().map(|word| quoted(word)));
        words.join(" ")
    }
}

/// `path` as typed from `here`: relative when it's under `here` (`./gradlew` for a program in
/// `here` itself, which a shell needs to run it), else as it is.
fn from(here: &Path, path: &Path, program: bool) -> String {
    match path.strip_prefix(here) {
        Ok(inside) if inside.as_os_str().is_empty() => ".".to_string(),
        Ok(inside) if program && inside.components().count() == 1 => {
            format!("./{}", inside.display())
        }
        Ok(inside) => inside.display().to_string(),
        Err(_) => path.display().to_string(),
    }
}

/// `word` as a shell reads it as one word: as it is when it's plain, else in single quotes, which
/// run nothing in them, a quote in it closed, escaped and opened again.
pub fn quoted(word: &str) -> String {
    let plain = !word.is_empty()
        && word
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_./:@%+=,-".contains(c));
    if plain {
        word.to_string()
    } else {
        format!("'{}'", word.replace('\'', r"'\''"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_is_quoted_only_when_a_shell_would_split_or_read_it() {
        assert_eq!(quoted("SortTest.sortKeepsSize"), "SortTest.sortKeepsSize");
        assert_eq!(quoted("--only=A#b()"), "'--only=A#b()'");
        assert_eq!(quoted("it's"), r"'it'\''s'");
        assert_eq!(quoted(""), "''");
    }

    #[test]
    fn a_command_is_shown_as_typed_from_where_the_person_is() {
        let run = Invocation {
            program: vec!["/work/shop/gradlew".into()],
            args: vec!["test".into(), "--tests".into(), "A.b c".into()],
            dir: PathBuf::from("/work/shop"),
        };
        assert_eq!(
            run.shown(Path::new("/work/shop")),
            "./gradlew test --tests 'A.b c'"
        );
        assert_eq!(
            run.shown(Path::new("/work")),
            "shop/gradlew -p shop test --tests 'A.b c'"
        );
        assert_eq!(
            run.shown(Path::new("/elsewhere")),
            "/work/shop/gradlew -p /work/shop test --tests 'A.b c'"
        );
        let unexecutable = Invocation {
            program: vec!["sh".into(), "/work/shop/gradlew".into()],
            args: vec![],
            dir: PathBuf::from("/work/shop/app"),
        };
        assert_eq!(
            unexecutable.shown(Path::new("/work/shop/app")),
            "sh /work/shop/gradlew"
        );
        let on_path = Invocation {
            program: vec!["gradle".into()],
            args: vec!["test".into()],
            dir: PathBuf::from("/work"),
        };
        assert_eq!(on_path.shown(Path::new("/work")), "gradle test");
    }
}
