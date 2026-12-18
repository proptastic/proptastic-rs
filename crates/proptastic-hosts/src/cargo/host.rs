//! cargo, as the Rust edition's `hosts` binding (E19) has it: `cargo test`, every test of the
//! members in scope on a first run; after, the test binaries built first (`cargo test --no-run`,
//! [`super::built`]), then one call for the properties chosen, `-p <package>` and `--lib`, `--test
//! <stem>` and the rest as each property's binary is, and `-- --exact` with each property's path.
//! cargo runs the tests each time, so nothing is up to date, and `--no-fail-fast` runs every
//! binary when one fails. The settings reach the tests as variables, which cargo passes on.
//!
//! `example` checks a pinned line compiles with `cargo test --no-run` and the property's own
//! package and target, before it runs the property.
//!
//! Where nextest is installed, it runs the tests instead, [`super::nextest`]: the same build
//! first, then `cargo nextest run` with the same packages and targets, and the properties chosen
//! by its filterset. `--no-tests=warn` has it pass a run with no test in it, as cargo's does.
//!
//! proptastic's files are in the workspace's target directory, `target/proptastic`, shared by
//! every package, unless `PROPTASTIC_DIR` says: a whole path for every package, or a path that
//! each package's tests, which cargo runs in the package's directory, place under it. Tests run
//! apart from the CLI may have saved in a target directory of their own inside it, as
//! cargo-llvm-cov builds in `target/llvm-cov-target`: `example`, `explain` and `corpus` read
//! whichever of those last registered a property ([`Host::ran`]).

use std::path::{Path, PathBuf};

use proptastic_files::manifest::{self, Property};

use super::{Package, Workspace, added, binaries, nextest, target};
use crate::{Host, Invocation, Module, Whole};

/// Where proptastic writes, in the workspace's target directory, unless `PROPTASTIC_DIR` says.
pub const FILES: &str = "proptastic";

/// The file cargo keeps at a target directory's root.
const RUSTC_INFO: &str = ".rustc_info.json";

/// cargo, as the PATH finds it.
const PROGRAM: &str = "cargo";

/// The library's coverage probes, as cargo names the package: the crate whose callbacks a binary
/// with coverage counters links.
pub const PROBES: &str = "proptastic-probes";

/// The option that runs cargo on a workspace from elsewhere, after its subcommand.
pub const MANIFEST_PATH: &str = "--manifest-path";

/// A Cargo workspace's tests, run from `scope`: the directory proptastic was pointed at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cargo {
    /// The workspace the tests are in.
    pub workspace: Workspace,
    /// The directory the CLI runs in: the workspace's root, or a member's.
    pub scope: PathBuf,
    /// `PROPTASTIC_DIR`, where it's set.
    pub files: Option<String>,
    /// Whether nextest runs the tests, where it's installed.
    pub nextest: bool,
}

impl Cargo {
    /// `workspace`'s tests, run from `scope` by `cargo`, as a person types it, the PATH's that
    /// read the workspace; `files` is `PROPTASTIC_DIR`'s.
    pub fn at(workspace: Workspace, scope: &Path, files: Option<&str>) -> Cargo {
        Cargo {
            workspace,
            scope: scope.to_path_buf(),
            files: files.map(str::to_string),
            nextest: false,
        }
    }

    /// The same, its tests run by nextest when `nextest` says so.
    pub fn on_nextest(self, nextest: bool) -> Cargo {
        Cargo { nextest, ..self }
    }

    /// The members the CLI runs: those in the scope's directory or under it, or every one when
    /// none is.
    pub fn members(&self) -> Vec<&Package> {
        let inside: Vec<&Package> = self
            .workspace
            .packages
            .iter()
            .filter(|package| package.dir.starts_with(&self.scope))
            .collect();
        if inside.is_empty() {
            self.workspace.packages.iter().collect()
        } else {
            inside
        }
    }

    /// The members' test binaries built and said as JSON, their diagnostics written for a
    /// person, so the CLI knows which binaries there are, and `fuzz` can run them. Only the
    /// build's own words of `build` go to it, not those after its `--`.
    pub fn test_binaries(&self, build: &[String]) -> Invocation {
        let cargos = build.iter().take_while(|word| *word != "--");
        let mut args = words(&[
            "test",
            "--no-run",
            "--message-format=json-render-diagnostics",
        ]);
        args.extend(self.selection());
        args.extend(cargos.cloned());
        self.invocation(args)
    }

    /// The test binaries of the properties `chosen` alone, `-p` and the target of each, built and
    /// said as JSON into `target`, a target directory of their own, as `fuzz` builds them with
    /// coverage counters (E21): cargo fingerprints a wrapper's path but not what it adds, so
    /// instrumented and plain artifacts never share a directory. `--no-fail-fast` builds on past
    /// a binary that fails to link, so the probes' rlib is there for the build that hands it to
    /// one. A property no test's path names can't be armed alone, so it adds nothing; with none,
    /// the members in scope are built. Only the build's own words of `build` go to it.
    pub fn covered_binaries(
        &self,
        chosen: &[(&Module, &Property)],
        target: &Path,
        build: &[String],
    ) -> Invocation {
        let tests: Vec<(&str, &str)> = chosen
            .iter()
            .filter_map(|(_, property)| tested(property))
            .collect();
        let selection = if tests.is_empty() {
            self.selection()
        } else {
            selected(&tests)
        };
        let mut args = words(&[
            "test",
            "--no-run",
            "--no-fail-fast",
            "--message-format=json-render-diagnostics",
        ]);
        args.extend(selection);
        args.extend(build.iter().take_while(|word| *word != "--").cloned());
        args.extend(["--target-dir".to_string(), target.display().to_string()]);
        self.invocation(args)
    }

    /// `--workspace` when every member is in scope, else `-p` for each that is.
    fn selection(&self) -> Vec<String> {
        let members = self.members();
        if members.len() == self.workspace.packages.len() {
            return words(&["--workspace"]);
        }
        members
            .iter()
            .flat_map(|member| ["-p".to_string(), member.name.clone()])
            .collect()
    }

    /// cargo, run with `args` in the scope.
    fn invocation(&self, args: Vec<String>) -> Invocation {
        Invocation {
            program: vec![PROGRAM.to_string()],
            args,
            dir: self.scope.clone(),
            elsewhere: MANIFEST_PATH,
        }
    }

    /// The tests run with `args`, after the runner's own words: `cargo test --no-fail-fast`, or
    /// `cargo nextest run --no-fail-fast --no-tests=warn`.
    fn running(&self, args: Vec<String>) -> Invocation {
        let (program, before): (&[&str], &[&str]) = if self.nextest {
            (
                &[PROGRAM, nextest::SUBCOMMAND],
                &["run", "--no-fail-fast", "--no-tests=warn"],
            )
        } else {
            (&[PROGRAM], &["test", "--no-fail-fast"])
        };
        Invocation {
            program: words(program),
            ..self.invocation([words(before), args].concat())
        }
    }
}

/// The target directories of their own inside `target`: each with `.rustc_info.json`, which cargo
/// keeps at a target directory's root and never in `<triple>` inside it, as the library tells one
/// where it saves (proptastic-rs#154).
fn targets_within(target: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(target).into_iter().flatten().flatten();
    entries
        .map(|entry| entry.path())
        .filter(|dir| dir.join(RUSTC_INFO).is_file())
        .collect()
}

/// When `files`' manifest was last written, where it has one.
fn written(files: &Path) -> Option<std::time::SystemTime> {
    let manifest = std::fs::metadata(files.join(manifest::FILE));
    manifest.and_then(|metadata| metadata.modified()).ok()
}

/// The module whose tests are in `dir`, with proptastic's directory `files`.
fn module(dir: &Path, files: PathBuf) -> Module {
    Module {
        dir: dir.to_path_buf(),
        files,
        path: String::new(),
    }
}

/// A property's binary id and test's path, from its id, `bank::transfers keeps_the_total`: none
/// for a property named by its own `.id(…)`, which no test's path names.
fn tested(property: &Property) -> Option<(&str, &str)> {
    property.id.split_once(' ')
}

/// The package `property`'s binary id names: its class's first word.
fn package_of(property: &Property) -> &str {
    let binary = property.class.split(' ').next().unwrap_or_default();
    target(binary).0
}

/// `-p` for each package of `tests`, each a binary id and a test's path, then cargo's flag for
/// each binary's target, each once.
fn selected(tests: &[(&str, &str)]) -> Vec<String> {
    let mut packages = Vec::new();
    let mut targets: Vec<Vec<&str>> = Vec::new();
    for (binary, _) in tests {
        let (package, flag) = target(binary);
        once(&mut packages, package);
        if !targets.contains(&flag) {
            targets.push(flag);
        }
    }
    let mut args: Vec<String> = packages
        .iter()
        .flat_map(|package| ["-p".to_string(), package.clone()])
        .collect();
    args.extend(targets.iter().flat_map(|flag| words(flag)));
    args
}

/// Each of `words`, owned.
fn words(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| (*word).to_string()).collect()
}

/// Puts `word` at the end of `words`, unless it's there.
fn once(words: &mut Vec<String>, word: &str) {
    if !words.iter().any(|had| had == word) {
        words.push(word.to_string());
    }
}

impl Host for Cargo {
    fn name(&self) -> &'static str {
        if self.nextest { "nextest" } else { "cargo" }
    }

    /// Whether `property` is one of the members' the CLI runs, by the package its binary id
    /// names.
    fn owns(&self, property: &Property) -> bool {
        let package = package_of(property);
        self.members().iter().any(|member| member.name == package)
    }

    /// Whether `property` has a test's path, which cargo and nextest choose a test by.
    fn alone(&self, property: &Property) -> bool {
        tested(property).is_some()
    }

    /// The directory of the package its binary id names, which cargo runs its tests in; the
    /// module's when the workspace has no such member.
    fn home(&self, module: &Module, property: &Property) -> PathBuf {
        let package = package_of(property);
        self.workspace
            .packages
            .iter()
            .find(|member| member.name == package)
            .map_or_else(|| module.dir.clone(), |member| member.dir.clone())
    }

    /// The directories of the members in scope, as cargo runs each one's tests in its own.
    fn homes(&self) -> Vec<PathBuf> {
        self.members()
            .iter()
            .map(|member| member.dir.clone())
            .collect()
    }

    /// The members' test binaries built, [`Cargo::test_binaries`].
    fn build(&self, build: &[String]) -> Option<Invocation> {
        Some(self.test_binaries(build))
    }

    /// The test binaries of the properties `chosen` alone, built and not run: `-p` and the target
    /// of each, or the members in scope for a property no test's path names.
    fn compile(&self, chosen: &[(&Module, &Property)]) -> Option<Invocation> {
        let tests: Vec<(&str, &str)> = chosen
            .iter()
            .filter_map(|(_, property)| tested(property))
            .collect();
        let selection = if tests.is_empty() {
            self.selection()
        } else {
            selected(&tests)
        };
        Some(self.invocation([words(&["test", "--no-run"]), selection].concat()))
    }

    /// The binary ids of the test binaries cargo said it built.
    fn built(&self, said: &str) -> Vec<String> {
        binaries(said, &self.workspace.packages)
            .into_iter()
            .map(|binary| binary.id)
            .collect()
    }

    /// Whether `property` has a test's path, and its binary was `built`.
    fn runs(&self, property: &Property, built: &[String]) -> bool {
        tested(property).is_some_and(|(binary, _)| built.iter().any(|id| id == binary))
    }

    /// The binary id `property`'s id starts with, when it has a test's path.
    fn binary<'a>(&self, property: &'a Property) -> Option<&'a str> {
        tested(property).map(|(binary, _)| binary)
    }

    /// The workspace's shared directory, or with a relative `PROPTASTIC_DIR`, each member's in
    /// scope, where it has a manifest.
    fn registered(&self) -> Vec<Module> {
        let modules = match self
            .files
            .as_deref()
            .filter(|dir| Path::new(dir).is_relative())
        {
            Some(each) => self
                .members()
                .iter()
                .map(|member| module(&member.dir, member.dir.join(each)))
                .collect(),
            None => vec![module(&self.workspace.root, self.files())],
        };
        modules
            .into_iter()
            .filter(|module| module.files.join(manifest::FILE).is_file())
            .collect()
    }

    /// Where the tests last saved, when `PROPTASTIC_DIR` doesn't say: the workspace's target
    /// directory's own, or a target directory's of its own inside it, as cargo-llvm-cov's
    /// `target/llvm-cov-target` is, whichever manifest was written last (proptastic-rs#152); of
    /// two written at once, the one whose path sorts last, `target/proptastic` before any inside.
    fn ran(&self) -> Vec<Module> {
        if self.files.is_some() {
            return self.registered();
        }
        let within = targets_within(&self.workspace.target);
        let stores = std::iter::once(self.files()).chain(within.iter().map(|dir| dir.join(FILES)));
        let last = stores
            .filter_map(|files| Some((written(&files)?, files)))
            .max_by(|one, other| one.cmp(other));
        last.map(|(_, files)| module(&self.workspace.root, files))
            .into_iter()
            .collect()
    }

    fn files(&self) -> PathBuf {
        match &self.files {
            Some(dir) => self.scope.join(dir),
            None => self.workspace.target.join(FILES),
        }
    }

    /// Every test of the members in scope, every binary's when one fails.
    fn everything(&self, build: &[String]) -> Invocation {
        self.running([self.selection(), build.to_vec()].concat())
    }

    /// The test binaries of the members in scope with a source changed since `since` that calls
    /// `for_all(`, to run whole: each whose crate the source is in ([`added`]).
    fn added(&self, _module: &Module, since: std::time::SystemTime) -> Vec<(String, String)> {
        added::changed(&self.members(), since)
            .into_iter()
            .map(|binary| (binary, String::new()))
            .collect()
    }

    /// One call for the properties `chosen`: each one's package and target, and its path, exact,
    /// after `--` to cargo's or in nextest's filterset. A property with no test's path isn't among
    /// them. A binary in `whole` runs every test it has, as libtest can't choose a test by its
    /// file: in nextest's filterset by its binary id, and under cargo by its target with nothing
    /// after `--`, so the other binaries' run whole too.
    fn only(
        &self,
        chosen: &[(&Module, &Property)],
        whole: &[Whole],
        build: &[String],
    ) -> Invocation {
        let mut tests: Vec<(&str, &str)> = Vec::new();
        for test in chosen.iter().filter_map(|(_, property)| tested(property)) {
            if !tests.contains(&test) {
                tests.push(test);
            }
        }
        let binaries: Vec<(&str, &str)> = whole.iter().map(|w| (w.class.as_str(), "")).collect();
        let mut args = selected(&[tests.as_slice(), binaries.as_slice()].concat());
        if self.nextest {
            let mut filters = vec![nextest::filterset(tests)];
            filters.extend(
                binaries
                    .iter()
                    .map(|(binary, _)| format!("binary_id({binary})")),
            );
            let filters: Vec<String> = filters.into_iter().filter(|f| !f.is_empty()).collect();
            args.extend(words(&["-E", &filters.join(" | ")]));
            args.extend(build.iter().cloned());
            return self.running(args);
        }
        args.extend(build.iter().cloned());
        if !whole.is_empty() {
            return self.running(args);
        }
        if !build.iter().any(|word| word == "--") {
            args.push("--".to_string());
        }
        args.push("--exact".to_string());
        let mut paths = Vec::new();
        for (_, path) in tests {
            once(&mut paths, path);
        }
        args.extend(paths);
        self.running(args)
    }

    fn test_runtime(
        &self,
        _module: &Module,
        _task: Option<&str>,
        _fallback: &Path,
    ) -> Result<crate::runtime::TestRuntime, String> {
        Err("cargo runs a test binary, with no JVM or class path".to_string())
    }
}

#[cfg(test)]
mod tests;
