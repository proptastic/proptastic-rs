//! Gradle, as the Java edition's `hosts` binding (E19) has it: `./gradlew <task> --rerun`, or
//! `gradle` without a wrapper, with `--tests 'Class.method'` once for each property chosen.
//! `--rerun` makes the test task run when only the environment changed, which Gradle would
//! otherwise call up to date, and the settings reach the tests as variables. Each module keeps
//! proptastic's files under its own `build/proptastic`.
//!
//! A task's options apply to the task named before them, so in a build of several modules each
//! module's test task is named by its path, `:core:test`, with its own `--tests`: a filter given to
//! every module's task would fail the modules where it matches nothing. Each property runs under
//! the task the manifest says ran it (decision 75), `docsTest` beside `test`.
//!
//! Where it matters, Gradle itself is asked for the build's projects, [`Gradle::ask`]: each one's
//! path, its directory and its test tasks, from an init script that prints them once the projects
//! are configured. A project's directory needn't be its path (`project(":app").projectDir =
//! file("applications/app")`), and a first run runs every test task, not only `test`.
//!
//! Gradle stops at the first test task that fails, so where several run it's told `--continue`:
//! a failure in one module leaves none of the others' properties unrun, nor unregistered.
//!
//! `--rerun` came with Gradle 7.6. An older Gradle, read from the wrapper's properties or from
//! `gradle --version`, is run with `--rerun-tasks` instead, which runs every task again, compiling
//! included: slower, but the tests run.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use proptastic_files::manifest::Property;

use crate::private::Private;
use crate::{Host, Invocation, Module, Whole};

/// Gradle's settings files, which mark the top of a build.
const SETTINGS: &[&str] = &["settings.gradle.kts", "settings.gradle"];

/// The test task a property runs under when the manifest doesn't say: Gradle's own, `test`.
pub const TASK: &str = "test";

/// Where proptastic writes in a module, unless `PROPTASTIC_DIR` says.
pub const FILES: &str = "build/proptastic";

/// The first Gradle with `--rerun`.
pub const RERUN: (u32, u32) = (7, 6);

/// The first Gradle with `--no-configuration-cache`, which the projects' query needs so a cached
/// configuration doesn't skip the script.
const NO_CACHE: (u32, u32) = (6, 6);

/// The init script that prints each project of the build: its path, its directory and its test
/// tasks, a tab between, after a mark no build prints.
const PROJECTS: &str = r#"gradle.projectsEvaluated {
    rootProject.allprojects { p ->
        def tests = p.tasks.withType(Test).collect { it.name }.sort().join(',')
        println "proptastic-project\t${p.path}\t${p.projectDir}\t${tests}"
    }
}
"#;

/// A project of the build, as Gradle says it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    /// Its path, `:core`, or `:` for the build's root.
    pub path: String,
    /// Its directory.
    pub dir: PathBuf,
    /// Its test tasks' names, in order: `docsTest`, `test`.
    pub tests: Vec<String>,
}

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
    /// Gradle's version, major and minor, where it could be read.
    pub version: Option<(u32, u32)>,
    /// The build's projects, once Gradle has said them ([`Gradle::ask`]).
    pub projects: Option<Vec<Project>>,
    /// Where the files handed to Gradle go, each in a directory of its own: the system's temporary
    /// directory but in tests.
    temp: PathBuf,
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
        let wrapper = crate::wrapper(scope, &root, WRAPPER);
        let (program, version) = match wrapper {
            Some(wrapper) => (crate::program_of(&wrapper), wrapped(&wrapper)),
            None => {
                let gradle = crate::on_path("gradle", path?)?;
                let version = said_version(&gradle);
                (vec![gradle], version)
            }
        };
        Some(Gradle {
            scope: scope.to_path_buf(),
            root,
            modules,
            program,
            files: files.map(str::to_string),
            version,
            projects: None,
            temp: std::env::temp_dir(),
        })
    }

    /// Whether this Gradle has `--rerun`: 7.6 or later, or a version that couldn't be read.
    pub fn reruns(&self) -> bool {
        self.version.is_none_or(|version| version >= RERUN)
    }

    /// Asks Gradle for the build's projects, keeping them when it says; a build that can't say,
    /// as one that doesn't configure, keeps none, and its paths are its directories'.
    pub fn ask(&mut self) {
        self.projects = self.query();
    }

    /// The projects Gradle says the build has, by the init script, run from the scope.
    fn query(&self) -> Option<Vec<Project>> {
        let private = Private::under(&self.temp).ok()?;
        let script = private.file("projects.gradle");
        std::fs::write(&script, PROJECTS).ok()?;
        let (program, rest) = self.program.split_first()?;
        let mut command = Command::new(program);
        command.args(rest).arg("-q");
        if self.version.is_none_or(|version| version >= NO_CACHE) {
            command.arg("--no-configuration-cache");
        }
        let output = command
            .arg("-I")
            .arg(&script)
            .arg("help")
            .current_dir(&self.scope)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output();
        let output = output.ok().filter(|output| output.status.success())?;
        let projects = projects(&String::from_utf8_lossy(&output.stdout));
        (!projects.is_empty()).then_some(projects)
    }

    /// The module whose directory is `dir`: its path as Gradle says it, where it has, else as its
    /// directory under the build's top reads, `app/web` as `:app:web`.
    pub fn module(&self, dir: &Path) -> Module {
        let files = crate::files_of(dir, self.files.as_deref(), FILES);
        let said = self.projects.as_ref().and_then(|projects| {
            projects
                .iter()
                .find(|project| same(&project.dir, dir))
                .map(|project| project.path.clone())
        });
        let path = said.unwrap_or_else(|| {
            let inside = dir.strip_prefix(&self.root).unwrap_or(Path::new(""));
            let names: Vec<String> = inside
                .components()
                .map(|part| part.as_os_str().to_string_lossy().into_owned())
                .collect();
            format!(":{}", names.join(":"))
        });
        Module {
            dir: dir.to_path_buf(),
            files,
            path,
        }
    }

    /// The test tasks a first run runs, by name, from the scope: every one the projects within it
    /// have, `test` first; `test` alone when Gradle hasn't said.
    pub fn test_tasks(&self) -> Vec<String> {
        let mut names: Vec<String> = vec![TASK.to_string()];
        let inside = self
            .projects
            .iter()
            .flatten()
            .filter(|project| within(&project.dir, &self.scope));
        for name in inside.flat_map(|project| &project.tests) {
            if !names.contains(name) {
                names.push(name.clone());
            }
        }
        names
    }

    /// `module`'s task `name`: by name alone in a build of one module, else by its path,
    /// `:core:docsTest`.
    fn task(&self, module: &Module, name: &str) -> String {
        if !self.modules {
            return name.to_string();
        }
        match module.path.as_str() {
            ":" => format!(":{name}"),
            path => format!("{path}:{name}"),
        }
    }

    /// The command that runs `tasks`, each with its `--tests` filters, forced to run: `--rerun`
    /// after each where Gradle has it, else `--rerun-tasks` once; and on past one that fails, when
    /// `several` test tasks run.
    fn forced(
        &self,
        tasks: Vec<(String, Vec<String>)>,
        several: bool,
        build: &[String],
    ) -> Invocation {
        let mut args: Vec<String> = Vec::new();
        for (task, filters) in tasks {
            args.push(task);
            if self.reruns() {
                args.push("--rerun".to_string());
            }
            for filter in filters {
                args.push("--tests".to_string());
                args.push(filter);
            }
        }
        if !self.reruns() {
            args.push("--rerun-tasks".to_string());
        }
        if several {
            args.push("--continue".to_string());
        }
        args.extend(build.iter().cloned());
        Invocation {
            program: self.program.clone(),
            args,
            dir: self.scope.clone(),
            elsewhere: "-p",
        }
    }
}

impl Host for Gradle {
    fn test_runtime(
        &self,
        module: &Module,
        task: Option<&str>,
        fallback: &Path,
    ) -> Result<crate::runtime::TestRuntime, String> {
        let private = Private::under(&self.temp)?;
        let script = private.file("runtime.gradle");
        std::fs::write(&script, crate::runtime::RUNTIME)
            .map_err(|error| format!("couldn't write {}: {error}", script.display()))?;
        let target = match module.path.as_str() {
            "" | ":" => ":proptasticRuntime".to_string(),
            path => format!("{path}:proptasticRuntime"),
        };
        let script_arg = script.display().to_string();
        let mut args = vec!["-q"];
        if self.version.is_none_or(|version| version >= NO_CACHE) {
            args.push("--no-configuration-cache");
        }
        args.extend(["-I", script_arg.as_str(), target.as_str()]);
        let said = crate::runtime::asked(&self.program, &args, &self.root);
        let task = task.unwrap_or(TASK);
        crate::runtime::from_lines(&said?, task, fallback)
            .ok_or_else(|| format!("Gradle said no test task {task} in {}", module.path))
    }

    fn name(&self) -> &'static str {
        "Gradle"
    }

    fn files(&self) -> PathBuf {
        crate::files_of(&self.scope, self.files.as_deref(), FILES)
    }

    fn registered(&self) -> Vec<Module> {
        crate::registered(&self.scope, self.files.as_deref(), &|dir| self.module(dir))
    }

    /// Every test task the build has in `scope`, forced to run: the first run, before any
    /// manifest.
    fn everything(&self, build: &[String]) -> Invocation {
        let tasks: Vec<_> = self
            .test_tasks()
            .into_iter()
            .map(|task| (task, Vec::new()))
            .collect();
        let several = self.modules || tasks.len() > 1;
        self.forced(tasks, several, build)
    }

    /// Only the properties `chosen`, each with the module it's in, forced to run: each module's
    /// task that ran them once, with a `--tests` for each of its properties, in the order given.
    fn only(
        &self,
        chosen: &[(&Module, &Property)],
        whole: &[Whole],
        build: &[String],
    ) -> Invocation {
        let mut tasks: Vec<(String, Vec<String>)> = Vec::new();
        let filters = chosen
            .iter()
            .map(|(module, property)| (*module, property.task.as_deref(), filter(property)))
            .chain(
                whole
                    .iter()
                    .map(|class| (&class.module, class.task.as_deref(), class.class.clone())),
            );
        for (module, task, filter) in filters {
            let task = self.task(module, task.unwrap_or(TASK));
            match tasks.iter_mut().find(|(had, _)| *had == task) {
                Some((_, filters)) if !filters.contains(&filter) => filters.push(filter),
                Some(_) => {}
                None => tasks.push((task, vec![filter])),
            }
        }
        let several = tasks.len() > 1;
        self.forced(tasks, several, build)
    }
}

/// The `--tests` filter that selects `property`: its class and method, `com.example.SortTest.sortKeepsSize`.
pub fn filter(property: &Property) -> String {
    format!("{}.{}", property.class, property.method)
}

/// The projects the init script printed, in `stdout` among whatever else the build printed.
pub fn projects(stdout: &str) -> Vec<Project> {
    stdout
        .lines()
        .filter_map(|line| line.strip_prefix("proptastic-project\t"))
        .filter_map(|line| {
            let mut parts = line.split('\t');
            let path = parts.next()?.to_string();
            let dir = PathBuf::from(parts.next()?);
            let tests = parts
                .next()
                .unwrap_or_default()
                .split(',')
                .filter(|name| !name.is_empty())
                .map(str::to_string)
                .collect();
            Some(Project { path, dir, tests })
        })
        .collect()
}

/// Whether `a` and `b` are one directory, whichever way each was reached (`/tmp` and
/// `/private/tmp` on macOS).
fn same(a: &Path, b: &Path) -> bool {
    a == b
        || std::fs::canonicalize(a)
            .ok()
            .zip(std::fs::canonicalize(b).ok())
            .is_some_and(|(a, b)| a == b)
}

/// Whether `dir` is `scope` or within it.
fn within(dir: &Path, scope: &Path) -> bool {
    let canonical =
        |path: &Path| std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    canonical(dir).starts_with(canonical(scope))
}

/// The Gradle a wrapper runs, by the version in its `gradle/wrapper/gradle-wrapper.properties`.
fn wrapped(wrapper: &Path) -> Option<(u32, u32)> {
    let properties = wrapper
        .parent()?
        .join("gradle/wrapper/gradle-wrapper.properties");
    let text = std::fs::read_to_string(properties).ok()?;
    let url = text
        .lines()
        .find_map(|line| line.trim().strip_prefix("distributionUrl"))?;
    let name = url.rsplit('/').next()?;
    version(name.strip_prefix("gradle-")?)
}

/// The version `gradle --version` says, `Gradle 8.5`, for a Gradle with no wrapper.
fn said_version(gradle: &str) -> Option<(u32, u32)> {
    let output = Command::new(gradle)
        .arg("--version")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.lines()
        .find_map(|line| line.trim().strip_prefix("Gradle "))
        .and_then(version)
}

/// The major and minor of a version as Gradle writes one: `7.3`, `8.10.2`, `9.1.0-rc-1-bin.zip`.
fn version(text: &str) -> Option<(u32, u32)> {
    let mut parts = text.split(|c: char| !c.is_ascii_digit());
    let major = parts.next()?.parse().ok()?;
    let minor = parts
        .next()
        .and_then(|minor| minor.parse().ok())
        .unwrap_or(0);
    Some((major, minor))
}

/// The wrapper's file on this system.
const WRAPPER: &str = if cfg!(windows) {
    "gradlew.bat"
} else {
    "gradlew"
};

#[cfg(test)]
mod tests;
