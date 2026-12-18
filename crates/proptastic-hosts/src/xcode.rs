//! Xcode, as the Swift edition's `hosts` binding (E19) has it: `xcodebuild test` in the project's
//! directory, every test on a first run; after, `-only-testing` once for each property, its id as
//! xcodebuild names a test, `LedgerTests/Balances/sharesAreFair()` for a Swift Testing test, with
//! the `()` it must have, and `LedgerTests/LedgerCase/testTotalOfOne` for an XCTest method. The
//! settings reach the tests only as `TEST_RUNNER_PROPTASTIC_…` (S12), which xcodebuild hands the
//! test without the prefix, so each `PROPTASTIC_*` variable a run sets, or this process has, is
//! passed on so too ([`process`](crate::process)).
//!
//! What it builds is the directory's workspace, else its project, else its `Package.swift`, unless
//! the build's words name one with `-workspace` or `-project`; the scheme is the one `-scheme`
//! names, else the one the last run was told, else the only one, else the one named as the
//! workspace or project; the destination is this Mac, `platform=macOS`, unless `-destination` says;
//! and it builds into `.build/proptastic-xcode` in the project's directory, never the person's own
//! DerivedData, unless `-derivedDataPath` says.
//!
//! An Xcode project with no `Package.swift` above its tests leaves the library's files in the
//! system's temporary folder (E4), so xcodebuild runs with `TEST_RUNNER_PROPTASTIC_DIR` set to the
//! project's own `.build/proptastic`, or `PROPTASTIC_DIR` read from the project's directory, whole,
//! and the CLI reads them there.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use proptastic_files::manifest::Property;

use crate::process::{self, Output, Variable};
use crate::{Host, Invocation, Module, Whole, swiftpm};

/// `xcodebuild`, as the PATH finds it.
pub const PROGRAM: &str = "xcodebuild";

/// What a variable is written with for xcodebuild to hand it to the test (S12).
pub const RUNNER: &str = "TEST_RUNNER_";

/// The program an Xcode run's settings are given by, before `xcodebuild`, so the command shown is
/// the one run: `env TEST_RUNNER_PROPTASTIC_DIR=… xcodebuild …`.
const ENV: &str = "env";

/// How a command is run in its directory from elsewhere: xcodebuild has no option for it, so a
/// shell's `cd`, as [`Invocation::shown`] writes it.
pub const IN: &str = "cd";

/// Where xcodebuild builds, in the project's directory, unless `-derivedDataPath` says.
pub const DERIVED_DATA: &str = ".build/proptastic-xcode";

/// The file in [`DERIVED_DATA`] that keeps the scheme a run was told, for a command that takes no
/// build words.
const SCHEME_KEPT: &str = "scheme";

/// Where the tests run unless `-destination` says: this Mac.
pub const MAC: &str = "platform=macOS";

/// The endings of a workspace's and a project's directory.
const WORKSPACE: &str = ".xcworkspace";
const PROJECT: &str = ".xcodeproj";

/// The call a Swift property starts with.
const FOR_ALL: &str = "forAll(";

/// Directories a test source isn't in: hidden ones, builds, and Xcode's own.
const NOT_SOURCES: &[&str] = &["build", "DerivedData", "Pods", "Carthage"];

/// What `xcodebuild` builds: a workspace or a project, by its name in the directory, or the
/// directory's Swift package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Container {
    /// An `.xcworkspace`, by its name in the directory.
    Workspace(String),
    /// An `.xcodeproj`, by its name in the directory.
    Project(String),
    /// The directory's Swift package, its `Package.swift`.
    Package,
}

impl Container {
    /// The words that name it to xcodebuild: none for a package, which it finds itself.
    fn words(&self) -> Vec<String> {
        match self {
            Container::Workspace(name) => vec!["-workspace".to_string(), name.clone()],
            Container::Project(name) => vec!["-project".to_string(), name.clone()],
            Container::Package => Vec::new(),
        }
    }

    /// Its name without its ending, as a scheme is often named for it: `Ledger`.
    fn stem(&self) -> Option<&str> {
        match self {
            Container::Workspace(name) => name.strip_suffix(WORKSPACE),
            Container::Project(name) => name.strip_suffix(PROJECT),
            Container::Package => None,
        }
    }
}

/// Why an Xcode run couldn't be chosen, for the CLI to say with the words that choose it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unchosen {
    /// No `xcodebuild` on the PATH.
    NoXcodebuild,
    /// Several workspaces, or several projects and no workspace, by their names.
    Containers(Vec<String>),
    /// Nothing xcodebuild builds in the directory.
    NoContainer,
    /// `xcodebuild -list` failed: its last lines.
    Unlisted(Vec<String>),
    /// No scheme at all.
    NoSchemes,
    /// Several schemes, none named as the container, by their names.
    Schemes(Vec<String>),
}

/// An Xcode project's tests, run by `xcodebuild` in its directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Xcode {
    /// The project's directory: its workspace's, project's or `Package.swift`'s.
    pub root: PathBuf,
    /// `PROPTASTIC_DIR`, where it's set.
    pub files: Option<String>,
    /// What it builds.
    pub container: Container,
    /// The scheme, unless the build's words name it.
    pub scheme: Option<String>,
}

impl Xcode {
    /// The project in `root`, run by the `xcodebuild` on `path`, the PATH's value, `files`
    /// `PROPTASTIC_DIR`'s, `build` the words given for the build: its container and scheme
    /// chosen, the scheme by `xcodebuild -list` where neither the words nor the last run say it.
    pub fn at(
        root: &Path,
        path: Option<&str>,
        files: Option<&str>,
        build: &[String],
    ) -> Result<Xcode, Unchosen> {
        let program =
            crate::on_path(PROGRAM, path.unwrap_or_default()).ok_or(Unchosen::NoXcodebuild)?;
        let container = container(root)?;
        let given = given(build, "-scheme");
        let scheme = match given {
            Some(named) => {
                keep(root, &named);
                None
            }
            None => Some(match kept(root) {
                Some(kept) => kept,
                None => chosen(&container, &listed(root, &container, &program)?)?,
            }),
        };
        Ok(Xcode {
            root: root.to_path_buf(),
            files: files.map(str::to_string),
            container,
            scheme,
        })
    }

    /// proptastic's directory, whole: `PROPTASTIC_DIR` from the project's directory, else its
    /// `.build/proptastic`.
    fn dir(&self) -> PathBuf {
        self.root
            .join(self.files.as_deref().unwrap_or(swiftpm::FILES))
    }

    /// `xcodebuild` `action`, with what it builds, the scheme, the destination and where it
    /// builds, each unless `build`, the build's words, says it, then those words.
    pub fn invocation(&self, action: &str, build: &[String]) -> Invocation {
        let mut args = vec![action.to_string()];
        if given(build, "-workspace").is_none() && given(build, "-project").is_none() {
            args.extend(self.container.words());
        }
        if let Some(scheme) = self
            .scheme
            .as_ref()
            .filter(|_| given(build, "-scheme").is_none())
        {
            args.extend(["-scheme".to_string(), scheme.clone()]);
        }
        if given(build, "-destination").is_none() {
            args.extend(["-destination".to_string(), MAC.to_string()]);
        }
        if given(build, "-derivedDataPath").is_none() {
            args.extend(["-derivedDataPath".to_string(), DERIVED_DATA.to_string()]);
        }
        args.extend(build.iter().cloned());
        let dir = format!("{RUNNER}PROPTASTIC_DIR={}", self.dir().display());
        Invocation {
            program: vec![ENV.to_string(), dir, PROGRAM.to_string()],
            args,
            dir: self.root.clone(),
            elsewhere: IN,
        }
    }

    /// The project's one module, in its directory.
    fn module(&self) -> Module {
        Module {
            dir: self.root.clone(),
            files: self.dir(),
            path: String::new(),
        }
    }
}

/// The value of the option `name` in `build`, given as `-scheme Ledger` or `-scheme=Ledger`.
pub fn given(build: &[String], name: &str) -> Option<String> {
    let equals = format!("{name}=");
    build.iter().enumerate().find_map(|(at, word)| {
        if word == name {
            return build.get(at + 1).cloned();
        }
        word.strip_prefix(&equals).map(str::to_string)
    })
}

/// What xcodebuild builds in `root`: its one workspace, else its one project, else its
/// `Package.swift`.
pub fn container(root: &Path) -> Result<Container, Unchosen> {
    let names: BTreeSet<String> = std::fs::read_dir(root)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    for ending in [WORKSPACE, PROJECT] {
        let found: Vec<String> = names
            .iter()
            .filter(|name| name.len() > ending.len() && name.ends_with(ending))
            .cloned()
            .collect();
        match found.as_slice() {
            [] => continue,
            [one] if ending == WORKSPACE => return Ok(Container::Workspace(one.clone())),
            [one] => return Ok(Container::Project(one.clone())),
            _ => return Err(Unchosen::Containers(found)),
        }
    }
    if root.join(swiftpm::MANIFEST).is_file() {
        return Ok(Container::Package);
    }
    Err(Unchosen::NoContainer)
}

/// The schemes `xcodebuild -list -json` wrote, `said`, for a workspace, a project or a package's
/// workspace, in its order; none when it isn't such JSON.
pub fn schemes(said: &str) -> Vec<String> {
    let Ok(listing) = serde_json::from_str::<serde_json::Value>(said) else {
        return Vec::new();
    };
    ["workspace", "project"]
        .iter()
        .filter_map(|kind| listing[kind]["schemes"].as_array())
        .flatten()
        .filter_map(|scheme| scheme.as_str().map(str::to_string))
        .collect()
}

/// The scheme of `schemes` a run uses on `container`: the only one, else the one named as the
/// workspace or project, else the package's own, `…-Package`.
pub fn chosen(container: &Container, schemes: &[String]) -> Result<String, Unchosen> {
    if let [only] = schemes {
        return Ok(only.clone());
    }
    let named = |scheme: &&String| match container.stem() {
        Some(stem) => *scheme == stem,
        None => scheme.ends_with("-Package"),
    };
    match schemes.iter().find(named) {
        Some(scheme) => Ok(scheme.clone()),
        None if schemes.is_empty() => Err(Unchosen::NoSchemes),
        None => Err(Unchosen::Schemes(schemes.to_vec())),
    }
}

/// The schemes of `container` in `root`, as `program`, the PATH's `xcodebuild`, lists them with
/// `-list -json`.
fn listed(root: &Path, container: &Container, program: &str) -> Result<Vec<String>, Unchosen> {
    let mut args = vec!["-list".to_string(), "-json".to_string()];
    args.extend(container.words());
    let listing = Invocation {
        program: vec![program.to_string()],
        args,
        dir: root.to_path_buf(),
        elsewhere: IN,
    };
    let (ran, said) = process::read(&listing, &[], Output::Kept)
        .map_err(|error| Unchosen::Unlisted(vec![error.to_string()]))?;
    if !ran.passed() {
        return Err(Unchosen::Unlisted(ran.tail));
    }
    Ok(schemes(&said))
}

/// The scheme the last run in `root` was told, if it was.
fn kept(root: &Path) -> Option<String> {
    let text = std::fs::read_to_string(root.join(DERIVED_DATA).join(SCHEME_KEPT)).ok()?;
    let scheme = text.trim();
    (!scheme.is_empty()).then(|| scheme.to_string())
}

/// Keeps `scheme` as the one the next command in `root` uses, where it can.
fn keep(root: &Path, scheme: &str) {
    let dir = root.join(DERIVED_DATA);
    if std::fs::create_dir_all(&dir).is_ok() {
        let _ = std::fs::write(dir.join(SCHEME_KEPT), format!("{scheme}\n"));
    }
}

/// The name xcodebuild's `-only-testing` takes for the test `id`, as the manifest writes it:
/// `LedgerTests.Balances/sharesAreFair()` is `LedgerTests/Balances/sharesAreFair()`, its module
/// then its suites, and an XCTest method's has no `()`, as its id hasn't.
pub fn only_testing(id: &str) -> String {
    match id.split_once('.') {
        Some((module, rest)) => format!("{module}/{rest}"),
        None => id.to_string(),
    }
}

/// Whether a Swift file in `dir` or below it, but in a directory no source is in, changed since
/// `since` and calls `forAll(`.
fn calls_since(dir: &Path, since: std::time::SystemTime) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    entries.filter_map(Result::ok).any(|entry| {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            let skipped = name.starts_with('.')
                || NOT_SOURCES.contains(&name.as_str())
                || name.ends_with(PROJECT)
                || name.ends_with(WORKSPACE);
            return !skipped && calls_since(&path, since);
        }
        let newer = path
            .metadata()
            .and_then(|metadata| metadata.modified())
            .is_ok_and(|modified| modified > since);
        let swift = path.extension().is_some_and(|ending| ending == "swift");
        newer && swift && std::fs::read_to_string(&path).is_ok_and(|text| text.contains(FOR_ALL))
    })
}

/// The file `at`, a `#fileID`, `LedgerTests/Balances.swift`, names in the project in `root`: the
/// package's, as SwiftPM finds it; else the file of that name in a directory named for the module,
/// or one below it, else anywhere in the project, the first by its path.
pub fn source(root: &Path, at: &str) -> Option<PathBuf> {
    if let Some(found) = swiftpm::source(root, at) {
        return Some(found);
    }
    let (module, file) = at.rsplit_once('/')?;
    let mut found: Vec<PathBuf> = Vec::new();
    files_named(root, file, &mut found);
    found.sort();
    let in_module = found.iter().find(|path| {
        path.components()
            .any(|part| part.as_os_str().to_string_lossy() == module)
    });
    in_module.or(found.first()).cloned()
}

/// Each file called `name` in `dir` or below it, but in a directory no source is in.
fn files_named(dir: &Path, name: &str, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        let entry_name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            let skipped = entry_name.starts_with('.')
                || NOT_SOURCES.contains(&entry_name.as_str())
                || entry_name.ends_with(PROJECT)
                || entry_name.ends_with(WORKSPACE);
            if !skipped {
                files_named(&path, name, found);
            }
        } else if entry_name == name {
            found.push(path);
        }
    }
}

/// Whether `pbxproj`, an Xcode project's `project.pbxproj`, depends on proptastic's Swift library:
/// it names its package, `proptastic-swift`, or its product, `Proptastic`.
pub fn depends(pbxproj: &str) -> bool {
    pbxproj.contains(swiftpm::PACKAGE)
        || pbxproj.contains(&format!("productName = {};", swiftpm::LIBRARY))
}

/// Whether the Xcode projects in `root` depend on proptastic's Swift library, by their
/// `project.pbxproj`, or its `Package.swift` does; a workspace, whose projects and packages may be
/// anywhere, is taken to.
pub fn library(root: &Path) -> bool {
    match container(root) {
        Ok(Container::Workspace(_)) => true,
        Ok(Container::Project(name)) => {
            std::fs::read_to_string(root.join(name).join("project.pbxproj"))
                .is_ok_and(|pbxproj| depends(&pbxproj))
        }
        Ok(Container::Package) => std::fs::read_to_string(root.join(swiftpm::MANIFEST))
            .is_ok_and(|manifest| swiftpm::depends(&manifest)),
        Err(_) => false,
    }
}

/// `variables`, and each `PROPTASTIC_*` of `inherited`, this process's own, written as xcodebuild
/// hands them to a test (S12): a `PROPTASTIC_*` set is set again as `TEST_RUNNER_PROPTASTIC_*`,
/// and one taken away is taken away so too; an inherited one is passed on so, unless its
/// `TEST_RUNNER_` form is already there.
pub fn for_runner(variables: &[Variable], inherited: &[(String, String)]) -> Vec<Variable> {
    let names: BTreeSet<&str> = inherited.iter().map(|(name, _)| name.as_str()).collect();
    let mut runner: Vec<Variable> = inherited
        .iter()
        .filter(|(name, _)| name.starts_with("PROPTASTIC_"))
        .filter(|(name, _)| !names.contains(format!("{RUNNER}{name}").as_str()))
        .map(|(name, value)| Variable::Set(format!("{RUNNER}{name}"), value.clone()))
        .collect();
    for variable in variables {
        runner.push(variable.clone());
        match variable {
            Variable::Set(name, value) if name.starts_with("PROPTASTIC_") => {
                runner.push(Variable::Set(format!("{RUNNER}{name}"), value.clone()));
            }
            Variable::Removed(name) if name.starts_with("PROPTASTIC_") => {
                runner.push(Variable::Removed(format!("{RUNNER}{name}")));
            }
            _ => {}
        }
    }
    runner
}

impl Host for Xcode {
    fn name(&self) -> &'static str {
        "Xcode"
    }

    /// The project's directory, where it has a manifest.
    fn registered(&self) -> Vec<Module> {
        let module = self.module();
        let registered = module
            .files
            .join(proptastic_files::manifest::FILE)
            .is_file();
        registered.then_some(module).into_iter().collect()
    }

    /// `PROPTASTIC_DIR` from the project's directory, else its `.build/proptastic`.
    fn files(&self) -> PathBuf {
        self.dir()
    }

    /// Every test of the scheme: `xcodebuild test`, and the build's words.
    fn everything(&self, build: &[String]) -> Invocation {
        self.invocation("test", build)
    }

    /// The scheme's tests built and not run, `xcodebuild build-for-testing`, so a pinned line that
    /// doesn't compile is told from a property that fails.
    fn compile(&self, _chosen: &[(&Module, &Property)]) -> Option<Invocation> {
        Some(self.invocation("build-for-testing", &[]))
    }

    /// The places of the properties whose try trapped since `since`, by their running files.
    fn crashed(&self, since: std::time::SystemTime) -> Vec<String> {
        swiftpm::crashed(&self.dir(), since)
    }

    /// The project, run whole, where a Swift source in it that calls `forAll(` changed since
    /// `since`: which test target a file is in, only the project file says.
    fn added(&self, _module: &Module, since: std::time::SystemTime) -> Vec<(String, String)> {
        if calls_since(&self.root, since) {
            vec![(String::new(), String::new())]
        } else {
            Vec::new()
        }
    }

    /// `xcodebuild test` with `-only-testing` for each property chosen, each once; every test
    /// where a source changed since, as `whole` says.
    fn only(
        &self,
        chosen: &[(&Module, &Property)],
        whole: &[Whole],
        build: &[String],
    ) -> Invocation {
        if !whole.is_empty() {
            return self.everything(build);
        }
        let mut only: Vec<String> = Vec::new();
        for (_, property) in chosen {
            let word = format!("-only-testing:{}", only_testing(&property.id));
            if !only.contains(&word) {
                only.push(word);
            }
        }
        self.invocation("test", &[only, build.to_vec()].concat())
    }

    fn test_runtime(
        &self,
        _module: &Module,
        _task: Option<&str>,
        _fallback: &Path,
    ) -> Result<crate::runtime::TestRuntime, String> {
        Err(
            "xcodebuild runs the tests in a bundle its test runner loads, which fuzz doesn't \
             start"
                .to_string(),
        )
    }
}

#[cfg(test)]
mod tests;
