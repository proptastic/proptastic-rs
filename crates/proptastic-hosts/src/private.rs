//! A directory only this person can read or write, for a file handed to a build tool: Gradle runs
//! the init script it's given, and fuzz runs what's on the class path Maven writes. The temporary
//! directory is everyone's on a shared machine, so a file there under a name another account can
//! guess is one it can put there first, and have run as this person.

use std::hash::{BuildHasher, Hasher};
use std::io::{Error, ErrorKind};
use std::path::{Path, PathBuf};

/// How many names are tried before giving up: one that's taken is never used.
const NAMES: usize = 16;

/// A new directory, deleted with what's in it when it's dropped.
#[derive(Debug)]
pub(crate) struct Private {
    path: PathBuf,
}

impl Private {
    /// A new directory under `temp`, the system's temporary one but in tests, or why there's none.
    pub(crate) fn under(temp: &Path) -> Result<Private, String> {
        Private::made(temp, unguessed)
            .map_err(|error| format!("couldn't make a temporary directory: {error}"))
    }

    /// A new directory under `parent`, by the first of the names `name` gives that isn't taken.
    fn made(parent: &Path, mut name: impl FnMut() -> String) -> std::io::Result<Private> {
        for _ in 0..NAMES {
            let path = parent.join(name());
            match create(&path) {
                Ok(()) => return Ok(Private { path }),
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
        }
        Err(Error::new(
            ErrorKind::AlreadyExists,
            format!("no new directory could be made in {}", parent.display()),
        ))
    }

    /// The path of the file `name` in it.
    pub(crate) fn file(&self, name: &str) -> PathBuf {
        self.path.join(name)
    }
}

impl Drop for Private {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.path).ok();
    }
}

/// A name another account can't guess: std's hasher keys are random.
fn unguessed() -> String {
    let drawn = std::collections::hash_map::RandomState::new()
        .build_hasher()
        .finish();
    format!("proptastic-{}-{drawn:016x}", std::process::id())
}

/// Makes the directory `path`, this person's alone, and fails when anything is there already, a
/// link included.
fn create(path: &Path) -> std::io::Result<()> {
    #[cfg_attr(not(unix), expect(unused_mut, reason = "only Unix has a mode to set"))]
    let mut builder = std::fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn new() -> Private {
        Private::under(&std::env::temp_dir()).unwrap()
    }

    #[test]
    fn a_name_thats_taken_is_never_used() {
        let parent = new();
        let taken = parent.file("taken");
        std::fs::create_dir(&taken).unwrap();
        std::fs::write(taken.join("theirs"), "").unwrap();
        let mut names = ["taken", "free"].into_iter().map(str::to_string);
        let made = Private::made(&parent.path, || names.next().unwrap()).unwrap();
        assert_eq!(made.path, parent.file("free"));
        let mut tried = 0;
        let refused = Private::made(&parent.path, || {
            tried += 1;
            "taken".to_string()
        });
        assert_eq!(refused.unwrap_err().kind(), ErrorKind::AlreadyExists);
        assert_eq!(tried, NAMES);
        assert!(taken.join("theirs").is_file());
        let nowhere = parent.file("nowhere");
        let missing = Private::made(&nowhere, unguessed).unwrap_err();
        assert_eq!(missing.kind(), ErrorKind::NotFound);
    }

    #[test]
    fn it_goes_with_what_is_in_it_and_no_two_are_one() {
        let (one, other) = (new(), new());
        assert_ne!(one.path, other.path);
        std::fs::write(one.file("a.gradle"), "").unwrap();
        let path = one.path.clone();
        drop(one);
        assert!(!path.exists());
        assert!(other.path.is_dir());
    }

    #[cfg(unix)]
    #[test]
    fn only_this_person_can_open_it_and_a_link_is_never_followed() {
        use std::os::unix::fs::PermissionsExt;
        let parent = new();
        let mode = std::fs::metadata(&parent.path)
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o700);
        let theirs = parent.file("theirs");
        std::fs::create_dir(&theirs).unwrap();
        std::os::unix::fs::symlink(&theirs, parent.file("link")).unwrap();
        let refused = Private::made(&parent.path, || "link".to_string()).unwrap_err();
        assert_eq!(refused.kind(), ErrorKind::AlreadyExists);
    }
}
