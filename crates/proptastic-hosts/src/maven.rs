//! Maven, as the Java edition's `hosts` binding (E19) has it: `./mvnw test`, or `mvn` without a
//! wrapper, and `verify` where the build has Failsafe, whose integration tests run after the jar
//! is made. Surefire runs a test every time it's asked, so nothing needs forcing.
//!
//! Properties are chosen with `-Dtest`, checked on Surefire 3.5's JUnit Platform provider:
//! `Class#method` selects one; `+` joins methods of one class, `Class#one+two`; a comma joins
//! classes, `A#one,B#two`. `+` doesn't join classes: `A#one+B#two` runs `A#one` alone. Failsafe's
//! take `-Dit.test` in the same form. `-Dsurefire.failIfNoSpecifiedTests=false` lets a module where
//! the filter matches nothing pass, and `-Dtest='!*'` runs no unit test where only Failsafe's are
//! chosen, as no property skips Surefire alone.
//!
//! Maven stops at the first module that fails, so where several run it's told `--fail-at-end`: it
//! runs every module but those that depend on the one that failed, which it never builds.
//!
//! Each module keeps proptastic's files under its own `target/proptastic`. Surefire runs only
//! classes named as tests (`*Test`, `Test*`, `*Tests`, `*TestCase`) unless the pom includes
//! others, so [`Maven::not_included`] names the classes that call `forAll` and that no run has
//! registered, as `*Properties` classes are.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use proptastic_files::manifest::Property;

use crate::private::Private;
use crate::{Host, Invocation, Module, Whole};

/// Where proptastic writes in a module, unless `PROPTASTIC_DIR` says.
pub const FILES: &str = "target/proptastic";

/// The classes Surefire runs unless the pom says otherwise, as file names: Surefire's default
/// `includes`.
const SUREFIRE: &[&str] = &[
    "**/Test*.java",
    "**/*Test.java",
    "**/*Tests.java",
    "**/*TestCase.java",
];

/// The classes Failsafe runs unless the pom says otherwise.
const FAILSAFE: &[&str] = &["**/IT*.java", "**/*IT.java", "**/*ITCase.java"];

/// A Maven build, run from `scope`: the directory proptastic was pointed at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Maven {
    /// The directory the CLI runs in: the project's, or a module's within a bigger build.
    pub scope: PathBuf,
    /// The command Maven runs with: the wrapper, else `mvn` from the PATH.
    pub program: Vec<String>,
    /// `PROPTASTIC_DIR`, where it's set.
    pub files: Option<String>,
    /// Whether a pom in the build names Failsafe, so integration tests run under `verify`.
    pub failsafe: bool,
    /// Whether there are modules below `scope`, which a run from it runs too.
    pub modules: bool,
    /// The poms' texts, from `scope`'s up to the build's top and down into its modules, which say
    /// which classes Surefire and Failsafe include.
    poms: Vec<String>,
    /// Where the files handed to Maven go, each in a directory of its own: the system's temporary
    /// directory but in tests.
    temp: PathBuf,
}

impl Maven {
    /// The build `scope` is in, run by the wrapper nearest it, else by `mvn` on `path`, the PATH's
    /// value; `files` is `PROPTASTIC_DIR`'s. `None` when there's neither a wrapper nor Maven on the
    /// PATH.
    pub fn at(scope: &Path, path: Option<&str>, files: Option<&str>) -> Option<Maven> {
        let root = scope
            .ancestors()
            .take_while(|dir| dir.join("pom.xml").is_file())
            .last()
            .unwrap_or(scope)
            .to_path_buf();
        let program = crate::wrapper(scope, &root, WRAPPER)
            .map(|wrapper| crate::program_of(&wrapper))
            .or_else(|| crate::on_path("mvn", path?).map(|maven| vec![maven]))?;
        let mut poms: Vec<String> = scope
            .ancestors()
            .skip(1)
            .take_while(|dir| dir.starts_with(&root))
            .filter_map(|dir| std::fs::read_to_string(dir.join("pom.xml")).ok())
            .collect();
        let above = poms.len();
        within(scope, 0, &mut poms);
        let modules = poms.len() > above + 1;
        let failsafe = poms.iter().any(|pom| pom.contains("maven-failsafe-plugin"));
        Some(Maven {
            scope: scope.to_path_buf(),
            program,
            files: files.map(str::to_string),
            failsafe,
            modules,
            poms,
            temp: std::env::temp_dir(),
        })
    }

    /// The module whose directory is `dir`, by its directory from the scope: `.` for the scope's
    /// own.
    pub fn module(&self, dir: &Path) -> Module {
        let inside = dir.strip_prefix(&self.scope).unwrap_or(Path::new(""));
        let path = if inside.as_os_str().is_empty() {
            ".".to_string()
        } else {
            inside.display().to_string()
        };
        Module {
            dir: dir.to_path_buf(),
            files: crate::files_of(dir, self.files.as_deref(), FILES),
            path,
        }
    }

    /// Whether a test of `class` runs under Failsafe: its `task`, as the manifest says, is
    /// `verify` (decision 75); or, where the manifest doesn't say, the build has Failsafe and the
    /// class is named as Failsafe's tests are.
    pub fn integration(&self, task: Option<&str>, class: &str) -> bool {
        match task {
            Some(task) => task == "verify",
            None => self.failsafe && matches_any(FAILSAFE, &class_file(class)),
        }
    }

    /// The classes in `scope`'s test sources that call `forAll` but that no manifest has among
    /// `registered`, and whose files neither Surefire nor Failsafe includes, by their defaults or
    /// the poms' own `<include>`s: they didn't run, and won't until the pom includes them.
    pub fn not_included(&self, registered: &[&str]) -> Vec<String> {
        let mut found = Vec::new();
        sources(&self.scope, 0, &mut found);
        let mut includes: Vec<String> = SUREFIRE.iter().map(|s| (*s).to_string()).collect();
        if self.failsafe {
            includes.extend(FAILSAFE.iter().map(|s| (*s).to_string()));
        }
        includes.extend(self.poms.iter().flat_map(|pom| included(pom)));
        let mut classes: Vec<String> = found
            .into_iter()
            .filter(|(class, file)| {
                !registered.contains(&class.as_str())
                    && !includes.iter().any(|include| glob(include, file))
            })
            .map(|(class, _)| class)
            .collect();
        classes.sort();
        classes.dedup();
        classes
    }

    /// Whether a pom says itself which classes are tests, in an `<include>` of its own.
    pub fn names_its_own(&self) -> bool {
        self.poms.iter().any(|pom| !included(pom).is_empty())
    }

    fn invocation(&self, args: Vec<String>) -> Invocation {
        Invocation {
            program: self.program.clone(),
            args,
            dir: self.scope.clone(),
            elsewhere: "-f",
        }
    }
}

impl Host for Maven {
    fn test_runtime(
        &self,
        module: &Module,
        _task: Option<&str>,
        fallback: &Path,
    ) -> Result<crate::runtime::TestRuntime, String> {
        let private = Private::under(&self.temp)?;
        let written = private.file("classpath.txt");
        let output = format!("-Dmdep.outputFile={}", written.display());
        let args = [
            "-q",
            "-B",
            "test-compile",
            "dependency:build-classpath",
            output.as_str(),
            "-Dmdep.includeScope=test",
        ];
        crate::runtime::asked(&self.program, &args, &module.dir)?;
        let said = std::fs::read_to_string(&written)
            .map_err(|error| format!("Maven wrote no test class path: {error}"))?;
        let mut classpath = vec![
            module.dir.join("target/test-classes"),
            module.dir.join("target/classes"),
        ];
        classpath.extend(crate::runtime::split(&said));
        Ok(crate::runtime::TestRuntime {
            java: fallback.to_path_buf(),
            classpath,
        })
    }

    fn name(&self) -> &'static str {
        "Maven"
    }

    fn files(&self) -> PathBuf {
        crate::files_of(&self.scope, self.files.as_deref(), FILES)
    }

    fn registered(&self) -> Vec<Module> {
        crate::registered(&self.scope, self.files.as_deref(), &|dir| self.module(dir))
    }

    /// `test`, or `verify` where Failsafe runs integration tests after it.
    fn everything(&self, build: &[String]) -> Invocation {
        let mut args = vec![self.goal(self.failsafe).to_string()];
        args.extend(self.modules.then(on_past_a_failure));
        args.extend(build.iter().cloned());
        self.invocation(args)
    }

    /// `test -Dtest=…`, or `verify` with `-Dit.test=…` too when a property chosen is Failsafe's;
    /// `-Dtest='!*'` then when none is Surefire's. A class run whole is named alone.
    fn only(
        &self,
        chosen: &[(&Module, &Property)],
        whole: &[Whole],
        build: &[String],
    ) -> Invocation {
        let mut unit: Vec<(&str, Option<&str>)> = Vec::new();
        let mut integration: Vec<(&str, Option<&str>)> = Vec::new();
        for (_, property) in chosen {
            let entry = (property.class.as_str(), Some(property.method.as_str()));
            if self.integration(property.task.as_deref(), &property.class) {
                integration.push(entry);
            } else {
                unit.push(entry);
            }
        }
        for class in whole {
            let entry = (class.class.as_str(), None);
            if self.integration(class.task.as_deref(), &class.class) {
                integration.push(entry);
            } else {
                unit.push(entry);
            }
        }
        let mut args = vec![self.goal(!integration.is_empty()).to_string()];
        let tests = if unit.is_empty() {
            "!*".to_string()
        } else {
            filter(&unit)
        };
        args.push(format!("-Dtest={tests}"));
        args.push("-Dsurefire.failIfNoSpecifiedTests=false".to_string());
        if !integration.is_empty() {
            args.push(format!("-Dit.test={}", filter(&integration)));
            args.push("-Dit.failIfNoSpecifiedTests=false".to_string());
        }
        let mut ran = chosen
            .iter()
            .map(|(module, _)| &module.dir)
            .chain(whole.iter().map(|class| &class.module.dir));
        let first = ran.next();
        if ran.any(|dir| Some(dir) != first) {
            args.push(on_past_a_failure());
        }
        args.extend(build.iter().cloned());
        self.invocation(args)
    }
}

impl Maven {
    /// The phase that runs the tests: `verify` when Failsafe's are among them, else `test`.
    fn goal(&self, integration: bool) -> &'static str {
        if integration { "verify" } else { "test" }
    }
}

/// What has Maven run the modules after one that fails.
fn on_past_a_failure() -> String {
    "--fail-at-end".to_string()
}

/// The `-Dtest` value that selects `tests`, each a class and a method, or a class alone to run it
/// whole: each class once, in the order first named, with its methods joined by `+`, and the
/// classes by commas, `com.example.A#one+two,com.example.B#three,com.example.C`.
pub fn filter(tests: &[(&str, Option<&str>)]) -> String {
    let mut classes: Vec<(&str, Option<Vec<&str>>)> = Vec::new();
    for (class, method) in tests {
        let at = match classes.iter().position(|(had, _)| had == class) {
            Some(at) => at,
            None => {
                classes.push((class, Some(Vec::new())));
                classes.len() - 1
            }
        };
        let methods = &mut classes[at].1;
        match (methods.as_mut(), method) {
            (Some(methods), Some(method)) if !methods.contains(method) => methods.push(method),
            (_, None) => *methods = None,
            _ => {}
        }
    }
    classes
        .iter()
        .map(|(class, methods)| match methods {
            Some(methods) if !methods.is_empty() => format!("{class}#{}", methods.join("+")),
            _ => (*class).to_string(),
        })
        .collect::<Vec<_>>()
        .join(",")
}

/// The wrapper's file on this system.
const WRAPPER: &str = if cfg!(windows) { "mvnw.cmd" } else { "mvnw" };

/// The poms of the modules under `dir`, `depth` below the scope, the scope's own first.
fn within(dir: &Path, depth: usize, poms: &mut Vec<String>) {
    if let Ok(pom) = std::fs::read_to_string(dir.join("pom.xml")) {
        poms.push(pom);
    }
    if depth < 6 {
        for sub in crate::subdirectories(dir) {
            within(&sub, depth + 1, poms);
        }
    }
}

/// The test sources under `dir` whose text calls `forAll`, each as its class's full name and its
/// file under its source root: `com.example.SortProperties`, `com/example/SortProperties.java`.
fn sources(dir: &Path, depth: usize, found: &mut Vec<(String, String)>) {
    let tests = dir.join("src/test/java");
    if tests.is_dir() {
        java_files(&tests, &tests, found);
    }
    if depth < 6 {
        for sub in crate::subdirectories(dir) {
            sources(&sub, depth + 1, found);
        }
    }
}

/// The Java files under `dir`, within the source root `root`, that call `forAll`.
fn java_files(root: &Path, dir: &Path, found: &mut Vec<(String, String)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            java_files(root, &path, found);
            continue;
        }
        let is_java = path.extension().is_some_and(|ending| ending == "java");
        let calls =
            is_java && std::fs::read_to_string(&path).is_ok_and(|text| text.contains("forAll("));
        let Some(file) = path.strip_prefix(root).ok().filter(|_| calls) else {
            continue;
        };
        let file = file
            .components()
            .map(|part| part.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("/");
        let class = file.trim_end_matches(".java").replace('/', ".");
        found.push((class, file));
    }
}

/// `class`'s file under its source root, as an include names it: `com/example/SortTest.java`, a
/// nested class by the file of the class it's in.
fn class_file(class: &str) -> String {
    let outer = class.split('$').next().unwrap_or(class);
    format!("{}.java", outer.replace('.', "/"))
}

/// The patterns in `pom`'s `<include>` elements.
fn included(pom: &str) -> Vec<String> {
    pom.split("<include>")
        .skip(1)
        .filter_map(|rest| rest.split_once("</include>"))
        .map(|(pattern, _)| pattern.trim().to_string())
        .collect()
}

/// Whether `file` matches one of `patterns`.
fn matches_any(patterns: &[&str], file: &str) -> bool {
    patterns.iter().any(|pattern| glob(pattern, file))
}

/// Whether `file`, `com/example/SortTest.java`, matches `pattern` as Surefire's includes read
/// one: `**/` any directories, `*` any characters within a name, `?` one; a pattern with no
/// directory matches the file's name in any directory, and `.class` stands for `.java`.
fn glob(pattern: &str, file: &str) -> bool {
    let pattern = pattern.trim().replace(".class", ".java");
    let pattern = if pattern.contains('/') {
        pattern
    } else {
        format!("**/{pattern}")
    };
    let parts: Vec<&str> = pattern.split('/').collect();
    let names: Vec<&str> = file.split('/').collect();
    matches(&parts, &names)
}

/// Whether the path `names` matches the pattern's `parts`, a name each.
fn matches(parts: &[&str], names: &[&str]) -> bool {
    match parts.split_first() {
        None => names.is_empty(),
        Some((&"**", rest)) => (0..=names.len()).any(|skip| matches(rest, &names[skip..])),
        Some((part, rest)) => names
            .split_first()
            .is_some_and(|(name, others)| name_matches(part, name) && matches(rest, others)),
    }
}

/// Whether `name` matches `pattern` within one name: `*` any characters, `?` one.
fn name_matches(pattern: &str, name: &str) -> bool {
    let pattern: Vec<char> = pattern.chars().collect();
    let name: Vec<char> = name.chars().collect();
    let mut table: BTreeMap<(usize, usize), bool> = BTreeMap::new();
    wild(&pattern, &name, 0, 0, &mut table)
}

fn wild(
    pattern: &[char],
    name: &[char],
    p: usize,
    n: usize,
    table: &mut BTreeMap<(usize, usize), bool>,
) -> bool {
    if let Some(known) = table.get(&(p, n)) {
        return *known;
    }
    let result = match pattern.get(p) {
        None => n == name.len(),
        Some('*') => {
            wild(pattern, name, p + 1, n, table)
                || (n < name.len() && wild(pattern, name, p, n + 1, table))
        }
        Some('?') => n < name.len() && wild(pattern, name, p + 1, n + 1, table),
        Some(c) => name.get(n) == Some(c) && wild(pattern, name, p + 1, n + 1, table),
    };
    table.insert((p, n), result);
    result
}

#[cfg(test)]
mod tests;
