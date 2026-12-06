//! cargo, as the Rust edition's `hosts` binding (E19) has it: `cargo test`, every test of the
//! members in scope on a first run; after, the test binaries built first (`cargo test --no-run`,
//! [`super::built`]), then one call for the properties chosen, `-p <package>` and `--lib`, `--test
//! <stem>` and the rest as each property's binary is, and `-- --exact` with each property's path.
//! cargo runs the tests each time, so nothing is up to date, and `--no-fail-fast` runs every
//! binary when one fails. The settings reach the tests as variables, which cargo passes on.
//!
//! proptastic's files are in the workspace's target directory, `target/proptastic`, shared by
//! every package, unless `PROPTASTIC_DIR` says: a whole path for every package, or a path that
//! each package's tests, which cargo runs in the package's directory, place under it.

use std::path::{Path, PathBuf};

use proptastic_files::manifest::{self, Property};

use super::{Package, Workspace, binaries, target};
use crate::{Host, Invocation, Module, Whole};

/// Where proptastic writes, in the workspace's target directory, unless `PROPTASTIC_DIR` says.
pub const FILES: &str = "proptastic";

/// cargo, as the PATH finds it.
const PROGRAM: &str = "cargo";

/// The option that runs cargo on a workspace from elsewhere, after its subcommand.
pub const MANIFEST_PATH: &str = "--manifest-path";

/// A Cargo workspace's tests, run from `scope`: the directory proptastic was pointed at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cargo {
    pub workspace: Workspace,
    /// The directory the CLI runs in: the workspace's root, or a member's.
    pub scope: PathBuf,
    /// `PROPTASTIC_DIR`, where it's set.
    pub files: Option<String>,
}

impl Cargo {
    /// `workspace`'s tests, run from `scope` by `cargo`, as a person types it, the PATH's that
    /// read the workspace; `files` is `PROPTASTIC_DIR`'s.
    pub fn at(workspace: Workspace, scope: &Path, files: Option<&str>) -> Cargo {
        Cargo {
            workspace,
            scope: scope.to_path_buf(),
            files: files.map(str::to_string),
        }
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
        "cargo"
    }

    /// Whether `property` is one of the members' the CLI runs, by the package its binary id
    /// names.
    fn owns(&self, property: &Property) -> bool {
        let binary = property.class.split(' ').next().unwrap_or_default();
        let (package, _) = target(binary);
        self.members().iter().any(|member| member.name == package)
    }

    /// The members' test binaries built and said as JSON, their diagnostics written for a
    /// person, so the CLI knows which binaries there are. Only the build's own words of `build`
    /// go to it, not those after its `--`.
    fn build(&self, build: &[String]) -> Option<Invocation> {
        let cargos = build.iter().take_while(|word| *word != "--");
        let mut args = words(&[
            "test",
            "--no-run",
            "--message-format=json-render-diagnostics",
        ]);
        args.extend(self.selection());
        args.extend(cargos.cloned());
        Some(self.invocation(args))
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

    fn files(&self) -> PathBuf {
        match &self.files {
            Some(dir) => self.scope.join(dir),
            None => self.workspace.target.join(FILES),
        }
    }

    /// Every test of the members in scope, every binary's when one fails.
    fn everything(&self, build: &[String]) -> Invocation {
        let mut args = words(&["test", "--no-fail-fast"]);
        args.extend(self.selection());
        args.extend(build.iter().cloned());
        self.invocation(args)
    }

    /// One call for the properties `chosen`: each one's package and target, and its path, exact.
    /// A property with no test's path isn't among them. A class run whole is Java's: libtest
    /// can't choose a test by its file.
    fn only(
        &self,
        chosen: &[(&Module, &Property)],
        _whole: &[Whole],
        build: &[String],
    ) -> Invocation {
        let mut packages = Vec::new();
        let mut targets: Vec<Vec<&str>> = Vec::new();
        let mut paths = Vec::new();
        for (binary, path) in chosen.iter().filter_map(|(_, property)| tested(property)) {
            let (package, flag) = target(binary);
            once(&mut packages, package);
            if !targets.contains(&flag) {
                targets.push(flag);
            }
            once(&mut paths, path);
        }
        let mut args = words(&["test", "--no-fail-fast"]);
        args.extend(
            packages
                .iter()
                .flat_map(|package| ["-p".to_string(), package.clone()]),
        );
        args.extend(targets.iter().flat_map(|flag| words(flag)));
        args.extend(build.iter().cloned());
        if !build.iter().any(|word| word == "--") {
            args.push("--".to_string());
        }
        args.push("--exact".to_string());
        args.extend(paths);
        self.invocation(args)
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
