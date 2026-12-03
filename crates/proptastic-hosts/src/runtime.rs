//! What a module's tests run on: the JVM and the class path its test task gives them, its classes
//! compiled first. Fuzz's worker starts on the same, so it runs the properties as the build does
//! (Java's `search` binding, E21).
//!
//! - Gradle is asked by an init script: every test task's launcher and class path, after the
//!   classes they need are compiled, a line each after a mark no build prints.
//! - Maven compiles the tests and writes the test class path with the dependency plugin; the JVM
//!   is `JAVA_HOME`'s, else `java` on the PATH, as Surefire forks it.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The JVM and class path a test task runs its tests with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestRuntime {
    /// The `java` program.
    pub java: PathBuf,
    /// The class path, in order.
    pub classpath: Vec<PathBuf>,
}

impl TestRuntime {
    /// The version of the library on the class path, from its jar's name:
    /// `proptastic-0.1.0.jar` is `0.1.0`. `None` when it isn't on it as a jar of that name.
    pub fn proptastic(&self) -> Option<String> {
        self.classpath.iter().find_map(|entry| {
            let name = entry.file_name()?.to_str()?;
            let version = name.strip_prefix("proptastic-")?.strip_suffix(".jar")?;
            version
                .starts_with(|c: char| c.is_ascii_digit())
                .then(|| version.to_string())
        })
    }

    /// The JDK's feature version, `25`, from the `release` file beside its `bin`: `None` when
    /// it can't be read.
    pub fn jdk(&self) -> Option<u32> {
        let home = self.java.parent()?.parent()?;
        let release = std::fs::read_to_string(home.join("release")).ok()?;
        let line = release
            .lines()
            .find_map(|line| line.strip_prefix("JAVA_VERSION="))?;
        feature(line.trim_matches('"'))
    }
}

/// `25.0.2` is 25, `1.8.0_412` is 8.
pub fn feature(version: &str) -> Option<u32> {
    let mut parts = version.split(['.', '_', '+', '-']);
    let first: u32 = parts.next()?.parse().ok()?;
    if first == 1 {
        return parts.next()?.parse().ok();
    }
    Some(first)
}

/// The init script that prints each test task's launcher and class path, compiling first.
pub(crate) const RUNTIME: &str = r#"allprojects { p ->
    p.afterEvaluate {
        if (p.tasks.findByName('proptasticRuntime') == null) {
            def tests = p.tasks.withType(Test).toList()
            p.tasks.register('proptasticRuntime') { r ->
                tests.each { t -> r.dependsOn(t.classpath) }
                r.doLast {
                    tests.each { t ->
                        def launcher = t.hasProperty('javaLauncher') ? t.javaLauncher.getOrNull() : null
                        def java = launcher == null ? '' : launcher.executablePath.asFile.absolutePath
                        println "proptastic-runtime\t${t.name}\t${java}\t${t.classpath.asPath}"
                    }
                }
            }
        }
    }
}
"#;

/// The runtime of the task `task` among the init script's lines in `output`; with no launcher said,
/// `fallback`'s JVM.
pub(crate) fn from_lines(output: &str, task: &str, fallback: &Path) -> Option<TestRuntime> {
    output.lines().find_map(|line| {
        let mut fields = line.split('\t');
        if fields.next()? != "proptastic-runtime" || fields.next()? != task {
            return None;
        }
        let java = fields.next()?;
        let classpath = fields.next()?;
        Some(TestRuntime {
            java: if java.is_empty() {
                fallback.to_path_buf()
            } else {
                PathBuf::from(java)
            },
            classpath: split(classpath),
        })
    })
}

/// A class path's entries, by the platform's separator, none empty.
pub(crate) fn split(classpath: &str) -> Vec<PathBuf> {
    std::env::split_paths(classpath.trim())
        .filter(|entry| !entry.as_os_str().is_empty())
        .collect()
}

/// The JVM a build without a launcher of its own runs tests on: `JAVA_HOME`'s, else `java` on
/// `path`.
pub fn default_java(java_home: Option<&str>, path: Option<&str>) -> PathBuf {
    let program = if cfg!(windows) { "java.exe" } else { "java" };
    if let Some(home) = java_home {
        return Path::new(home).join("bin").join(program);
    }
    path.and_then(|path| crate::on_path("java", path))
        .map_or_else(|| PathBuf::from(program), PathBuf::from)
}

/// Runs `program` with `args` in `dir`, quietly: its stdout when it passed, else its last lines.
pub(crate) fn asked(program: &[String], args: &[&str], dir: &Path) -> Result<String, String> {
    let (first, rest) = program
        .split_first()
        .ok_or_else(|| "no build tool to ask".to_string())?;
    let output = Command::new(first)
        .args(rest)
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::null())
        .output()
        .map_err(|error| format!("couldn't run {first}: {error}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    if output.status.success() {
        return Ok(stdout);
    }
    let said = format!("{stdout}{}", String::from_utf8_lossy(&output.stderr));
    let last: Vec<&str> = said
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    let tail = last[last.len().saturating_sub(5)..].join("\n");
    Err(format!(
        "the build couldn't say its test class path:\n{tail}"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_librarys_version_is_read_from_its_jar() {
        let runtime = TestRuntime {
            java: PathBuf::from("/jdk/bin/java"),
            classpath: split("/a/classes:/m2/proptastic-kotlin-0.1.0.jar:/m2/proptastic-0.2.0.jar"),
        };
        assert_eq!(runtime.proptastic().as_deref(), Some("0.2.0"));
        let without = TestRuntime {
            java: PathBuf::from("java"),
            classpath: split("/a/proptastic-agent.jar:/b/proptastic-x.jar"),
        };
        assert_eq!(without.proptastic(), None);
        assert_eq!(without.jdk(), None);
    }

    #[test]
    fn a_jdks_feature_version_is_its_first_number() {
        assert_eq!(feature("25.0.2"), Some(25));
        assert_eq!(feature("17"), Some(17));
        assert_eq!(feature("1.8.0_412"), Some(8));
        assert_eq!(feature("x"), None);
    }

    #[test]
    fn a_jdks_release_file_says_its_version() {
        let home = std::env::temp_dir().join(format!("proptastic-jdk-{}", std::process::id()));
        std::fs::create_dir_all(home.join("bin")).unwrap();
        std::fs::write(
            home.join("release"),
            "IMPLEMENTOR=\"x\"\nJAVA_VERSION=\"24.0.1\"\n",
        )
        .unwrap();
        let runtime = TestRuntime {
            java: home.join("bin/java"),
            classpath: Vec::new(),
        };
        assert_eq!(runtime.jdk(), Some(24));
        std::fs::remove_dir_all(home).ok();
    }

    #[test]
    fn the_scripts_lines_say_each_tasks_runtime() {
        let said = "noise\nproptastic-runtime\tdocsTest\t\t/d\nproptastic-runtime\ttest\t/jdk/bin/java\t/a:/b\n";
        let test = from_lines(said, "test", Path::new("java")).unwrap();
        assert_eq!(test.java, PathBuf::from("/jdk/bin/java"));
        assert_eq!(test.classpath, [PathBuf::from("/a"), PathBuf::from("/b")]);
        let docs = from_lines(said, "docsTest", Path::new("/home/bin/java")).unwrap();
        assert_eq!(docs.java, PathBuf::from("/home/bin/java"));
        assert_eq!(from_lines(said, "other", Path::new("java")), None);
    }

    #[test]
    fn the_default_java_is_java_homes_else_the_paths() {
        assert_eq!(
            default_java(Some("/jdk"), None),
            PathBuf::from("/jdk/bin/java")
        );
        assert_eq!(default_java(None, None), PathBuf::from("java"));
    }

    #[test]
    fn a_build_that_fails_says_its_last_lines() {
        let failed = asked(
            &["sh".into()],
            &["-c", "echo one; echo two >&2; exit 1"],
            Path::new("."),
        );
        assert_eq!(
            failed,
            Err("the build couldn't say its test class path:\none\ntwo".to_string())
        );
        assert_eq!(
            asked(&["sh".into()], &["-c", "echo ok"], Path::new(".")),
            Ok("ok\n".to_string())
        );
        assert!(asked(&[], &[], Path::new(".")).is_err());
        assert!(asked(&["/no/such/program".into()], &[], Path::new(".")).is_err());
    }
}
