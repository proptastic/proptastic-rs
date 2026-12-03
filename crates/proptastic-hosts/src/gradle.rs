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

use proptastic_files::manifest::{self, Property};

use crate::{Invocation, Module};

/// Gradle's settings files, which mark the top of a build.
const SETTINGS: &[&str] = &["settings.gradle.kts", "settings.gradle"];

/// The test task a property runs under. The manifest doesn't say which task ran a property yet, so
/// it's Gradle's own, `test`.
pub const TASK: &str = "test";

/// Where proptastic writes in a module, unless `PROPTASTIC_DIR` says.
pub const FILES: &str = "build/proptastic";

/// Directories no module is in, or that are a module's own output: not looked in for modules.
const NOT_MODULES: &[&str] = &["build", "src", "node_modules", "target", "out", "gradle"];

/// How deep under the project a module is looked for.
const DEPTH: usize = 6;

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
        let program = wrapper(scope, &root)
            .map(|wrapper| program_of(&wrapper))
            .or_else(|| on_path("gradle", path?).map(|gradle| vec![gradle]))?;
        Some(Gradle {
            scope: scope.to_path_buf(),
            root,
            modules,
            program,
            files: files.map(str::to_string),
        })
    }

    /// The modules within `scope` that have a manifest, in order of their directories: those
    /// whose properties have run since their files were made.
    pub fn registered(&self) -> Vec<Module> {
        if let Some(files) = self
            .files
            .as_deref()
            .filter(|dir| Path::new(dir).is_absolute())
        {
            let shared = PathBuf::from(files);
            let registered = shared.join(manifest::FILE).is_file();
            return registered
                .then(|| self.module(&self.scope))
                .into_iter()
                .collect();
        }
        let mut found = Vec::new();
        self.look(&self.scope, 0, &mut found);
        found.sort_by(|a, b| a.dir.cmp(&b.dir));
        found
    }

    /// Looks in `dir`, `depth` below the scope, for modules with a manifest.
    fn look(&self, dir: &Path, depth: usize, found: &mut Vec<Module>) {
        let module = self.module(dir);
        if module.files.join(manifest::FILE).is_file() {
            found.push(module);
        }
        if depth == DEPTH {
            return;
        }
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.filter_map(Result::ok) {
            let name = entry.file_name().to_string_lossy().into_owned();
            let skipped = name.starts_with('.') || NOT_MODULES.contains(&name.as_str());
            if !skipped && entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                self.look(&entry.path(), depth + 1, found);
            }
        }
    }

    /// The module whose directory is `dir`.
    pub fn module(&self, dir: &Path) -> Module {
        let files = match &self.files {
            Some(files) => dir.join(files),
            None => dir.join(FILES),
        };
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

    /// Every test the build has in `scope`, forced to run: the first run, before any manifest.
    pub fn everything(&self, build: &[String]) -> Invocation {
        let mut args = vec![TASK.to_string(), "--rerun".to_string()];
        args.extend(build.iter().cloned());
        self.invocation(args)
    }

    /// Only the properties `chosen`, each with the module it's in, forced to run: each module's
    /// test task once, with a `--tests` for each of its properties, in the order given.
    pub fn only(&self, chosen: &[(&Module, &Property)], build: &[String]) -> Invocation {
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
        }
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

/// The wrapper nearest `scope`: in it or a directory above it, up to the build's `root`, and past
/// that to the top of the repository it's in, where a build nested in another finds the wrapper
/// they share. Outside a repository, no further than `root`.
fn wrapper(scope: &Path, root: &Path) -> Option<PathBuf> {
    let top = root
        .ancestors()
        .find(|dir| dir.join(".git").exists())
        .unwrap_or(root);
    for dir in scope.ancestors() {
        let candidate = dir.join(WRAPPER);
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
/// lose the bit. On Windows, `gradlew.bat` runs as it is.
fn program_of(wrapper: &Path) -> Vec<String> {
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
/// there, `gradle.bat`, as Windows adds only `.exe` itself.
fn on_path(name: &str, path: &str) -> Option<String> {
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
mod tests;
