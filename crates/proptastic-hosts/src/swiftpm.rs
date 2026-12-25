//! SwiftPM, as the Swift edition's `hosts` binding (E19) has it: `swift test` in the package's
//! root, every test on a first run; after, `--filter` once for each property, its id as an
//! anchored regex, as the library's rerun line writes it (E3): `'Ledger.Balances/sharesAreFair\('`
//! for a Swift Testing test, anchored at its name's `(`, and `'Ledger.LedgerCase/testTotal$'` for
//! an XCTest method, anchored at its end. SwiftPM ORs its filters and runs both libraries' tests
//! each time, so nothing is up to date, and a library none of whose tests match runs none and
//! passes. The settings reach the tests as variables, which SwiftPM passes on.
//!
//! proptastic's files are in the package's `.build/proptastic`, or `PROPTASTIC_DIR`'s, a relative
//! one read from the package's root, as the library reads it (E4). The manifest's `at` is where
//! `forAll(…)` is by `#fileID`, `LedgerTests/Balances.swift`: the module and the file's name,
//! which [`source`] finds in the package.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use proptastic_files::manifest::{self, Property};

use crate::{Host, Invocation, Module, Whole};

/// Where proptastic writes, in the package's root, unless `PROPTASTIC_DIR` says.
pub const FILES: &str = ".build/proptastic";

/// The package's build file.
pub const MANIFEST: &str = "Package.swift";

/// The option that runs `swift test` on a package from elsewhere, after its subcommand.
pub const PACKAGE_PATH: &str = "--package-path";

/// The library's product, as a package that depends on it names it.
pub const LIBRARY: &str = "Proptastic";

/// The library's package, as a package's dependency names its repository.
pub const PACKAGE: &str = "proptastic-swift";

/// Where the library's package is, as `swift package add-dependency` takes it.
pub const REPOSITORY: &str = "https://github.com/proptastic/proptastic-swift.git";

/// `swift`, as the PATH finds it.
const PROGRAM: &str = "swift";

/// The directories a package keeps its targets in, tests' first.
const TARGETS: &[&str] = &["Tests", "Sources"];

/// The folder in proptastic's directory where a property writes the try it's running, before it
/// runs it (S10).
pub const RUNNING: &str = "running";

/// The line a running file ends with once the signal handler has marked its try as the one that
/// trapped.
const CRASHED: &str = "crashed";

/// How far a file's written time may lag the clock it's compared with: Linux stamps a file with a
/// clock that moves a tick at a time, 4 ms at 250 Hz, so a file written just after `since` was
/// read can be stamped before it, and some file systems keep whole seconds.
pub const STAMPED_EARLY: std::time::Duration = std::time::Duration::from_secs(1);

/// Where `fuzz` builds the tests with coverage counters, in the package's root: a scratch path of
/// its own, so the plain build is never replaced (E21).
pub const COVERAGE: &str = ".build/proptastic-coverage";

/// How the program Swift Build makes for a test target on Linux ends, after the target's name:
/// `LedgerTests-test-runner`, one for each target, where SwiftPM's own build made one `….xctest`
/// for the package.
pub const TEST_RUNNER: &str = "-test-runner";

/// The flags that build the tests with sanitizer coverage, as proptastic-swift's `just probes`
/// builds its own (E22): inline 8-bit counters, the PC table and trace-compares, given to the
/// frontend so the driver links no libFuzzer.
pub const COVERAGE_FLAGS: &[&str] = &[
    "-Xswiftc",
    "-Xfrontend",
    "-Xswiftc",
    "-sanitize=fuzzer",
    "-Xswiftc",
    "-Xfrontend",
    "-Xswiftc",
    "-sanitize-coverage=edge,inline-8bit-counters,pc-table,trace-cmp",
];

/// The variable that leaves the library's macros out of its package, as `just probes` sets it: a
/// macro runs in the compiler, and its plugin, an executable of its own, would call the coverage
/// callbacks without linking them.
pub const INSTRUMENTED: &str = "PROPTASTIC_INSTRUMENTED";

/// The call a Swift property starts with.
const FOR_ALL: &str = "forAll(";

/// A Swift package's tests, run by SwiftPM in its root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwiftPM {
    /// The package's root: the directory of its `Package.swift`.
    pub root: PathBuf,
    /// `PROPTASTIC_DIR`, where it's set.
    pub files: Option<String>,
}

impl SwiftPM {
    /// The package whose root is `root`, run by `swift` on `path`, the PATH's value; `files` is
    /// `PROPTASTIC_DIR`'s. `None` when there's no `swift` on the PATH.
    pub fn at(root: &Path, path: Option<&str>, files: Option<&str>) -> Option<SwiftPM> {
        crate::on_path(PROGRAM, path?)?;
        Some(SwiftPM {
            root: root.to_path_buf(),
            files: files.map(str::to_string),
        })
    }

    /// `swift`, run with `args` in the package's root.
    pub fn invocation(&self, args: Vec<String>) -> Invocation {
        Invocation {
            program: vec![PROGRAM.to_string()],
            args,
            dir: self.root.clone(),
            elsewhere: PACKAGE_PATH,
        }
    }

    /// The package's tests built with coverage counters in [`COVERAGE`], and not run: `swift build
    /// --build-tests` with [`COVERAGE_FLAGS`], and the build's own words of `build`.
    pub fn covered_build(&self, build: &[String]) -> Invocation {
        let scratch = self.root.join(COVERAGE).display().to_string();
        let mut args: Vec<String> = ["build", "--build-tests", "--scratch-path", &scratch]
            .iter()
            .chain(COVERAGE_FLAGS)
            .map(|word| (*word).to_string())
            .collect();
        args.extend(build.iter().cloned());
        self.invocation(args)
    }

    /// The test binary the build with coverage counters made that holds `module`'s tests, in
    /// [`COVERAGE`]'s `debug`, else its `release`: `module`'s own [`TEST_RUNNER`], as Swift Build
    /// makes one for each test target on Linux from Swift 6.4, else the package's one `….xctest`,
    /// a program, as SwiftPM's own build makes it on Linux before; `None` when there's neither, as
    /// on macOS, where a test target is a bundle `xctest` loads.
    pub fn covered_binary(&self, module: &str) -> Option<PathBuf> {
        ["debug", "release"].iter().find_map(|configuration| {
            let dir = self.root.join(COVERAGE).join(configuration);
            let runner = dir.join(format!("{module}{TEST_RUNNER}"));
            if runner.is_file() {
                return Some(runner);
            }
            let tests: BTreeSet<PathBuf> = std::fs::read_dir(dir)
                .ok()?
                .filter_map(Result::ok)
                .map(|entry| entry.path())
                .filter(|path| path.extension().is_some_and(|ending| ending == "xctest"))
                .filter(|path| path.is_file())
                .collect();
            tests.into_iter().next()
        })
    }

    /// The package's one module, at its root.
    fn module(&self) -> Module {
        Module {
            dir: self.root.clone(),
            files: self.files(),
            path: String::new(),
        }
    }
}

/// Whether `manifest`, a `Package.swift`'s text, depends on the library: it names its product,
/// `"Proptastic"`, or its package, `proptastic-swift`.
pub fn depends(manifest: &str) -> bool {
    manifest.contains(&format!("\"{LIBRARY}\"")) || manifest.contains(PACKAGE)
}

/// The regex `swift test --filter` chooses the test `id` by, alone, as the library's rerun line
/// writes it: a Swift Testing test's id up to its name's `(`, anchored there,
/// `Ledger.Balances/share\(`; an XCTest method's whole, anchored at its end, `Ledger.Case/test$`.
/// Each character a regex reads as syntax is escaped, but `.`, as the library leaves it.
pub fn filter(id: &str) -> String {
    let (name, anchor) = match id.rsplit_once('/') {
        Some((suite, test)) if id.ends_with(')') => {
            let bare = test.split_once('(').map_or(test, |(bare, _)| bare);
            (format!("{suite}/{bare}"), r"\(")
        }
        _ => (id.to_string(), "$"),
    };
    let escaped: String = name
        .chars()
        .flat_map(|character| {
            let special = r"\^$|?*+()[]{}".contains(character);
            special.then_some('\\').into_iter().chain([character])
        })
        .collect();
    format!("{escaped}{anchor}")
}

/// The words a SwiftPM test binary runs the test `id` alone with, as `swift test` starts it on
/// Linux: a Swift Testing test's by `--testing-library swift-testing` and its [`filter`]; an XCTest
/// method's by its id, `LedgerTests.LedgerCase/testTotalOfOne`.
pub fn alone(id: &str) -> Vec<String> {
    if id.ends_with(')') {
        [
            "--testing-library",
            "swift-testing",
            "--filter",
            &filter(id),
        ]
        .map(str::to_string)
        .to_vec()
    } else {
        vec![id.to_string()]
    }
}

/// The source file `at`, a `#fileID`, `LedgerTests/Balances.swift`, names in the package at
/// `root`: the file of that name in the module's directory under `Tests` or `Sources`, or one
/// below it, the first by its path; `None` when there's none.
pub fn source(root: &Path, at: &str) -> Option<PathBuf> {
    let (module, file) = at.rsplit_once('/')?;
    TARGETS
        .iter()
        .map(|targets| root.join(targets).join(module))
        .find_map(|dir| named(&dir, file))
}

/// The file called `name` in `dir` or below it, the first by its path.
fn named(dir: &Path, name: &str) -> Option<PathBuf> {
    let direct = dir.join(name);
    if direct.is_file() {
        return Some(direct);
    }
    let subdirectories: BTreeSet<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    subdirectories.iter().find_map(|sub| named(sub, name))
}

/// The places, `LedgerTests/Days.swift:11`, of the properties whose try trapped since `since`, by
/// the running files in proptastic's directory `files`: each written since, or stamped at most
/// [`STAMPED_EARLY`] before it, as a file system's clock lags the system's, and marked `crashed`,
/// its `at=` line naming the place; in order of the files' names. A running file without the mark
/// was a try running beside the one that trapped, or one killed otherwise.
pub fn crashed(files: &Path, since: std::time::SystemTime) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(files.join(RUNNING)) else {
        return Vec::new();
    };
    let since = since.checked_sub(STAMPED_EARLY).unwrap_or(since);
    let running: BTreeSet<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ending| ending == "txt"))
        .filter(|path| {
            let modified = path.metadata().and_then(|metadata| metadata.modified());
            modified.is_ok_and(|modified| modified >= since)
        })
        .collect();
    running
        .iter()
        .filter_map(|file| std::fs::read_to_string(file).ok())
        .filter(|text| text.lines().any(|line| line == CRASHED))
        .filter_map(|text| {
            let at = text.lines().find_map(|line| line.strip_prefix("at="))?;
            Some(at.to_string())
        })
        .collect()
}

/// The test targets with a source changed since `since` that calls `forAll(`, by their names, in
/// order: each directory in `Tests` with such a file in it or below it.
fn changed(root: &Path, since: std::time::SystemTime) -> BTreeSet<String> {
    let Ok(entries) = std::fs::read_dir(root.join(TARGETS[0])) else {
        return BTreeSet::new();
    };
    entries
        .filter_map(Result::ok)
        .filter(|entry| calls_since(&entry.path(), since))
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect()
}

/// Whether a Swift file in `dir` or below it changed since `since` and calls `forAll(`.
fn calls_since(dir: &Path, since: std::time::SystemTime) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    entries.filter_map(Result::ok).any(|entry| {
        let path = entry.path();
        if path.is_dir() {
            return calls_since(&path, since);
        }
        let newer = path
            .metadata()
            .and_then(|metadata| metadata.modified())
            .is_ok_and(|modified| modified > since);
        let swift = path.extension().is_some_and(|ending| ending == "swift");
        newer && swift && std::fs::read_to_string(&path).is_ok_and(|text| text.contains(FOR_ALL))
    })
}

impl Host for SwiftPM {
    fn name(&self) -> &'static str {
        "SwiftPM"
    }

    /// The package's directory, where it has a manifest.
    fn registered(&self) -> Vec<Module> {
        let module = self.module();
        let registered = module.files.join(manifest::FILE).is_file();
        registered.then_some(module).into_iter().collect()
    }

    /// `PROPTASTIC_DIR` from the package's root, else its `.build/proptastic`.
    fn files(&self) -> PathBuf {
        self.root.join(self.files.as_deref().unwrap_or(FILES))
    }

    /// Every test of the package: `swift test`, and the build's words.
    fn everything(&self, build: &[String]) -> Invocation {
        self.invocation([vec!["test".to_string()], build.to_vec()].concat())
    }

    /// The package's tests built and not run, `swift build --build-tests`, so a pinned line that
    /// doesn't compile is told from a property that fails: SwiftPM builds every target's tests at
    /// once.
    fn compile(&self, _chosen: &[(&Module, &Property)]) -> Option<Invocation> {
        Some(self.invocation(vec!["build".to_string(), "--build-tests".to_string()]))
    }

    /// The places of the properties whose try trapped since `since`, by their running files.
    fn crashed(&self, since: std::time::SystemTime) -> Vec<String> {
        crashed(&self.files(), since)
    }

    /// The test targets with a source changed since `since` that calls `forAll(`, to run whole.
    fn added(&self, _module: &Module, since: std::time::SystemTime) -> Vec<(String, String)> {
        changed(&self.root, since)
            .into_iter()
            .map(|target| (target, String::new()))
            .collect()
    }

    /// `swift test` with a `--filter` for each property chosen, each once, and one for each test
    /// target in `whole`, `^LedgerTests\.`, every test in it.
    fn only(
        &self,
        chosen: &[(&Module, &Property)],
        whole: &[Whole],
        build: &[String],
    ) -> Invocation {
        let mut filters: Vec<String> = Vec::new();
        let properties = chosen.iter().map(|(_, property)| filter(&property.id));
        let targets = whole.iter().map(|target| format!("^{}\\.", target.class));
        for regex in properties.chain(targets) {
            if !filters.contains(&regex) {
                filters.push(regex);
            }
        }
        let mut args = vec!["test".to_string()];
        args.extend(
            filters
                .into_iter()
                .flat_map(|regex| ["--filter".to_string(), regex]),
        );
        args.extend(build.iter().cloned());
        self.invocation(args)
    }

    fn test_runtime(
        &self,
        _module: &Module,
        _task: Option<&str>,
        _fallback: &Path,
    ) -> Result<crate::runtime::TestRuntime, String> {
        Err("SwiftPM runs a test binary, with no JVM or class path".to_string())
    }
}

#[cfg(test)]
mod tests;
