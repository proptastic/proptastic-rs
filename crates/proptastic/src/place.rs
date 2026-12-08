//! Where proptastic's directory is (the `files` binding, E4): `PROPTASTIC_DIR`, else
//! `target/proptastic` in the workspace's target directory, where the CLI reads the manifest, the
//! events and the counterexamples.
//!
//! A test isn't told the target directory, so it's found:
//!
//! - `CARGO_TARGET_DIR`, when it's set to a whole path. One relative to where cargo was run can't
//!   be placed from a test, which runs in its package's directory, so the binary's path says it.
//! - The test binary's path. Cargo marks its target directory with `CACHEDIR.TAG`, and a test
//!   binary is under it: `target/<profile>/deps/…`, `target/<triple>/<profile>/deps/…`, or, as
//!   newer cargo lays out its build directory, `target/<profile>/build/<package>/<hash>/out/…`. In
//!   a target directory without the mark, older than it or made before cargo ran in it, as a
//!   mounted volume is, it's the directory two above `deps`, or above that `build`. Newer cargo
//!   marks `target/<triple>` too, so a marked directory in a marked one is a part of it unless
//!   it's a target directory of its own, as cargo-llvm-cov's `target/llvm-cov-target` is: one
//!   with `.rustc_info.json`, where cargo keeps what it knows of rustc.
//! - For a binary elsewhere, as rustdoc builds a doctest, the nearest directory above the one it
//!   runs in that holds a marked `target`.
//! - Else `target` in the directory it runs in.

use std::path::{Path, PathBuf};

/// The file cargo marks its target directory with.
const MARK: &str = "CACHEDIR.TAG";

/// The file cargo keeps at a target directory's root, and not in `<triple>` inside it.
const RUSTC_INFO: &str = ".rustc_info.json";

/// proptastic's directory: `said`, `PROPTASTIC_DIR`, else `proptastic` in the target directory
/// found from this process.
pub(crate) fn proptastic_dir(said: Option<&Path>) -> PathBuf {
    match said {
        Some(dir) => dir.to_path_buf(),
        None => target_dir(&Found {
            cargo_target_dir: std::env::var_os("CARGO_TARGET_DIR").map(PathBuf::from),
            binary: std::env::current_exe().ok(),
            here: std::env::current_dir().ok(),
        })
        .join("proptastic"),
    }
}

/// What a test can see of where it runs.
pub(crate) struct Found {
    pub cargo_target_dir: Option<PathBuf>,
    /// The test binary's path.
    pub binary: Option<PathBuf>,
    /// The directory the test runs in.
    pub here: Option<PathBuf>,
}

/// The workspace's target directory, as the module's notes say it's found.
pub(crate) fn target_dir(found: &Found) -> PathBuf {
    let set = found
        .cargo_target_dir
        .clone()
        .filter(|dir| dir.is_absolute());
    set.or_else(|| found.binary.as_deref().and_then(above_binary))
        .or_else(|| found.here.as_deref().and_then(above_here))
        .unwrap_or_else(|| PathBuf::from("target"))
}

/// The target directory a binary is in: the nearest marked one above it, or the marked one that
/// holds that when it's a part of it, as `target/<triple>` is of `target`; else the one two above
/// its `deps`, or its `build/<package>/<hash>/out`.
fn above_binary(binary: &Path) -> Option<PathBuf> {
    let is_marked = |dir: &Path| dir.join(MARK).is_file();
    let is_a_part =
        |dir: &Path| !dir.join(RUSTC_INFO).is_file() && dir.parent().is_some_and(&is_marked);
    let nearest = binary.ancestors().find(|dir| is_marked(dir));
    let marked = nearest.and_then(|dir| dir.ancestors().find(|dir| !is_a_part(dir)));
    let named = |name: &str| {
        binary
            .ancestors()
            .find(move |dir| dir.file_name().is_some_and(|it| it == name))
    };
    let in_deps = || named("deps")?.ancestors().nth(2);
    let in_build = || {
        named("out")
            .and_then(|out| out.ancestors().nth(3))
            .filter(|build| build.file_name().is_some_and(|name| name == "build"))
            .and_then(|build| build.ancestors().nth(2))
    };
    marked
        .or_else(in_deps)
        .or_else(in_build)
        .map(Path::to_path_buf)
}

/// The marked `target` in `here` or the nearest directory above it that has one.
fn above_here(here: &Path) -> Option<PathBuf> {
    here.ancestors()
        .map(|dir| dir.join("target"))
        .find(|target| target.join(MARK).is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh directory, `layout`'s directories made in it and the marks put where it says.
    fn workspace(name: &str, layout: &[&str]) -> PathBuf {
        let root =
            std::env::temp_dir().join(format!("proptastic-place-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for path in layout {
            match path.strip_suffix(MARK) {
                Some(dir) => {
                    std::fs::create_dir_all(root.join(dir)).unwrap();
                    std::fs::write(
                        root.join(path),
                        "Signature: 8a477f597d28d172789f06886806bc55",
                    )
                    .unwrap();
                }
                None => std::fs::create_dir_all(root.join(path)).unwrap(),
            }
        }
        root
    }

    fn found(target: Option<&Path>, binary: Option<&Path>, here: Option<&Path>) -> Found {
        Found {
            cargo_target_dir: target.map(Path::to_path_buf),
            binary: binary.map(Path::to_path_buf),
            here: here.map(Path::to_path_buf),
        }
    }

    #[test]
    fn proptastic_dir_wins_over_the_target_directory() {
        assert_eq!(
            proptastic_dir(Some(Path::new("/elsewhere"))),
            Path::new("/elsewhere")
        );
        let found = proptastic_dir(None);
        assert_eq!(found.file_name().unwrap(), "proptastic");
    }

    #[test]
    fn a_whole_cargo_target_dir_wins_over_the_binary_s() {
        let root = workspace("set", &["target/CACHEDIR.TAG", "target/debug/deps"]);
        let binary = root.join("target/debug/deps/cart-0123");
        let set = root.join("shared-target");
        assert_eq!(target_dir(&found(Some(&set), Some(&binary), None)), set);
        let relative = Path::new("shared-target");
        assert_eq!(
            target_dir(&found(Some(relative), Some(&binary), None)),
            root.join("target")
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn the_binary_is_in_the_marked_target_directory() {
        let root = workspace(
            "marked",
            &[
                "target/CACHEDIR.TAG",
                "target/x86_64-unknown-linux-gnu/release/deps",
            ],
        );
        let binary = root.join("target/x86_64-unknown-linux-gnu/release/deps/cart-0123");
        assert_eq!(
            target_dir(&found(None, Some(&binary), None)),
            root.join("target")
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_marked_directory_in_the_target_directory_is_a_part_of_it() {
        let root = workspace(
            "nested",
            &[
                "target/CACHEDIR.TAG",
                "target/x86_64-unknown-linux-gnu/CACHEDIR.TAG",
                "target/x86_64-unknown-linux-gnu/debug/build/cart/0123/out",
                "target/proptastic/fuzz/CACHEDIR.TAG",
                "target/proptastic/fuzz/debug/deps",
            ],
        );
        std::fs::create_dir_all(root.join("target/llvm-cov-target/debug/deps")).unwrap();
        for of_its_own in ["target", "target/llvm-cov-target"] {
            std::fs::write(root.join(of_its_own).join(MARK), "").unwrap();
            std::fs::write(root.join(of_its_own).join(RUSTC_INFO), "{}").unwrap();
        }
        let in_a_triple =
            root.join("target/x86_64-unknown-linux-gnu/debug/build/cart/0123/out/cart");
        assert_eq!(
            target_dir(&found(None, Some(&in_a_triple), None)),
            root.join("target")
        );
        let in_one_of_its_own = root.join("target/llvm-cov-target/debug/deps/cart-0123");
        assert_eq!(
            target_dir(&found(None, Some(&in_one_of_its_own), None)),
            root.join("target/llvm-cov-target")
        );
        let in_an_unmarked_one = root.join("target/proptastic/fuzz/debug/deps/cart-0123");
        assert_eq!(
            target_dir(&found(None, Some(&in_an_unmarked_one), None)),
            root.join("target/proptastic/fuzz")
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn an_unmarked_target_directory_is_two_above_deps() {
        let root = workspace("unmarked", &["target/debug/deps"]);
        let binary = root.join("target/debug/deps/cart-0123");
        assert_eq!(
            target_dir(&found(None, Some(&binary), None)),
            root.join("target")
        );
        assert_eq!(above_binary(Path::new("deps/cart")), None);
        assert_eq!(above_binary(Path::new("rustdoctest/rust_out")), None);
        assert_eq!(
            above_binary(Path::new("debug/deps/cart")),
            Some(PathBuf::new())
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// Cargo 1.100's layout in a directory cargo didn't make, so never marked (#198).
    #[test]
    fn an_unmarked_target_directory_is_two_above_build() {
        let root = workspace("unmarked-build", &["target/debug/build/cart/0123/out"]);
        let binary = root.join("target/debug/build/cart/0123/out/cart-0123");
        assert_eq!(
            target_dir(&found(None, Some(&binary), None)),
            root.join("target")
        );
        assert_eq!(
            above_binary(Path::new("debug/build/cart/0123/out/cart")),
            Some(PathBuf::new())
        );
        assert_eq!(above_binary(Path::new("build/cart/0123/out/cart")), None);
        assert_eq!(
            above_binary(Path::new("x/debug/elsewhere/cart/0123/out/cart")),
            None
        );
        assert_eq!(above_binary(Path::new("cart/0123/out/cart")), None);
        assert_eq!(above_binary(Path::new("0123/out/cart")), None);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_doctest_s_target_directory_is_the_nearest_above_where_it_runs() {
        let root = workspace("doctest", &["target/CACHEDIR.TAG", "crates/cart/src"]);
        let binary = std::env::temp_dir().join("rustdoctest0123/rust_out");
        let here = root.join("crates/cart");
        assert_eq!(
            target_dir(&found(None, Some(&binary), Some(&here))),
            root.join("target")
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn with_nothing_to_go_by_it_is_target_here() {
        let root = workspace("nothing", &["crates/cart"]);
        let here = root.join("crates/cart");
        assert_eq!(
            target_dir(&found(None, None, Some(&here))),
            Path::new("target")
        );
        assert_eq!(target_dir(&found(None, None, None)), Path::new("target"));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
