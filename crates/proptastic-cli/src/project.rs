//! Where a command runs: the words it takes put in their places (an id, a property and its
//! outcome, a directory), the directory checked, and the edition that reads it, by its build files
//! (decisions 48 and 121). Java's build is Gradle's or Maven's. Rust's is cargo's, whose workspace
//! `cargo metadata` reads, and refused, `no-library`, when proptastic isn't in its graph. Swift's is
//! SwiftPM's, a `Package.swift` that depends on proptastic's Swift library, or Xcode's, an
//! `.xcworkspace` or `.xcodeproj`, or a `Package.swift` that doesn't depend on it beside an Xcode
//! project that does; refused, `no-library`, when neither does.
//! C#'s is a solution or project, a `.slnx`, `.sln` or `.csproj`, run by `dotnet test`; refused,
//! `no-library`, when no project in it or below it depends on proptastic's C# library.
//! `--host` chooses the host, and with it the edition, where the build files would choose
//! another: Maven beside a Gradle build, cargo where nextest is installed (decision 132), or Xcode
//! for a Swift package, with or without an Xcode project beside it.

use std::path::{Path, PathBuf};

/// Whether `word` is a counterexample's id: `c` and eight hex digits.
pub use proptastic_files::id::is_counterexample_id;
use tastic_cli::failure::corrected_line;
use tastic_cli::routing::{self, Builds};
use tastic_output::similar;

use proptastic_hosts::cargo::{self, Unread, Workspace};
use proptastic_hosts::{dotnet, swiftpm, xcode};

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

/// Each host `--host` names, with its edition and the build files it runs (decision 132).
static HOSTED: &[(&str, Builds)] = &[
    (
        "gradle",
        Builds {
            edition: "java",
            files: GRADLE,
            dirs: &[],
        },
    ),
    (
        "maven",
        Builds {
            edition: "java",
            files: MAVEN,
            dirs: &[],
        },
    ),
    (
        "cargo",
        Builds {
            edition: "rust",
            files: CARGO,
            dirs: &[],
        },
    ),
    (
        "nextest",
        Builds {
            edition: "rust",
            files: CARGO,
            dirs: &[],
        },
    ),
    (
        "swiftpm",
        Builds {
            edition: "swift",
            files: SWIFTPM,
            dirs: &[],
        },
    ),
    (
        "xcode",
        Builds {
            edition: "swift",
            files: SWIFTPM,
            dirs: XCODE,
        },
    ),
    ("dotnet", CSHARP),
];
const CARGO: &[&str] = &["Cargo.toml"];
const SWIFTPM: &[&str] = &["Package.swift"];
const XCODE: &[&str] = &[".xcworkspace", ".xcodeproj"];

/// C#'s builds, as the family's routing reads them: none, as a C# build is a file whose name ends
/// in one of [`dotnet::BUILDS`], which [`csharp_route`] finds, so `--edition` and `--host` can
/// name it.
const CSHARP: Builds = Builds {
    edition: "csharp",
    files: &[],
    dirs: &[],
};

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
        files: SWIFTPM,
        dirs: XCODE,
    },
    CSHARP,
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

/// The build tool that runs a project's tests: Gradle or Maven for Java's, cargo for Rust's, on
/// the workspace `cargo metadata` read, SwiftPM or Xcode for Swift's, dotnet for C#'s.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Host {
    Gradle,
    Maven,
    Cargo(Workspace),
    SwiftPM,
    Xcode,
    Dotnet,
}

/// The project a command runs on: its directory, and the host that runs its tests.
#[derive(Debug, PartialEq, Eq)]
pub struct Project {
    pub dir: PathBuf,
    pub host: Host,
    /// Whether nextest runs a Rust project's tests, as [`on_nextest`] says.
    pub nextest: bool,
}

impl Project {
    /// The edition whose project it is, as the events name it.
    pub fn edition(&self) -> &'static str {
        match self.host {
            Host::Gradle | Host::Maven => "java",
            Host::Cargo(_) => "rust",
            Host::SwiftPM | Host::Xcode => "swift",
            Host::Dotnet => "csharp",
        }
    }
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

/// The project `dir`, typed in `args`, is in, and its edition: `--host`'s, or `--edition`, if
/// given, else its own build's edition or the nearest one above it. A Rust project is read by the
/// `cargo` on `path`, the PATH's value.
pub fn find(
    dir: &str,
    edition: Option<&str>,
    host: Option<&str>,
    args: &[String],
    path: Option<&str>,
) -> Result<Project, Failure> {
    let given = Path::new(dir);
    if !given.is_dir() {
        return Err(no_directory(dir, args));
    }
    let here = std::fs::canonicalize(given)
        .map_err(|error| Code::Disk.with(format!("couldn't read {dir}: {error}")))?;
    let editions = match host {
        Some(host) => hosted(host, edition, args)?,
        None => among(edition)?,
    };
    let route =
        routing::route(&here, editions).map_err(|raised| failure::from_family(raised, args))?;
    let csharp_found = editions
        .iter()
        .any(|builds| builds.edition == CSHARP.edition)
        .then(|| csharp_route(&here))
        .flatten();
    let Some(route) = nearer(route, csharp_found)? else {
        return Err(match (host, edition) {
            (Some(host), _) => no_hosted_project(dir, host, args),
            (None, Some(edition)) => no_edition_project(dir, edition, args),
            _ => no_project(dir, &here, args),
        });
    };
    let host = match route.edition {
        "java" if GRADLE.contains(&route.build) => Host::Gradle,
        "java" => {
            debug_assert!(MAVEN.contains(&route.build));
            Host::Maven
        }
        "rust" => Host::Cargo(rust(&route.project, path)?),
        "swift" => swift(&route.project, route.build, host)?,
        "csharp" => csharp(&route.project, route.build)?,
        _ => return Err(Code::Internal.with(format!("no host runs {}", route.build))),
    };
    Ok(Project {
        dir: route.project,
        host,
        nextest: false,
    })
}

/// The nearest folder to `here`, it or one above it, with a C# solution or project: the kind of
/// build, its file's ending.
fn csharp_route(here: &Path) -> Option<routing::Route> {
    here.ancestors().find_map(|dir| {
        let name = dotnet::build_in(dir)?;
        let build = dotnet::BUILDS
            .iter()
            .find(|ending| name.ends_with(**ending))?;
        Some(routing::Route {
            edition: CSHARP.edition,
            project: dir.to_path_buf(),
            build,
        })
    })
}

/// Of the route the other editions' builds found and C#'s, the one nearer the folder asked
/// about: refused, `which-edition`, where both are in one folder.
fn nearer(
    other: Option<routing::Route>,
    csharp: Option<routing::Route>,
) -> Result<Option<routing::Route>, Failure> {
    match (other, csharp) {
        (Some(other), Some(csharp)) if other.project == csharp.project => {
            let file = dotnet::build_in(&csharp.project).unwrap_or_default();
            Err(Code::WhichEdition.with(format!(
                "{} has both {} and {file}, so either edition could read it: say which with \
                 --edition={} or --edition={}",
                other.project.display(),
                other.build,
                other.edition,
                csharp.edition
            )))
        }
        (Some(other), Some(csharp)) => Ok(Some(if csharp.project.starts_with(&other.project) {
            csharp
        } else {
            other
        })),
        (other, csharp) => Ok(other.or(csharp)),
    }
}

/// The host of the C# solution or project in `dir`, whose `build` routed: dotnet, where a project
/// in it or below it depends on proptastic's C# library; refused, `no-library`, where none does.
fn csharp(dir: &Path, build: &str) -> Result<Host, Failure> {
    if dotnet::library(dir) {
        return Ok(Host::Dotnet);
    }
    Err(no_dotnet_library(dir, build))
}

/// A C# solution or project, by its `build`, none of whose projects depends on proptastic's C#
/// library, with how to add it.
fn no_dotnet_library(dir: &Path, build: &str) -> Failure {
    let file = dotnet::build_in(dir).unwrap_or_else(|| format!("*{build}"));
    let kind = if build == ".csproj" {
        "project"
    } else {
        "solution"
    };
    Code::NoLibrary.with(format!(
        "{} is a C# {kind}, by its {file}, but no project in it depends on {}, so it has no \
         properties to run. To add it to a test project:\n  dotnet add <test project> package {}",
        dir.display(),
        dotnet::LIBRARY,
        dotnet::LIBRARY
    ))
}

/// The builds `--host=<host>` runs, its edition's: refused, `option-value`, when `--edition`
/// names another edition. A host it doesn't know routes as if none were named.
fn hosted(
    host: &str,
    edition: Option<&str>,
    args: &[String],
) -> Result<&'static [Builds], Failure> {
    // `--host`'s choices are read before this, so a host it doesn't know is never asked for.
    let Some((_, builds)) = HOSTED.iter().find(|(name, _)| *name == host) else {
        return among(edition);
    };
    match edition {
        Some(named) if named != builds.edition => {
            let line: Vec<String> = typed_without(args, "edition");
            Err(Code::OptionValue.with(format!(
                "--host={host} runs the {} edition's properties, and --edition={named} names {}'s: \
                 say one of them.\n  {} {}",
                title(builds.edition),
                title(named),
                Proptastic::TOOL,
                line.join(" ")
            )))
        }
        _ => Ok(std::slice::from_ref(builds)),
    }
}

/// `args` without the option `name`, given as `--name=value` or `--name value`.
fn typed_without(args: &[String], name: &str) -> Vec<String> {
    let bare = format!("--{name}");
    let mut kept = Vec::new();
    let mut skip = false;
    for arg in args {
        if std::mem::take(&mut skip) {
            continue;
        }
        if *arg == bare {
            skip = true;
        } else if !arg.starts_with(&format!("{bare}=")) {
            kept.push(proptastic_hosts::quoted(arg));
        }
    }
    kept
}

/// Whether nextest runs `project`'s tests, `installed` saying whether `cargo nextest` runs here:
/// where it's installed, unless `--host=cargo` says otherwise; `--host=nextest` where it isn't is
/// refused, `option-value`, with the line on cargo (decision 132). Never for a Java project.
pub fn on_nextest(
    project: &Project,
    host: Option<&str>,
    installed: bool,
    args: &[String],
) -> Result<bool, Failure> {
    if !matches!(project.host, Host::Cargo(_)) {
        return Ok(false);
    }
    match host {
        Some("cargo") => Ok(false),
        Some("nextest") if !installed => {
            let line = corrected_line(Proptastic::TOOL, args, "nextest", "cargo")
                .map_or_else(String::new, |line| format!("\n{line}"));
            Err(Code::OptionValue.with(format!(
                "--host=nextest chooses nextest, and it isn't installed here: there's no \
                 cargo-nextest in cargo's home or on the PATH. Install it, or run on cargo:{line}"
            )))
        }
        _ => Ok(installed),
    }
}

/// The editions whose builds `--edition` lets route the directory: the one it names, or every
/// one without it.
fn among(edition: Option<&str>) -> Result<&'static [Builds], Failure> {
    // `--edition`'s choices are read before this, so it names one of the four.
    Ok(match edition {
        None => EDITIONS,
        Some("java") => &EDITIONS[..1],
        Some("rust") => &EDITIONS[1..2],
        Some("swift") => &EDITIONS[2..3],
        Some(_) => &EDITIONS[3..],
    })
}

/// The Cargo workspace `package`, the directory whose `Cargo.toml` routed, is in, read by the
/// `cargo` on `path`: refused, `no-library`, when proptastic isn't in its graph.
fn rust(package: &Path, path: Option<&str>) -> Result<Workspace, Failure> {
    let workspace = cargo::workspace(package, path).map_err(|unread| unread_by(unread, package))?;
    if !workspace.proptastic {
        let here = std::env::current_dir().unwrap_or_default();
        return Err(no_library(package, &here));
    }
    Ok(workspace)
}

/// The host of the Swift project in `dir`, whose `build` routed: Xcode where `--host=xcode` says,
/// or where it's an Xcode project; SwiftPM for a package that depends on proptastic's Swift
/// library; Xcode for one that doesn't, beside an Xcode project that does. Refused, `no-library`,
/// where nothing there depends on it.
fn swift(dir: &Path, build: &str, host: Option<&str>) -> Result<Host, Failure> {
    let package = SWIFTPM.contains(&build);
    let here = std::env::current_dir().unwrap_or_default();
    let xcode = host == Some("xcode") || !package;
    if xcode && xcode::library(dir) {
        return Ok(Host::Xcode);
    }
    if !package {
        return Err(no_xcode_library(dir, build));
    }
    if swift_library(dir) {
        return Ok(if xcode { Host::Xcode } else { Host::SwiftPM });
    }
    // The package doesn't depend on the library: an Xcode project or workspace beside it may.
    if xcode::library(dir) {
        return Ok(Host::Xcode);
    }
    Err(no_swift_library(dir, &here))
}

/// Whether the Swift package in `package` depends on proptastic's Swift library, by its
/// `Package.swift`.
fn swift_library(package: &Path) -> bool {
    std::fs::read_to_string(package.join(swiftpm::MANIFEST))
        .is_ok_and(|manifest| swiftpm::depends(&manifest))
}

/// A Cargo package that doesn't depend on proptastic, with how to add it, run from `here`.
fn no_library(package: &Path, here: &Path) -> Failure {
    let manifest = if std::fs::canonicalize(here).is_ok_and(|here| here == package) {
        String::new()
    } else {
        let manifest = package.join("Cargo.toml").display().to_string();
        format!(" --manifest-path {}", proptastic_hosts::quoted(&manifest))
    };
    Code::NoLibrary.with(format!(
        "{} is a Rust project, by its Cargo.toml, but nothing in it depends on {}, so it has no \
         properties to run. To add it to the package's tests:\n  cargo add --dev {}{manifest}",
        package.display(),
        cargo::LIBRARY,
        cargo::LIBRARY
    ))
}

/// cargo couldn't read the Rust project in `package`.
fn unread_by(unread: Unread, package: &Path) -> Failure {
    match unread {
        Unread::NoCargo => Code::Other.with(format!(
            "{} is a Rust project, by its Cargo.toml, and there's no cargo on the PATH to read it \
             with. Put cargo on the PATH, as rustup installs it, and run again.",
            package.display()
        )),
        Unread::Failed(said) => Code::Other.with(format!(
            "cargo couldn't read {}, a Rust project by its Cargo.toml. It said:\n{said}",
            package.display()
        )),
    }
}

/// An Xcode project that doesn't depend on proptastic's Swift library, by its `build`, with how
/// to add it: in Xcode, as a project's packages are added.
fn no_xcode_library(project: &Path, build: &str) -> Failure {
    Code::NoLibrary.with(format!(
        "{} is an Xcode project, by its {build}, but nothing in it depends on proptastic, so it \
         has no properties to run. To add it to the project's tests, in Xcode choose File > Add \
         Package Dependencies, enter {}, and add its {} library to the test target.",
        project.display(),
        swiftpm::REPOSITORY,
        swiftpm::LIBRARY
    ))
}

/// A Swift package that doesn't depend on proptastic's Swift library, with how to add it, run
/// from `here`.
fn no_swift_library(package: &Path, here: &Path) -> Failure {
    let path = if std::fs::canonicalize(here).is_ok_and(|here| here == package) {
        String::new()
    } else {
        format!(
            " --package-path {}",
            proptastic_hosts::quoted(&package.display().to_string())
        )
    };
    Code::NoLibrary.with(format!(
        "{} is a Swift project, by its Package.swift, but nothing in it depends on proptastic, so \
         it has no properties to run. To add it to the package's tests:\n  swift package{path} \
         add-dependency {} --from {SWIFT_VERSION}\n  swift package{path} add-target-dependency \
         {} <test target> --package {}",
        package.display(),
        swiftpm::REPOSITORY,
        swiftpm::LIBRARY,
        swiftpm::PACKAGE
    ))
}

/// The release of proptastic's Swift library a package is told to add.
const SWIFT_VERSION: &str = "1.2.0";

/// `Swift`, as a sentence names the edition `swift`; `C#` for `csharp`.
fn title(edition: &str) -> String {
    if edition == CSHARP.edition {
        return "C#".to_string();
    }
    let mut letters = edition.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

/// `--edition=<edition>`, and none of its build files in `dir` or above it: a Cargo.toml for
/// Rust, a Package.swift for Swift.
fn no_edition_project(dir: &str, edition: &str, args: &[String]) -> Failure {
    let command = args.first().map_or("run", String::as_str);
    let file = match edition {
        "swift" => "a Package.swift",
        "csharp" => "a .slnx, .sln or .csproj",
        _ => "a Cargo.toml",
    };
    Code::NoProject.with(format!(
        "there's no {} project {} for proptastic to run: --edition={edition} looks for {file} \
         there or above it.\nGo to your project, or name its directory:\n  {} {command} <project \
         directory> --edition={edition}",
        title(edition),
        place(dir),
        Proptastic::TOOL
    ))
}

/// `--host=<host>`, and none of its build files in `dir` or above it.
fn no_hosted_project(dir: &str, host: &str, args: &[String]) -> Failure {
    let command = args.first().map_or("run", String::as_str);
    let (kind, files) = match host {
        "gradle" => (
            "Gradle build",
            "build.gradle(.kts) or settings.gradle(.kts)",
        ),
        "maven" => ("Maven build", "a pom.xml"),
        "swiftpm" => ("Swift package", "a Package.swift"),
        "xcode" => (
            "Xcode project",
            "a .xcodeproj, .xcworkspace or Package.swift",
        ),
        "dotnet" => ("C# solution or project", "a .slnx, .sln or .csproj"),
        _ => ("Rust project", "a Cargo.toml"),
    };
    Code::NoProject.with(format!(
        "there's no {kind} {} for proptastic to run: --host={host} looks for {files} there or \
         above it.\nGo to your project, or name its directory:\n  {} {command} <project \
         directory> --host={host}",
        place(dir),
        Proptastic::TOOL
    ))
}

/// `here`, or `in <dir>`, as a sentence says where `dir` is.
fn place(dir: &str) -> String {
    if dir == "." {
        "here".to_string()
    } else {
        format!("in {dir}")
    }
}

/// No build proptastic runs in `here`, or above it.
fn no_project(dir: &str, here: &Path, args: &[String]) -> Failure {
    let command = args.first().map_or("run", String::as_str);
    Code::NoProject.with(format!(
        "there's no project {} for proptastic to run.\nIt looked in {} and every directory \
         above it, for build.gradle(.kts), settings.gradle(.kts), pom.xml, Cargo.toml, \
         Package.swift, .xcodeproj, .xcworkspace, .slnx, .sln or .csproj.\nGo to \
         your project, or name its directory:\n  {} {command} <project directory>",
        place(dir),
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

    /// `find` with no `--edition` and no line typed, by the cargo running these tests.
    fn found(dir: &Path) -> Result<Project, Failure> {
        find(
            &dir.display().to_string(),
            None,
            None,
            &[],
            Some(&cargo_path()),
        )
    }

    /// The PATH's value, with the cargo running these tests first on it when cargo runs them: a
    /// test binary run alone, as mutastic runs it, has no `CARGO`, and finds the PATH's.
    fn cargo_path() -> String {
        let path = std::env::var_os("PATH").unwrap_or_default();
        let running = std::env::var_os("CARGO")
            .map(|cargo| Path::new(&cargo).parent().unwrap().to_path_buf());
        let dirs = running.into_iter().chain(std::env::split_paths(&path));
        std::env::join_paths(dirs).unwrap().into_string().unwrap()
    }

    /// `dir` with a package's `Cargo.toml`, named `app`, and its `src/lib.rs`, its dependencies
    /// `dependencies`.
    fn package(dir: &Path, dependencies: &str) {
        let manifest = format!(
            "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n\
             [dependencies]\n{dependencies}"
        );
        std::fs::write(dir.join("Cargo.toml"), manifest).unwrap();
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("src/lib.rs"), "").unwrap();
    }

    #[test]
    fn a_host_proptastic_doesnt_know_routes_as_if_none_were_named() {
        assert_eq!(hosted("ant", None, &[]).unwrap().len(), EDITIONS.len());
        assert_eq!(hosted("ant", Some("rust"), &[]).unwrap()[0].edition, "rust");
        assert_eq!(hosted("cargo", Some("rust"), &[]).unwrap()[0].files, CARGO);
    }

    #[test]
    fn nextest_runs_a_rust_project_where_its_installed_unless_the_host_says() {
        let workspace = Workspace {
            root: PathBuf::from("/w"),
            target: PathBuf::from("/w/target"),
            proptastic: true,
            packages: Vec::new(),
        };
        let rust = Project {
            dir: PathBuf::from("/w"),
            host: Host::Cargo(workspace),
            nextest: false,
        };
        let java = Project {
            dir: PathBuf::from("/j"),
            host: Host::Gradle,
            nextest: false,
        };
        let typed = args("run /w --host=nextest");
        let on = |project, host, installed| on_nextest(project, host, installed, &typed);
        assert_eq!(on(&rust, None, true).ok(), Some(true));
        assert_eq!(on(&rust, None, false).ok(), Some(false));
        assert_eq!(on(&rust, Some("cargo"), true).ok(), Some(false));
        assert_eq!(on(&rust, Some("nextest"), true).ok(), Some(true));
        assert_eq!(on(&java, None, true).ok(), Some(false));
        let missing = on(&rust, Some("nextest"), false).unwrap_err();
        assert_eq!(missing.code, Code::OptionValue);
        assert_eq!(
            missing.message,
            "--host=nextest chooses nextest, and it isn't installed here: there's no \
             cargo-nextest in cargo's home or on the PATH. Install it, or run on cargo:\n  \
             proptastic run /w --host=cargo"
        );
        let untyped = on_nextest(&rust, Some("nextest"), false, &[]).unwrap_err();
        assert!(untyped.message.ends_with("or run on cargo:"));
    }

    #[test]
    fn an_id_is_c_and_eight_hex_digits() {
        assert!(is_counterexample_id("c4f1a2b9e"));
        assert!(!is_counterexample_id("c4F1A2B9E"));
        assert!(!is_counterexample_id("m4f1a2b9e"));
        assert!(!is_counterexample_id("c4f1a2b9"));
    }

    #[test]
    fn a_swift_package_without_the_library_is_told_how_to_add_it_from_where_it_is() {
        let package = tree(&["Package.swift"]);
        let here = no_swift_library(&package, &package);
        assert!(
            here.message
                .contains("\n  swift package add-dependency https://github.com/proptastic/")
        );
        let elsewhere = no_swift_library(&package, Path::new("/"));
        let path = format!(
            "\n  swift package --package-path {} add-dependency",
            package.display()
        );
        assert!(elsewhere.message.contains(&path), "{}", elsewhere.message);
        std::fs::remove_dir_all(package).ok();
    }

    /// `dir`'s C# project `name`, depending on proptastic's C# library.
    fn csproj(dir: &Path, name: &str) {
        let project = dir.join(name);
        std::fs::create_dir_all(project.parent().unwrap()).unwrap();
        std::fs::write(project, r#"<PackageReference Include="Proptastic" />"#).unwrap();
    }

    /// `find` from `dir` with `--edition` and `--host` as given.
    fn found_as(dir: &Path, edition: Option<&str>, host: Option<&str>) -> Result<Project, Failure> {
        find(&dir.display().to_string(), edition, host, &[], None)
    }

    #[test]
    fn a_csharp_solution_or_project_is_run_on_dotnet_from_the_nearest() {
        let dir = tree(&["Bank.slnx", "Bank.sln"]);
        csproj(&dir, "tests/Bank.Tests/Bank.Tests.csproj");
        let solution = found_as(&dir, None, None).unwrap();
        assert_eq!(
            (solution.host.clone(), solution.edition()),
            (Host::Dotnet, "csharp")
        );
        assert_eq!(solution.dir, dir);
        let project = found_as(&dir.join("tests/Bank.Tests"), None, None).unwrap();
        assert_eq!(project.dir, dir.join("tests/Bank.Tests"));
        let below = dir.join("tests/Bank.Tests/Accounts");
        std::fs::create_dir_all(&below).unwrap();
        assert_eq!(
            found_as(&below, None, None).unwrap().dir,
            dir.join("tests/Bank.Tests")
        );
        let chosen = found_as(&dir, Some("csharp"), Some("dotnet")).unwrap();
        assert_eq!(chosen.host, Host::Dotnet);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_csharp_build_nearer_than_another_editions_is_chosen_and_one_beside_it_is_asked() {
        let dir = tree(&["build.gradle.kts", "app/Cargo.toml"]);
        csproj(&dir, "tests/Bank.Tests/Bank.Tests.csproj");
        csproj(&dir, "app/App.csproj");
        let nearer = found_as(&dir.join("tests/Bank.Tests"), None, None).unwrap();
        assert_eq!(nearer.host, Host::Dotnet);
        assert_eq!(found_as(&dir, None, None).unwrap().host, Host::Gradle);
        let beside = found_as(&dir.join("app"), None, None).unwrap_err();
        assert_eq!(beside.code, Code::WhichEdition);
        assert_eq!(
            beside.message,
            format!(
                "{} has both Cargo.toml and App.csproj, so either edition could read it: say \
                 which with --edition=rust or --edition=csharp",
                dir.join("app").display()
            )
        );
        let csharp = found_as(&dir.join("app"), Some("csharp"), None).unwrap();
        assert_eq!(csharp.host, Host::Dotnet);
        let java = found_as(&dir.join("tests/Bank.Tests"), Some("java"), None).unwrap();
        assert_eq!((java.host, java.dir), (Host::Gradle, dir.clone()));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_csharp_build_without_the_library_is_told_how_to_add_it() {
        let dir = tree(&["Bank.slnx", "src/Bank/Bank.csproj", "One/One.csproj"]);
        let solution = found_as(&dir, None, None).unwrap_err();
        assert_eq!(solution.code, Code::NoLibrary);
        assert_eq!(
            solution.message,
            format!(
                "{} is a C# solution, by its Bank.slnx, but no project in it depends on \
                 Proptastic, so it has no properties to run. To add it to a test project:\n  \
                 dotnet add <test project> package Proptastic",
                dir.display()
            )
        );
        let project = found_as(&dir.join("One"), None, None).unwrap_err();
        assert!(
            project
                .message
                .contains("is a C# project, by its One.csproj")
        );
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn no_csharp_build_is_said_with_what_was_looked_for() {
        let dir = tree(&["empty/"]);
        let edition = found_as(&dir, Some("csharp"), None).unwrap_err();
        assert_eq!(edition.code, Code::NoProject);
        assert!(
            edition.message.contains("there's no C# project in ")
                && edition
                    .message
                    .contains("--edition=csharp looks for a .slnx, .sln or .csproj"),
            "{}",
            edition.message
        );
        let host = found_as(&dir, None, Some("dotnet")).unwrap_err();
        assert!(
            host.message
                .contains("there's no C# solution or project in ")
                && host
                    .message
                    .contains("--host=dotnet looks for a .slnx, .sln or .csproj"),
            "{}",
            host.message
        );
        let wrong = found_as(&dir, Some("java"), Some("dotnet")).unwrap_err();
        assert_eq!(wrong.code, Code::OptionValue);
        assert!(
            wrong.message.contains("runs the C# edition's properties"),
            "{}",
            wrong.message
        );
        std::fs::remove_dir_all(dir).ok();
    }

    /// The tests that start a process or wait on the clock: the end-to-end tier.
    mod e2e;
}
