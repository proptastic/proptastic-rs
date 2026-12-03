//! Where a command runs: the words it takes put in their places (an id, a property and its
//! outcome, a directory), the directory checked, and the edition that reads it, by its build files
//! (decision 48). Java's build is Gradle's or Maven's; a Rust or Swift build is refused until its
//! edition's CLI support is released, `edition-not-released`.

use std::path::{Path, PathBuf};

use tastic_cli::failure::corrected_line;
use tastic_cli::routing::{self, Builds};
use tastic_output::similar;

use crate::declared::Proptastic;
use crate::failure::{self, Code, Failure};
use crate::line::Line;
use tastic_cli::commands::Declaring;

/// Gradle's build files, then Maven's: a directory with both is run as Gradle's.
const GRADLE: &[&str] = &[
    "build.gradle.kts",
    "build.gradle",
    "settings.gradle.kts",
    "settings.gradle",
];
const MAVEN: &[&str] = &["pom.xml"];

/// Each edition's builds, as the family's routing reads them.
const EDITIONS: &[Builds] = &[
    Builds {
        edition: "java",
        files: &[
            "build.gradle.kts",
            "build.gradle",
            "settings.gradle.kts",
            "settings.gradle",
            "pom.xml",
        ],
        dirs: &[],
    },
    Builds {
        edition: "rust",
        files: &["Cargo.toml"],
        dirs: &[],
    },
    Builds {
        edition: "swift",
        files: &["Package.swift"],
        dirs: &[".xcworkspace", ".xcodeproj"],
    },
];

/// The words a command took, each in its place.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Words {
    /// A counterexample's id, for `example`.
    pub id: Option<String>,
    /// A property, and one of its outcomes, for `explain`.
    pub property: Option<String>,
    pub outcome: Option<String>,
    /// The directory, as typed, or `.`.
    pub dir: String,
}

/// The build tool that runs a Java project's tests.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Host {
    Gradle,
    Maven,
}

/// The project a command runs on: its directory, and the host that runs its tests.
#[derive(Debug, PartialEq, Eq)]
pub struct Project {
    pub dir: PathBuf,
    pub host: Host,
}

/// Whether `word` is a counterexample's id: `c` and eight hex digits.
pub fn is_counterexample_id(word: &str) -> bool {
    word.strip_prefix('c').is_some_and(|hex| {
        hex.len() == 8 && hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    })
}

/// A word that reads as an id mistyped: `c` and only hex digits, but not eight of them.
fn looks_like_id(word: &str) -> bool {
    word.strip_prefix('c')
        .is_some_and(|hex| !hex.is_empty() && hex.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// `line`'s words, in their places: what each command takes, and nothing more.
pub fn words(line: &Line) -> Result<Words, Failure> {
    let command = line.command;
    let mut rest: Vec<String> = line.words.clone();
    let mut words = Words::default();
    match command.name {
        "example" => {
            if rest
                .first()
                .is_some_and(|first| is_counterexample_id(first))
            {
                words.id = Some(rest.remove(0));
            } else if let Some(first) = rest.first().filter(|first| looks_like_id(first)) {
                return Err(Code::NeedsId.with(format!(
                    "{first} isn't a counterexample's id, which is a c and eight hex digits. To \
                     see the counterexamples:\n  proptastic example"
                )));
            }
            example_needs(line, words.id.as_deref())?;
        }
        "explain" => {
            // A property, its outcome, then the directory: a last word that's a directory is it.
            let dir_given =
                rest.len() >= 3 || rest.last().is_some_and(|last| Path::new(last).is_dir());
            let names = rest.len().saturating_sub(usize::from(dir_given)).min(2);
            let mut named = rest.drain(..names);
            words.property = named.next();
            words.outcome = named.next();
        }
        _ => {}
    }
    if rest.len() > 1 {
        return Err(Code::ExtraWords.with(format!(
            "{} doesn't take {}: {}",
            command.name,
            rest[1..].join(" "),
            command.synopsis
        )));
    }
    words.dir = rest.pop().unwrap_or_else(|| ".".to_string());
    Ok(words)
}

/// What `example`'s options need: an id for `--accept` and `--remove`, and for `--propose` an id
/// and a reason.
fn example_needs(line: &Line, id: Option<&str>) -> Result<(), Failure> {
    let id = id.unwrap_or("<id>");
    for option in ["accept", "remove", "propose"] {
        if line.flag(option) && id == "<id>" {
            return Err(Code::NeedsId.with(format!(
                "--{option} needs a counterexample's id, a c and eight hex digits, as \
                 proptastic example lists them:\n  proptastic example <id> --{option}"
            )));
        }
    }
    if line.flag("propose") && line.value("reason").is_none() {
        return Err(Code::NeedsId.with(format!(
            "--propose needs --reason, why this input belongs in the spec, for the person who \
             accepts it:\n  proptastic example {id} --propose --reason=<why>"
        )));
    }
    Ok(())
}

/// The project `dir`, typed in `args`, is in, and the host that runs it: `--edition`, if given,
/// else its own build's edition or the nearest one above it.
pub fn find(dir: &str, edition: Option<&str>, args: &[String]) -> Result<Project, Failure> {
    let path = Path::new(dir);
    if !path.is_dir() {
        return Err(no_directory(dir, args));
    }
    let here = std::fs::canonicalize(path)
        .map_err(|error| Code::Disk.with(format!("couldn't read {dir}: {error}")))?;
    if let Some(unreleased @ ("rust" | "swift")) = edition {
        return Err(chosen_not_released(unreleased));
    }
    // `--edition=java` reads Java's builds alone, where another edition's are beside them.
    let editions = if edition.is_some() {
        &EDITIONS[..1]
    } else {
        EDITIONS
    };
    let route =
        routing::route(&here, editions).map_err(|raised| failure::from_family(raised, args))?;
    let Some(route) = route else {
        return Err(no_project(dir, &here, args));
    };
    match route.edition {
        "java" => Ok(Project {
            host: if GRADLE.contains(&route.build) {
                Host::Gradle
            } else {
                debug_assert!(MAVEN.contains(&route.build));
                Host::Maven
            },
            dir: route.project,
        }),
        other => Err(not_released(other, route.build, &route.project)),
    }
}

/// A build of an edition whose CLI support isn't released yet.
fn not_released(edition: &str, build: &str, project: &Path) -> Failure {
    let name = title(edition);
    Code::EditionNotReleased.with(format!(
        "{} is a {name} project, by its {build}, and proptastic's {name} edition isn't released \
         yet. {JAVA_FOR_NOW}",
        project.display()
    ))
}

/// `--edition` named an edition whose CLI support isn't released yet.
fn chosen_not_released(edition: &str) -> Failure {
    Code::EditionNotReleased.with(format!(
        "--edition={edition} names proptastic's {} edition, which isn't released yet. \
         {JAVA_FOR_NOW}",
        title(edition)
    ))
}

/// What proptastic runs while Java's is the one edition it runs.
const JAVA_FOR_NOW: &str =
    "For now proptastic runs the Java edition's properties, with Gradle or Maven.";

/// `Rust`, as a sentence names the edition `rust`.
fn title(edition: &str) -> &'static str {
    match edition {
        "rust" => "Rust",
        "swift" => "Swift",
        _ => "Java",
    }
}

/// No build proptastic runs in `here`, or above it.
fn no_project(dir: &str, here: &Path, args: &[String]) -> Failure {
    let place = if dir == "." {
        "here".to_string()
    } else {
        format!("in {dir}")
    };
    let command = args.first().map_or("run", String::as_str);
    Code::NoProject.with(format!(
        "there's no project {place} for proptastic to run.\nIt looked in {} and every directory \
         above it, for build.gradle(.kts), settings.gradle(.kts) or pom.xml.\nGo to your \
         project, or name its directory:\n  {} {command} <project directory>",
        here.display(),
        Proptastic::TOOL
    ))
}

/// `dir` isn't a directory: where it was looked for, and the one close to it, if any, in the line.
fn no_directory(dir: &str, args: &[String]) -> Failure {
    let path = Path::new(dir);
    let headline = if path.is_absolute() {
        format!("there's no directory {dir}.")
    } else {
        let cwd = std::env::current_dir().unwrap_or_default();
        format!("there's no directory {dir} in {}.", cwd.display())
    };
    let parent = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.to_path_buf(),
        _ => PathBuf::from("."),
    };
    let name = path.file_name().map_or_else(
        || dir.to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    let siblings: Vec<String> = std::fs::read_dir(&parent)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    let close = similar::closest(&name, siblings.iter().map(String::as_str)).map(|close| {
        let instead = parent.join(close);
        let instead = instead
            .strip_prefix(".")
            .unwrap_or(&instead)
            .display()
            .to_string();
        (close.to_string(), instead)
    });
    match close.and_then(|(close, instead)| {
        corrected_line(Proptastic::TOOL, args, dir, &instead).map(|line| (close, line))
    }) {
        Some((close, line)) => Code::NoDirectory.with(format!(
            "{headline} There's a directory called {close}.\n{line}"
        )),
        None => Code::NoDirectory.with(headline),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::line::{Asked, read};

    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

    /// A directory with the given files, each empty; a name ending `/` is a directory.
    fn tree(files: &[&str]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "proptastic-project-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        for file in files {
            let path = dir.join(file);
            if file.ends_with('/') {
                std::fs::create_dir_all(path).unwrap();
            } else {
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(path, "").unwrap();
            }
        }
        std::fs::canonicalize(dir).unwrap()
    }

    fn args(text: &str) -> Vec<String> {
        text.split(' ').map(str::to_string).collect()
    }

    fn words_of(text: &str) -> Result<Words, Failure> {
        match read(&args(text)) {
            Ok(Asked::Command(line)) => words(&line),
            other => panic!("{text}: {other:?}"),
        }
    }

    #[test]
    fn each_command_takes_its_own_words() {
        assert_eq!(words_of("run").unwrap().dir, ".");
        assert_eq!(words_of("run sample").unwrap().dir, "sample");
        let example = words_of("example c4f1a2b9e sample").unwrap();
        assert_eq!(
            (example.id.as_deref(), example.dir.as_str()),
            (Some("c4f1a2b9e"), "sample")
        );
        let explain = words_of("explain sortKeepsSize empty").unwrap();
        assert_eq!(explain.property.as_deref(), Some("sortKeepsSize"));
        assert_eq!(explain.outcome.as_deref(), Some("empty"));
        assert_eq!(explain.dir, ".");
        let all = words_of("explain sortKeepsSize empty sample").unwrap();
        assert_eq!(all.dir, "sample");
        let in_dir = words_of(&format!("explain {}", std::env::temp_dir().display())).unwrap();
        assert_eq!(in_dir.property, None);
    }

    #[test]
    fn a_word_too_many_is_said_with_the_synopsis() {
        let error = words_of("run a b").unwrap_err();
        assert_eq!(error.code, Code::ExtraWords);
        assert_eq!(
            error.message,
            "run doesn't take b: proptastic run [DIR] [OPTIONS] [-- BUILD-ARGUMENTS]"
        );
        assert_eq!(
            words_of("explain a b c d").unwrap_err().code,
            Code::ExtraWords
        );
    }

    #[test]
    fn example_asks_for_the_id_and_reason_its_options_need() {
        let cases = [
            ("example --accept", "--accept needs a counterexample's id"),
            ("example --remove", "--remove needs a counterexample's id"),
            (
                "example --propose --reason=x",
                "--propose needs a counterexample's id",
            ),
            (
                "example c4f1a2b9e --propose",
                "--propose needs --reason, why this input belongs",
            ),
            ("example c4f1a2b", "c4f1a2b isn't a counterexample's id"),
        ];
        for (text, said) in cases {
            let error = words_of(text).unwrap_err();
            assert_eq!(error.code, Code::NeedsId, "{text}");
            assert!(error.message.starts_with(said), "{text}: {}", error.message);
        }
        assert!(words_of("example c4f1a2b9e --propose --reason=x").is_ok());
        assert!(words_of("example --prune").is_ok());
    }

    #[test]
    fn a_java_build_is_run_by_its_host() {
        let gradle = tree(&["settings.gradle.kts", "app/src/"]);
        let found = find(&gradle.join("app/src").display().to_string(), None, &[]).unwrap();
        assert_eq!(
            found,
            Project {
                dir: gradle.clone(),
                host: Host::Gradle
            }
        );
        let maven = tree(&["pom.xml"]);
        assert_eq!(
            find(&maven.display().to_string(), None, &[]).unwrap().host,
            Host::Maven
        );
        std::fs::remove_dir_all(gradle).ok();
        std::fs::remove_dir_all(maven).ok();
    }

    #[test]
    fn a_rust_or_swift_build_waits_for_its_edition() {
        let rust = tree(&["Cargo.toml"]);
        let error = find(&rust.display().to_string(), None, &[]).unwrap_err();
        assert_eq!(error.code, Code::EditionNotReleased);
        assert_eq!(
            error.message,
            format!(
                "{} is a Rust project, by its Cargo.toml, and proptastic's Rust edition isn't \
                 released yet. For now proptastic runs the Java edition's properties, with Gradle \
                 or Maven.",
                rust.display()
            )
        );
        let swift = tree(&["Shop.xcodeproj/"]);
        let error = find(&swift.display().to_string(), None, &[]).unwrap_err();
        assert!(
            error
                .message
                .contains("is a Swift project, by its .xcodeproj")
        );
        std::fs::remove_dir_all(rust).ok();
        std::fs::remove_dir_all(swift).ok();
    }

    #[test]
    fn two_editions_are_the_persons_to_choose() {
        let both = tree(&["Cargo.toml", "pom.xml"]);
        let dir = both.display().to_string();
        let error = find(&dir, None, &[]).unwrap_err();
        assert_eq!(error.code, Code::WhichEdition);
        assert!(
            error
                .message
                .ends_with("say which with --edition=java or --edition=rust")
        );
        assert_eq!(find(&dir, Some("java"), &[]).unwrap().host, Host::Maven);
        assert_eq!(
            find(&dir, Some("rust"), &[]).unwrap_err().code,
            Code::EditionNotReleased
        );
        std::fs::remove_dir_all(both).ok();
    }

    #[test]
    fn no_build_or_no_directory_is_said_with_what_to_type() {
        let empty = tree(&["shop/"]);
        let dir = empty.display().to_string();
        let error = find(&dir, None, &args(&format!("run {dir}"))).unwrap_err();
        assert_eq!(error.code, Code::NoProject);
        assert!(
            error
                .message
                .starts_with(&format!("there's no project in {dir} for proptastic"))
        );
        assert!(
            error
                .message
                .ends_with("\n  proptastic run <project directory>")
        );
        let rust = find(&dir, Some("rust"), &[]).unwrap_err();
        assert_eq!(rust.code, Code::EditionNotReleased);
        assert_eq!(
            rust.message,
            "--edition=rust names proptastic's Rust edition, which isn't released yet. For now \
             proptastic runs the Java edition's properties, with Gradle or Maven."
        );
        assert_eq!(
            find(&dir, Some("java"), &[]).unwrap_err().code,
            Code::NoProject
        );
        let typo = format!("{dir}/sohp");
        let missing = find(&typo, None, &args(&format!("run {typo}"))).unwrap_err();
        assert_eq!(missing.code, Code::NoDirectory);
        assert_eq!(
            missing.message,
            format!(
                "there's no directory {typo}. There's a directory called shop.\n  proptastic run {dir}/shop"
            )
        );
        std::fs::remove_dir_all(empty).ok();
    }

    #[test]
    fn an_id_is_c_and_eight_hex_digits() {
        assert!(is_counterexample_id("c4f1a2b9e"));
        assert!(!is_counterexample_id("c4F1A2B9E"));
        assert!(!is_counterexample_id("m4f1a2b9e"));
        assert!(!is_counterexample_id("c4f1a2b9"));
    }
}
