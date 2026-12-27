//! How proptastic's CLI runs a project's tests: through the build's own test runner, the host,
//! which no other crate knows. A host says where each module keeps proptastic's files, writes the
//! command that runs every test or only the properties chosen, forced to run when the build would
//! call the tests up to date, and runs it with the settings as `PROPTASTIC_*` variables, the one
//! channel every host passes on to its tests (the contract's decisions 49 and 50).
//!
//! - [`gradle`]: Gradle, `./gradlew test --rerun`, a property by `--tests 'Class.method'`.
//! - [`maven`]: Maven, `./mvnw test`, properties by `-Dtest='Class#method+method,Other#method'`;
//!   `verify` and `-Dit.test` for Failsafe's.
//! - [`cargo`]: cargo, `cargo test -p bank --test transfers -- --exact keeps_the_total`, after the
//!   test binaries are built, or `cargo nextest run -E 'binary_id(bank::transfers) &
//!   test(=keeps_the_total)'` where nextest is installed; and how the CLI routes a Rust project:
//!   the workspace's root, its target directory, its members, and whether the library is in its
//!   dependency graph, from `cargo metadata`.
//! - [`swiftpm`]: SwiftPM, `swift test --filter 'Ledger.Balances/sharesAreFair\('`, a property by
//!   its id as an anchored regex, as the Swift edition's rerun line writes it.
//! - [`xcode`]: Xcode, `xcodebuild test -only-testing:'LedgerTests/Balances/sharesAreFair()'`, a
//!   property by the name xcodebuild gives its test, each setting as `TEST_RUNNER_PROPTASTIC_*`.
//! - [`process`]: the command run, its output shown or kept, and how it exited.
//!
//! Each host is a [`Host`]: the CLI runs any of them the same way.
#![expect(
    clippy::missing_errors_doc,
    reason = "published nowhere, so no reader looks for `# Errors` on docs.rs: \
              the CLI is its one caller, and says each error to the person"
)]

use std::path::{Path, PathBuf};

use proptastic_files::manifest::{self, Property};

pub mod cargo;
pub mod dotnet;
pub mod gradle;
pub mod maven;
mod private;
pub mod process;
pub mod runtime;
#[cfg(test)]
#[cfg(unix)]
mod script;
pub mod swiftpm;
pub mod xcode;

/// A build tool that runs a project's tests: where proptastic's files are in each module, and the
/// commands that run every test or only the properties chosen, forced to run where the build would
/// call them up to date.
pub trait Host {
    /// Its name, as a person calls it: `Gradle`.
    fn name(&self) -> &'static str;
    /// The modules within the directory it runs in that have a manifest, in order of their
    /// directories: those whose properties have run since their files were made.
    fn registered(&self) -> Vec<Module>;
    /// The modules whose tests saved their files where they last ran, as `example`, `explain` and
    /// `corpus` read them, whoever ran them: `registered`'s, unless the host's tests can save
    /// elsewhere when run apart from the CLI.
    fn ran(&self) -> Vec<Module> {
        self.registered()
    }
    /// proptastic's directory of the module the CLI runs in, where its reports go.
    fn files(&self) -> PathBuf;
    /// Every test the build has, forced to run: the first run, before any manifest.
    fn everything(&self, build: &[String]) -> Invocation;
    /// Only the properties `chosen`, each with the module it's in, and the classes `whole`, every
    /// test in them, forced to run.
    fn only(
        &self,
        chosen: &[(&Module, &Property)],
        whole: &[Whole],
        build: &[String],
    ) -> Invocation;
    /// The test sources of `module` changed since `since` that call the edition's `forAll`, each
    /// as what to run whole, a class's full name or a test binary's id, and its source set, for a
    /// property written since the module's manifest was: Java's classes unless the host says.
    fn added(&self, module: &Module, since: std::time::SystemTime) -> Vec<(String, String)> {
        changed(&module.dir, since)
    }
    /// Whether `property`, one of the manifest's, is one of the tests the host runs from where it
    /// runs: a manifest a workspace's packages share has others'.
    fn owns(&self, _property: &Property) -> bool {
        true
    }
    /// The command that builds the tests before the properties chosen run, for a host that builds
    /// them apart, its stdout read by [`Host::built`]; `None` where the run builds them.
    fn build(&self, _build: &[String]) -> Option<Invocation> {
        None
    }
    /// The command that compiles only the tests of the properties `chosen`, without running them,
    /// so a pinned line that doesn't compile is told from a property that failed; `None` where
    /// running them compiles them.
    fn compile(&self, _chosen: &[(&Module, &Property)]) -> Option<Invocation> {
        None
    }
    /// What the build's stdout, `said`, says it built, as [`Host::runs`] reads it.
    fn built(&self, _said: &str) -> Vec<String> {
        Vec::new()
    }
    /// Whether `property` can run, of what was `built`.
    fn runs(&self, _property: &Property, _built: &[String]) -> bool {
        true
    }
    /// The test binary `property` runs in, by the name [`Host::built`] gives it, for a host that
    /// builds its tests apart: none where the host has no such name for it.
    fn binary<'a>(&self, _property: &'a Property) -> Option<&'a str> {
        None
    }
    /// Whether `property` can run alone, by [`Host::only`]: each can, but one the host has no
    /// name for.
    fn alone(&self, _property: &Property) -> bool {
        true
    }
    /// The places, `LedgerTests/Days.swift:11` as the manifest's `at` writes them, of the
    /// properties whose try ended its test's process since `since`, which only a run of that test
    /// can report: a trap ends a Swift test's process (S10). None on a host whose tests can't end
    /// so.
    fn crashed(&self, _since: std::time::SystemTime) -> Vec<String> {
        Vec::new()
    }
    /// The directory `property`'s test runs in, where a path it's given that isn't whole is
    /// read from, as its corpus's is: its module's.
    fn home(&self, module: &Module, _property: &Property) -> PathBuf {
        module.dir.clone()
    }
    /// The directories the tests run in, each once: each registered module's.
    fn homes(&self) -> Vec<PathBuf> {
        self.registered()
            .into_iter()
            .map(|module| module.dir)
            .collect()
    }
    /// What `module`'s test task `task` (its default without one) runs its tests on, its classes
    /// compiled: the JVM, `fallback` when the build doesn't say one, and the class path. Why not,
    /// when the build can't say.
    fn test_runtime(
        &self,
        module: &Module,
        task: Option<&str>,
        fallback: &Path,
    ) -> Result<runtime::TestRuntime, String>;
}

/// A test class run whole, or a Rust test binary, so that a property added to it since the
/// manifest was written runs and is registered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Whole {
    /// The module it's in.
    pub module: Module,
    /// Its full name, `com.example.SortTest`, or a test binary's id, `bank::transfers`.
    pub class: String,
    /// The task that runs it, as the manifest names one: a property's of the class, or the source
    /// set's for a class the manifest hasn't, `docsTest` for `src/docsTest`.
    pub task: Option<String>,
}

/// The test sources in `module`'s directory changed since `since` that call `forAll`, each as its
/// class's full name and its source set: `com.example.SortTest` in `test`. A source set is a
/// directory of `src` but `main`, its code under `java`, `kotlin` or `groovy`.
pub fn changed(module: &Path, since: std::time::SystemTime) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let Ok(sets) = std::fs::read_dir(module.join("src")) else {
        return found;
    };
    let mut sets: Vec<PathBuf> = sets.filter_map(Result::ok).map(|set| set.path()).collect();
    sets.sort();
    for set in sets.iter().filter(|set| !set.ends_with("main")) {
        let name = set
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        for language in ["java", "kotlin", "groovy"] {
            let root = set.join(language);
            sources(&root, &root, since, &name, &mut found);
        }
    }
    found
}

/// The files under `dir`, within the source root `root`, changed since `since` and calling
/// `forAll`, each as its class and `set`.
fn sources(
    root: &Path,
    dir: &Path,
    since: std::time::SystemTime,
    set: &str,
    found: &mut Vec<(String, String)>,
) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<PathBuf> = entries.filter_map(Result::ok).map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            sources(root, &path, since, set, found);
            continue;
        }
        let newer = path
            .metadata()
            .and_then(|metadata| metadata.modified())
            .is_ok_and(|modified| modified > since);
        let calls = newer && std::fs::read_to_string(&path).is_ok_and(|t| t.contains("forAll"));
        let class = path
            .strip_prefix(root)
            .ok()
            .filter(|_| calls)
            .and_then(|file| Some((file, file.extension()?)))
            .map(|(file, ending)| {
                let name = file.to_string_lossy();
                let stem = &name[..name.len() - ending.len() - 1];
                stem.replace(['/', '\\'], ".")
            });
        if let Some(class) = class {
            found.push((class, set.to_string()));
        }
    }
}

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
    /// The option that runs it in `dir` from elsewhere: Gradle's `-p`, Maven's `-f`, cargo's
    /// `--manifest-path`, which names the `Cargo.toml` in `dir`, swift's `--package-path`; or
    /// [`xcode::IN`], a shell's `cd` before it, as xcodebuild has no such option.
    pub elsewhere: &'static str,
}

impl Invocation {
    /// The command as a person types it from `here`: the wrapper as `./gradlew` from its own
    /// directory, else by its path from `here`; `-p` (or the host's own option) and the directory
    /// it runs in when that isn't `here`, or `cd` to it first for xcodebuild; each word quoted for
    /// a shell where it needs it, an option's value after its `=`, as
    /// `-Dtest='SortTest#sortKeepsSize'`.
    pub fn shown(&self, here: &Path) -> String {
        let mut words: Vec<String> = Vec::new();
        if self.elsewhere == xcode::IN && self.dir != here {
            words.extend([
                xcode::IN.to_string(),
                quoted(&from(here, &self.dir, false)),
                "&&".to_string(),
            ]);
        }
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
        let mut args: Vec<String> = self.args.iter().map(|word| option_quoted(word)).collect();
        if self.dir != here && self.elsewhere != xcode::IN {
            // cargo takes its manifest's path after its subcommand, and swift its package's; the
            // others, their directory before their tasks.
            let (at, place) = if self.elsewhere == cargo::MANIFEST_PATH {
                let manifest = from(here, &self.dir.join("Cargo.toml"), false);
                (args.len().min(1), manifest)
            } else if self.elsewhere == swiftpm::PACKAGE_PATH {
                (args.len().min(1), from(here, &self.dir, false))
            } else {
                (0, from(here, &self.dir, false))
            };
            args.splice(at..at, [self.elsewhere.to_string(), quoted(&place)]);
        }
        words.extend(args);
        words.join(" ")
    }
}

/// `word` as a shell reads it as one word, an option's value quoted after its plain name and `=`:
/// `-Dtest='SortTest#sortKeepsSize'`, as the library's rerun lines write it.
pub fn option_quoted(word: &str) -> String {
    match word.split_once('=') {
        Some((option, value))
            if option.starts_with('-') && quoted(option) == option && !value.is_empty() =>
        {
            format!("{option}={}", quoted(value))
        }
        _ => quoted(word),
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

/// Directories no module is in, or that are a module's own output: not looked in for modules.
const NOT_MODULES: &[&str] = &["build", "src", "node_modules", "target", "out", "gradle"];

/// How deep under the project a module is looked for.
const DEPTH: usize = 6;

/// The modules within `scope` that have a manifest, as `module` makes each from its directory,
/// in order of their directories. With `files`, `PROPTASTIC_DIR`, an absolute path, there's one
/// place for every module's files: `scope`'s module, when there's a manifest there.
pub(crate) fn registered(
    scope: &Path,
    files: Option<&str>,
    module: &dyn Fn(&Path) -> Module,
) -> Vec<Module> {
    if let Some(shared) = files.filter(|dir| Path::new(dir).is_absolute()) {
        let registered = Path::new(shared).join(manifest::FILE).is_file();
        return registered.then(|| module(scope)).into_iter().collect();
    }
    let mut found = Vec::new();
    look(scope, 0, module, &mut found);
    found.sort_by(|a, b| a.dir.cmp(&b.dir));
    found
}

/// Looks in `dir`, `depth` below the scope, for modules with a manifest.
fn look(dir: &Path, depth: usize, module: &dyn Fn(&Path) -> Module, found: &mut Vec<Module>) {
    let here = module(dir);
    if here.files.join(manifest::FILE).is_file() {
        found.push(here);
    }
    if depth == DEPTH {
        return;
    }
    for sub in subdirectories(dir) {
        look(&sub, depth + 1, module, found);
    }
}

/// The directories in `dir` a module could be in: not hidden, and not a module's output or
/// sources.
pub(crate) fn subdirectories(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .filter_map(Result::ok)
        .filter(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            !name.starts_with('.') && !NOT_MODULES.contains(&name.as_str())
        })
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .map(|entry| entry.path())
        .collect()
}

/// proptastic's directory for the module in `dir`: `PROPTASTIC_DIR` from it when that's set,
/// else the host's own, `default`.
pub(crate) fn files_of(dir: &Path, files: Option<&str>, default: &str) -> PathBuf {
    dir.join(files.unwrap_or(default))
}

/// The wrapper called `name` nearest `scope`: in it or a directory above it, up to the build's
/// `root`, and past that to the top of the repository it's in, where a build nested in another
/// finds the wrapper they share. Outside a repository, no further than `root`.
pub(crate) fn wrapper(scope: &Path, root: &Path, name: &str) -> Option<PathBuf> {
    let top = root
        .ancestors()
        .find(|dir| dir.join(".git").exists())
        .unwrap_or(root);
    for dir in scope.ancestors() {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
        if dir == top {
            break;
        }
    }
    None
}

/// The words a wrapper runs with: itself when it's executable, else after `sh`, as a checkout can
/// lose the bit. On Windows, `gradlew.bat` or `mvnw.cmd` runs as it is.
pub(crate) fn program_of(wrapper: &Path) -> Vec<String> {
    let shown = wrapper.display().to_string();
    if cfg!(windows) || executable(wrapper) {
        vec![shown]
    } else {
        vec!["sh".to_string(), shown]
    }
}

#[cfg(unix)]
fn executable(file: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    file.metadata()
        .is_ok_and(|metadata| metadata.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn executable(_file: &Path) -> bool {
    true
}

/// `name` as a program in one of `path`'s directories, the PATH's value: on Windows, the file
/// there, `gradle.bat` or `mvn.cmd`, as Windows adds only `.exe` itself.
pub(crate) fn on_path(name: &str, path: &str) -> Option<String> {
    let endings: &[&str] = if cfg!(windows) {
        &[".exe", ".bat", ".cmd"]
    } else {
        &[""]
    };
    std::env::split_paths(path)
        .filter(|dir| !dir.as_os_str().is_empty())
        .flat_map(|dir| {
            endings
                .iter()
                .map(move |ending| dir.join(format!("{name}{ending}")))
        })
        .find(|file| file.is_file() && executable(file))
        .map(|file| file.display().to_string())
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
        assert_eq!(option_quoted("-Dtest=A#b+c,D#e"), "-Dtest='A#b+c,D#e'");
        assert_eq!(option_quoted("-Dtest=!*"), "-Dtest='!*'");
        assert_eq!(option_quoted("-q"), "-q");
        assert_eq!(option_quoted("a=b c"), "'a=b c'");
    }

    #[test]
    fn a_command_is_shown_as_typed_from_where_the_person_is() {
        let run = Invocation {
            program: vec!["/work/shop/gradlew".into()],
            args: vec!["test".into(), "--tests".into(), "A.b c".into()],
            dir: PathBuf::from("/work/shop"),
            elsewhere: "-p",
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
            elsewhere: "-p",
        };
        assert_eq!(
            unexecutable.shown(Path::new("/work/shop/app")),
            "sh /work/shop/gradlew"
        );
        let on_path = Invocation {
            program: vec!["gradle".into()],
            args: vec!["test".into()],
            dir: PathBuf::from("/work"),
            elsewhere: "-p",
        };
        assert_eq!(on_path.shown(Path::new("/work")), "gradle test");
        let maven = Invocation {
            program: vec!["/work/shop/mvnw".into()],
            args: vec!["test".into(), "-Dtest=A#b".into()],
            dir: PathBuf::from("/work/shop/core"),
            elsewhere: "-f",
        };
        assert_eq!(
            maven.shown(Path::new("/work/shop")),
            "./mvnw -f core test -Dtest='A#b'"
        );
    }

    #[test]
    fn cargo_is_shown_with_its_manifest_after_its_subcommand() {
        let cargo = Invocation {
            program: vec!["cargo".into()],
            args: vec!["test".into(), "--workspace".into()],
            dir: PathBuf::from("/work/bank"),
            elsewhere: cargo::MANIFEST_PATH,
        };
        assert_eq!(
            cargo.shown(Path::new("/work/bank")),
            "cargo test --workspace"
        );
        assert_eq!(
            cargo.shown(Path::new("/work")),
            "cargo test --manifest-path bank/Cargo.toml --workspace"
        );
        let bare = Invocation {
            args: vec![],
            ..cargo
        };
        assert_eq!(
            bare.shown(Path::new("/elsewhere")),
            "cargo --manifest-path /work/bank/Cargo.toml"
        );
    }
}
