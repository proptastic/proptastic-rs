//! Gradle, as the Java edition's `hosts` binding (E19) has it: `./gradlew <task> --rerun`, or
//! `gradle` without a wrapper, with `--tests 'Class.method'` once for each property chosen.
//! `--rerun` makes the test task run when only the environment changed, which Gradle would
//! otherwise call up to date, and the settings reach the tests as variables. Each module keeps
//! proptastic's files under its own `build/proptastic`.
//!
//! A task's options apply to the task named before them, so in a build of several modules each
//! module's test task is named by its path, `:core:test`, with its own `--tests`: a filter given to
//! every module's task would fail the modules where it matches nothing.

use std::path::{Path, PathBuf};

use proptastic_files::manifest::Property;

use crate::{Host, Invocation, Module};

/// Gradle's settings files, which mark the top of a build.
const SETTINGS: &[&str] = &["settings.gradle.kts", "settings.gradle"];

/// The test task a property runs under. The manifest doesn't say which task ran a property yet, so
/// it's Gradle's own, `test`.
pub const TASK: &str = "test";

/// Where proptastic writes in a module, unless `PROPTASTIC_DIR` says.
pub const FILES: &str = "build/proptastic";

/// A Gradle build, run from `scope`: the directory proptastic was pointed at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gradle {
    /// The directory the CLI runs in: the project's, or a module's within a bigger build.
    pub scope: PathBuf,
    /// The top of the build, where its settings are; `scope` when it has none.
    pub root: PathBuf,
    /// Whether the build has modules of its own, by its settings' `include`.
    pub modules: bool,
    /// The command Gradle runs with: the wrapper, else `gradle` from the PATH.
    pub program: Vec<String>,
    /// `PROPTASTIC_DIR`, where it's set.
    pub files: Option<String>,
}

impl Gradle {
    /// The build `scope` is in, run by the wrapper nearest it, else by `gradle` on `path`, the
    /// PATH's value; `files` is `PROPTASTIC_DIR`'s. `None` when there's neither a wrapper nor
    /// Gradle on the PATH.
    pub fn at(scope: &Path, path: Option<&str>, files: Option<&str>) -> Option<Gradle> {
        let root = scope
            .ancestors()
            .find(|dir| SETTINGS.iter().any(|file| dir.join(file).is_file()))
            .unwrap_or(scope)
            .to_path_buf();
        let modules = SETTINGS.iter().any(|file| {
            std::fs::read_to_string(root.join(file)).is_ok_and(|text| text.contains("include"))
        });
        let program = crate::wrapper(scope, &root, WRAPPER)
            .map(|wrapper| crate::program_of(&wrapper))
            .or_else(|| crate::on_path("gradle", path?).map(|gradle| vec![gradle]))?;
        Some(Gradle {
            scope: scope.to_path_buf(),
            root,
            modules,
            program,
            files: files.map(str::to_string),
        })
    }

    /// The module whose directory is `dir`.
    pub fn module(&self, dir: &Path) -> Module {
        let files = crate::files_of(dir, self.files.as_deref(), FILES);
        let inside = dir.strip_prefix(&self.root).unwrap_or(Path::new(""));
        let names: Vec<String> = inside
            .components()
            .map(|part| part.as_os_str().to_string_lossy().into_owned())
            .collect();
        Module {
            dir: dir.to_path_buf(),
            files,
            path: format!(":{}", names.join(":")),
        }
    }

    /// `module`'s test task: `test` in a build of one module, else by its path, `:core:test`.
    fn task(&self, module: &Module) -> String {
        if !self.modules {
            return TASK.to_string();
        }
        match module.path.as_str() {
            ":" => format!(":{TASK}"),
            path => format!("{path}:{TASK}"),
        }
    }

    fn invocation(&self, args: Vec<String>) -> Invocation {
        Invocation {
            program: self.program.clone(),
            args,
            dir: self.scope.clone(),
            elsewhere: "-p",
        }
    }
}

impl Host for Gradle {
    fn name(&self) -> &'static str {
        "Gradle"
    }

    fn registered(&self) -> Vec<Module> {
        crate::registered(&self.scope, self.files.as_deref(), &|dir| self.module(dir))
    }

    /// Every test the build has in `scope`, forced to run: the first run, before any manifest.
    fn everything(&self, build: &[String]) -> Invocation {
        let mut args = vec![TASK.to_string(), "--rerun".to_string()];
        args.extend(build.iter().cloned());
        self.invocation(args)
    }

    /// Only the properties `chosen`, each with the module it's in, forced to run: each module's
    /// test task once, with a `--tests` for each of its properties, in the order given.
    fn only(&self, chosen: &[(&Module, &Property)], build: &[String]) -> Invocation {
        let mut args: Vec<String> = Vec::new();
        let mut modules: Vec<&Module> = Vec::new();
        for (module, _) in chosen {
            if !modules.contains(module) {
                modules.push(module);
            }
        }
        for module in modules {
            args.push(self.task(module));
            args.push("--rerun".to_string());
            for (_, property) in chosen.iter().filter(|(theirs, _)| *theirs == module) {
                args.push("--tests".to_string());
                args.push(filter(property));
            }
        }
        args.extend(build.iter().cloned());
        self.invocation(args)
    }
}

/// The `--tests` filter that selects `property`: its class and method, `com.example.SortTest.sortKeepsSize`.
pub fn filter(property: &Property) -> String {
    format!("{}.{}", property.class, property.method)
}

/// The wrapper's file on this system.
const WRAPPER: &str = if cfg!(windows) {
    "gradlew.bat"
} else {
    "gradlew"
};

#[cfg(test)]
mod tests;
