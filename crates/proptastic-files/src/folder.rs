//! The project's `.proptastic/` folder, where the corpus, the proposals and a search's kept inputs
//! go. The first time the CLI or the library makes it, it writes a `.gitignore` there leaving out
//! `fuzz/`, a search's working inputs, and `corpus/`, a cache, so neither is committed by accident;
//! the proposals stay where git sees them. A `.gitignore` already there is never touched, and a
//! folder that exists gets none: a person who deleted it meant to (decisions 97, 175). The Java
//! library writes the same file, byte for byte, the contract's `gitignore` store's text.

use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// The folder's name.
pub const NAME: &str = ".proptastic";

/// What the `.gitignore` says.
pub const GITIGNORE: &str = "\
# Written by proptastic when it made this folder. It's yours: edit or delete it.
# fuzz/ holds the inputs a search kept to start the next one from: a cache.
# corpus/ is a cache too, so it isn't committed: machines each grow their own.
# Remove its line to commit it. proposals.yaml is meant to be seen by git.
fuzz/
corpus/
";

/// Makes `dir` and the folders above it, as [`std::fs::create_dir_all`] does; when one of them is
/// a `.proptastic` folder this makes, it gets the `.gitignore`.
///
/// # Errors
///
/// When `dir` can't be made; a `.gitignore` that can't be written is no error.
pub fn create_dir_all(dir: &Path) -> io::Result<()> {
    let made = home(dir).filter(|home| !home.is_dir());
    std::fs::create_dir_all(dir)?;
    if let Some(home) = made {
        ignore_fuzz(&home);
    }
    Ok(())
}

/// `dir`, or the nearest folder above it, named `.proptastic`.
fn home(dir: &Path) -> Option<PathBuf> {
    dir.ancestors()
        .find(|at| at.file_name().is_some_and(|name| name == NAME))
        .map(Path::to_path_buf)
}

/// Writes the `.gitignore` in `home`, unless one is there, as another process's may be.
fn ignore_fuzz(home: &Path) {
    // one already there, or one that can't be written, never stops the command
    let _ = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(home.join(".gitignore"))
        .and_then(|mut file| file.write_all(GITIGNORE.as_bytes()));
}

#[cfg(test)]
mod tests {
    use super::*;

    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

    /// A fresh, empty directory standing for a project.
    fn project() -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "proptastic-folder-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn making_the_folder_writes_the_gitignore() {
        let project = project();
        let corpus = project.join(".proptastic/corpus/a-1234abcd");
        create_dir_all(&corpus).unwrap();
        assert!(corpus.is_dir());
        let written = std::fs::read_to_string(project.join(".proptastic/.gitignore"));
        assert_eq!(written.unwrap(), GITIGNORE);
    }

    #[test]
    fn a_folder_there_already_gets_none_and_one_there_is_never_touched() {
        let project = project();
        let home = project.join(NAME);
        std::fs::create_dir_all(&home).unwrap();
        create_dir_all(&home.join("corpus/x")).unwrap();
        assert!(!home.join(".gitignore").exists());
        std::fs::remove_dir_all(&home).unwrap();
        std::fs::create_dir_all(&home).unwrap();
        std::fs::write(home.join(".gitignore"), "corpus/\n").unwrap();
        ignore_fuzz(&home);
        let kept = std::fs::read_to_string(home.join(".gitignore")).unwrap();
        assert_eq!(kept, "corpus/\n");
    }

    #[test]
    fn a_folder_that_cant_be_made_is_an_error_and_writes_nothing() {
        let project = project();
        std::fs::write(project.join("taken"), "a file, not a folder").unwrap();
        let under = project.join("taken/.proptastic/corpus");
        assert!(create_dir_all(&under).is_err());
        assert!(!project.join("taken/.proptastic/.gitignore").exists());
    }

    #[test]
    fn a_folder_elsewhere_gets_none() {
        let project = project();
        create_dir_all(&project.join("my-corpus/x")).unwrap();
        assert!(!project.join("my-corpus/.gitignore").exists());
        assert!(!project.join(".gitignore").exists());
    }
}
