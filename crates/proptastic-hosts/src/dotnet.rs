//! .NET, as the C# edition's `hosts` binding (E19) has it: `dotnet test` over the solution or
//! project the CLI routed to, a `.slnx`, `.sln`, `.csproj` or `.fsproj`, every test on a first run; after, each
//! property selected by its test's full name, `Bank.AccountTests.KeepsTotal`. How a test is
//! selected is the test platform's: on the Microsoft Testing Platform, which a `global.json`'s
//! `test.runner` turns on, xUnit v3 takes `--filter-method`, as the library's rerun line writes it
//! (E3), a class as its methods, `Bank.NewTests.*`, and MSTest and NUnit take `--filter`, as xUnit
//! v3 does from 4.0, so a solution whose test projects aren't all xUnit v3's is given `--filter`; on VSTest, every
//! framework takes `--filter 'FullyQualifiedName=…'`. `dotnet test` runs every test project of a solution whichever
//! fails (decision 201), and runs each test however up to date its build is, so nothing is forced.
//! On the testing platform, a test project none of whose tests is chosen runs none, which it calls
//! a failure, exit code 8: that one is ignored, `--ignore-exit-code 8`. The settings reach the
//! tests as variables, which both platforms pass on.
//!
//! proptastic's files are in each test project's `bin/proptastic`, beside its `.csproj` or
//! `.fsproj`, or
//! `PROPTASTIC_DIR`'s, a relative one read from the project's folder, as the library reads it
//! (E4). Each test project with a manifest is a [`Module`].

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use proptastic_files::manifest::{self, Property};

use crate::{Host, Invocation, Module, Whole};

/// Where proptastic writes, in a test project's folder, unless `PROPTASTIC_DIR` says.
pub const FILES: &str = "bin/proptastic";

/// The endings of the files `dotnet test` runs, in the order one is chosen where a folder has
/// several: a solution, in either of its formats, before a project, C#'s or F#'s.
pub const BUILDS: &[&str] = &[".slnx", ".sln", ".csproj", ".fsproj"];

/// The endings of a project's file, C#'s and F#'s, as against a solution's.
pub const PROJECTS: &[&str] = &[".csproj", ".fsproj"];

/// The library's package, as a project's `PackageReference` names it, and its project's file, as a
/// `ProjectReference` to its source names it.
pub const LIBRARY: &str = "Proptastic";

/// The library's F# package, which depends on [`LIBRARY`], and its project's file, `.fsproj`.
pub const FSHARP_LIBRARY: &str = "Proptastic.FSharp";

/// The value of a `global.json`'s `test.runner` that turns the Microsoft Testing Platform on for
/// `dotnet test`.
pub const TESTING_PLATFORM: &str = "Microsoft.Testing.Platform";

/// xUnit v3's package, whose tests take `--filter-method` on the testing platform.
const XUNIT: &str = "xunit.v3";

/// What a test project's file names to run its tests: a framework's package, or the property
/// that marks one. A project that names none, the library's own or an app's, runs no tests.
const TEST_PROJECTS: &[&str] = &["xunit", "MSTest", "NUnit", "TUnit", "<IsTestProject>true"];

/// The testing platform's exit code for a test project that ran no test: one whose tests none
/// chosen are in.
const ZERO_TESTS: &str = "8";

/// `dotnet`, as the PATH finds it.
const PROGRAM: &str = "dotnet";

/// The call a C# property starts with.
const FOR_ALL: &str = "ForAll(";

/// The call an F# property starts with, `forAll (` or `forAll(`.
const FSHARP_FOR_ALL: &str = "forAll";

/// Folders no test project is in, or that are a project's own output.
const NOT_PROJECTS: &[&str] = &["bin", "obj", "node_modules", "artifacts", "TestResults"];

/// How deep under the routed folder a test project is looked for.
const DEPTH: usize = 6;

/// How `dotnet test` runs the tests, and so how it selects one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    /// The Microsoft Testing Platform, `global.json`'s `test.runner`; `xunit` where a test
    /// project's tests are xUnit v3's, which takes `--filter-method`.
    Testing {
        /// Whether a test project's tests are xUnit v3's.
        xunit: bool,
    },
    /// VSTest, `dotnet test`'s own without a `global.json` that says otherwise: `--filter`.
    VsTest,
}

/// A C# or F# solution's or project's tests, run by `dotnet test` in its folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dotnet {
    /// The folder the solution or project is in.
    pub root: PathBuf,
    /// The solution or project file in it `dotnet test` runs, by its name: `Bank.slnx`.
    pub build: String,
    /// How the tests run.
    pub platform: Platform,
    /// `PROPTASTIC_DIR`, where it's set.
    pub files: Option<String>,
}

impl Dotnet {
    /// The solution or project in `root`, run by `dotnet` on `path`, the PATH's value; `files` is
    /// `PROPTASTIC_DIR`'s. `None` when there's no `dotnet` on the PATH, or nothing in `root` for it
    /// to run.
    pub fn at(root: &Path, path: Option<&str>, files: Option<&str>) -> Option<Dotnet> {
        crate::on_path(PROGRAM, path?)?;
        let build = build_in(root)?;
        let platform = if on_testing_platform(root) {
            Platform::Testing {
                xunit: only_xunit(root),
            }
        } else {
            Platform::VsTest
        };
        Some(Dotnet {
            root: root.to_path_buf(),
            build,
            platform,
            files: files.map(str::to_string),
        })
    }

    /// `dotnet test` on the solution or project, then `args`, in its folder.
    fn test(&self, args: Vec<String>, build: &[String]) -> Invocation {
        let mut words = vec!["test".to_string()];
        match self.platform {
            Platform::Testing { .. } => {
                let option = if is_project(&self.build) {
                    "--project"
                } else {
                    "--solution"
                };
                words.extend([option.to_string(), self.build.clone()]);
            }
            Platform::VsTest => words.push(self.build.clone()),
        }
        words.extend(args);
        words.extend(build.iter().cloned());
        Invocation {
            program: vec![PROGRAM.to_string()],
            args: words,
            dir: self.root.clone(),
            elsewhere: crate::xcode::IN,
        }
    }

    /// The test project in `dir` as a module.
    fn module(&self, dir: &Path) -> Module {
        Module {
            dir: dir.to_path_buf(),
            files: crate::files_of(dir, self.files.as_deref(), FILES),
            path: String::new(),
        }
    }
}

/// Whether `build`, a file's name, is a project's, C#'s or F#'s, rather than a solution's.
pub fn is_project(build: &str) -> bool {
    PROJECTS.iter().any(|ending| build.ends_with(ending))
}

/// The solution or project in `dir` `dotnet test` runs: the first of each ending in [`BUILDS`]'s
/// order, the first by name among several.
pub fn build_in(dir: &Path) -> Option<String> {
    routed(dir).map(|(name, _)| name)
}

/// The solution or project in `dir` `dotnet test` runs, as [`build_in`] chooses it, and the
/// ending of [`BUILDS`] it has.
pub fn routed(dir: &Path) -> Option<(String, &'static str)> {
    let names: BTreeSet<String> = std::fs::read_dir(dir)
        .ok()?
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    BUILDS.iter().find_map(|ending| {
        names
            .iter()
            .find(|name| name.len() > ending.len() && name.ends_with(ending))
            .map(|name| (name.clone(), *ending))
    })
}

/// Whether `dotnet test` runs on the Microsoft Testing Platform in `dir`: the nearest
/// `global.json` in it or above it says so, by its `test.runner`.
pub fn on_testing_platform(dir: &Path) -> bool {
    dir.ancestors()
        .map(|dir| dir.join("global.json"))
        .find(|file| file.is_file())
        .and_then(|file| std::fs::read_to_string(file).ok())
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .is_some_and(|global| global["test"]["runner"] == TESTING_PLATFORM)
}

/// What a `global.json` says to run its tests on the testing platform, after what introduces it.
const RUNNER: &str = "say in global.json, beside the solution or above it, that the tests run on \
                      Microsoft.Testing.Platform:\n  \
                      { \"test\": { \"runner\": \"Microsoft.Testing.Platform\" } }\n";

/// What to change where a build failed with `tail`, its last lines, because its tests run on the
/// Microsoft Testing Platform and no `global.json` says so: from the .NET 10 SDK `dotnet test`
/// won't build them for VSTest. A line to say before how to see it all; empty for another failure.
pub fn remedy(tail: &[String]) -> String {
    const REFUSED: &str =
        "Testing with VSTest target is no longer supported by Microsoft.Testing.Platform";
    if tail.iter().any(|line| line.contains(REFUSED)) {
        format!("To fix it, {RUNNER}")
    } else {
        String::new()
    }
}

/// As [`remedy`], for a build in `root` whose output went to the terminal, so it can't be read:
/// said as an if, where a test project there was restored with the testing platform and no
/// `global.json` turns it on.
pub fn likely_remedy(root: &Path) -> String {
    let restored = |project: &PathBuf| {
        let assets = project.with_file_name("obj").join("project.assets.json");
        std::fs::read_to_string(assets)
            .is_ok_and(|assets| assets.contains("Microsoft.Testing.Platform.MSBuild/"))
    };
    if !on_testing_platform(root) && projects(root).iter().any(restored) {
        format!("If it says testing with VSTest is no longer supported, {RUNNER}")
    } else {
        String::new()
    }
}

/// The C# and F# projects in `root` or below it, by their `.csproj` or `.fsproj`, in order of
/// their paths: not in a hidden folder, nor a project's output.
pub fn projects(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    look(root, 0, &mut found);
    found.sort();
    found
}

/// Looks in `dir`, `depth` below the root, for `.csproj` and `.fsproj` files.
fn look(dir: &Path, depth: usize, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            let skipped = name.starts_with('.') || NOT_PROJECTS.contains(&name.as_str());
            if !skipped && depth < DEPTH {
                look(&path, depth + 1, found);
            }
        } else if is_project(&name) {
            found.push(path);
        }
    }
}

/// Whether every test project in `root` or below it is xUnit v3's, and there's one: only then can
/// `--filter-method` select, as `dotnet test` passes a solution's options to each test project,
/// and on the testing platform MSTest's and NUnit's stop at an option they don't know, where
/// every framework there takes `--filter`.
pub fn only_xunit(root: &Path) -> bool {
    let tests: Vec<String> = projects(root)
        .iter()
        .filter_map(|project| std::fs::read_to_string(project).ok())
        .filter(|text| TEST_PROJECTS.iter().any(|named| text.contains(named)))
        .collect();
    !tests.is_empty() && tests.iter().all(|text| text.contains(XUNIT))
}

/// The test app `dotnet build` made of the test project in `dir`, on the testing platform: its
/// `<name>.dll` in `bin/<configuration>/<framework>`, `<name>` the project file's, the newest where
/// several configurations or frameworks have one. `None` before a build, or where the project's
/// assembly is named otherwise.
pub fn app(dir: &Path) -> Option<PathBuf> {
    let project = project_in(dir)?;
    let name = format!("{}.dll", project.file_stem()?.to_str()?);
    let mut found: Vec<(std::time::SystemTime, PathBuf)> = Vec::new();
    for configuration in subfolders(&dir.join("bin")) {
        for framework in subfolders(&configuration) {
            let app = framework.join(&name);
            if let Ok(modified) = app.metadata().and_then(|meta| meta.modified()) {
                found.push((modified, app));
            }
        }
    }
    found.into_iter().max().map(|(_, app)| app)
}

/// The `.csproj` in `dir`, else its `.fsproj`, the first by name among several.
pub fn project_in(dir: &Path) -> Option<PathBuf> {
    let mut projects: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .is_some_and(|name| is_project(&name.to_string_lossy()))
        })
        .collect();
    projects.sort_by_key(|path| {
        (
            path.extension().is_some_and(|ending| ending == "fsproj"),
            path.clone(),
        )
    });
    projects.into_iter().next()
}

/// The tool that rewrites a copy of a test app's folder for fuzz's coverage.
pub const COVER: &str = "proptastic-cover.dll";

/// `proptastic-cover`, as the restore of the test project in `dir` found the library: in the
/// package's `tools/cover`, or, where the project references the library's own source, in the
/// build of `Proptastic.Cover` beside it, of the configuration and framework `app` was built
/// for. None where the restore found no library, or one too old to have the tool.
pub fn cover_tool(dir: &Path, app: &Path) -> Option<PathBuf> {
    let assets = std::fs::read_to_string(dir.join("obj/project.assets.json")).ok()?;
    let assets: serde_json::Value = serde_json::from_str(&assets).ok()?;
    let library = assets["libraries"]
        .as_object()?
        .iter()
        .find(|(name, _)| name.split('/').next() == Some(LIBRARY))
        .map(|(_, library)| library)?;
    let path = library["path"].as_str()?;
    let tool = match library["type"].as_str()? {
        "package" => assets["packageFolders"]
            .as_object()?
            .keys()
            .map(|folder| Path::new(folder).join(path).join("tools/cover").join(COVER))
            .find(|tool| tool.is_file())?,
        "project" => {
            let framework = app.parent()?;
            let configuration = framework.parent()?;
            dir.join(path)
                .parent()?
                .parent()?
                .join("Proptastic.Cover/bin")
                .join(configuration.file_name()?)
                .join(framework.file_name()?)
                .join(COVER)
        }
        _ => return None,
    };
    tool.is_file().then_some(tool)
}

/// The folders in `dir`, none where there's no `dir`.
fn subfolders(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir).map_or_else(
        |_| Vec::new(),
        |entries| {
            entries
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| path.is_dir())
                .collect()
        },
    )
}

/// The words that select the test `name`, as [`test_name`] names it, alone in the test app of the
/// project whose file, and the `Directory.Build.props` above it, read `project`, started itself:
/// an xUnit v3 app reads
/// its own runner's words, `-method`, as it takes the testing platform's only from `dotnet test`,
/// unless `UseMicrosoftTestingPlatformRunner` makes the platform its runner, when it reads the
/// platform's `--filter-method`; another's, the platform's `--filter`.
pub fn alone(project: &str, name: &str) -> Vec<String> {
    if project.contains(XUNIT) {
        let option = if platform_runner(project) {
            "--filter-method"
        } else {
            "-method"
        };
        return vec![option.to_string(), name.to_string()];
    }
    selection(Platform::Testing { xunit: false }, &[name.to_string()], &[])
}

/// Whether `project` makes the testing platform its xUnit v3 app's runner, whatever starts it:
/// `<UseMicrosoftTestingPlatformRunner>true</UseMicrosoftTestingPlatformRunner>`.
fn platform_runner(project: &str) -> bool {
    project
        .split("<UseMicrosoftTestingPlatformRunner")
        .skip(1)
        .any(|rest| {
            rest.split_once('>').is_some_and(|(_, value)| {
                value.trim_start().to_ascii_lowercase().starts_with("true")
            })
        })
}

/// The text of each `Directory.Build.props` in `dir` or a folder above it, nearest first: MSBuild
/// imports the nearest into a project there, which may import those above it.
pub fn build_props(dir: &Path) -> String {
    dir.ancestors()
        .filter_map(|dir| std::fs::read_to_string(dir.join("Directory.Build.props")).ok())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Whether `project`, a `.csproj`'s or `.fsproj`'s text, depends on the library: a
/// `PackageReference` to `Proptastic` or `Proptastic.FSharp`, or a `ProjectReference` to its
/// `Proptastic.csproj` or `Proptastic.FSharp.fsproj`.
pub fn depends(project: &str) -> bool {
    [(LIBRARY, "csproj"), (FSHARP_LIBRARY, "fsproj")]
        .iter()
        .any(|(library, ending)| {
            project.contains(&format!("\"{library}\""))
                || project.contains(&format!("{library}.{ending}\""))
                || project.contains(&format!("/{library}.{ending}"))
                || project.contains(&format!("\\{library}.{ending}"))
        })
}

/// Whether a project in `root` or below it depends on the library.
pub fn library(root: &Path) -> bool {
    projects(root)
        .iter()
        .any(|project| std::fs::read_to_string(project).is_ok_and(|text| depends(&text)))
}

/// The test's full name the filters take, from its manifest's line: its id's class, as
/// [`full_name`] names it, and its `method`, as the id spells it otherwise where the method's name
/// has a space, comma or parenthesis, as an F# test's may, `splitting a bill keeps every cent`,
/// which the id writes `splitting_a_bill_keeps_every_cent`.
pub fn test_name(property: &Property) -> String {
    match property.id.rsplit_once('#') {
        Some((class, _)) if !property.method.is_empty() => {
            format!("{}.{}", generic(class), property.method)
        }
        _ => full_name(&property.id),
    }
}

/// The test's full name the filters take, from a manifest's `id`, `Bank.AccountTests#KeepsTotal`:
/// `Bank.AccountTests.KeepsTotal`, a nested class's after its `+` as .NET names it, and a generic
/// class's as NUnit names it, `Bank.Box<Int32>.Keeps` for ``Bank.Box`1[Int32]#Keeps``.
pub fn full_name(id: &str) -> String {
    match id.rsplit_once('#') {
        Some((class, method)) => format!("{}.{method}", generic(class)),
        None => generic(id),
    }
}

/// A class the id names, its generics' arity and bracketed arguments, ``Box`1[Int32;String]``, as
/// NUnit names them, `Box<Int32,String>`: an argument generic itself the same way,
/// ``Deep`2[Int32;List`1[String]]`` as `Deep<Int32,List<String>>`, and an array's `[;]` as `[,]`.
fn generic(class: &str) -> String {
    let mut out = String::new();
    let mut rest = class;
    while let Some(tick) = rest.find('`') {
        out.push_str(&rest[..tick]);
        let after = &rest[tick + 1..];
        let digits = after
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(after.len());
        rest = &after[digits..];
        if let Some(arguments) = rest.strip_prefix('[') {
            let end = closing(arguments);
            out.push('<');
            out.push_str(&generic(&arguments[..end]).replace(';', ","));
            out.push('>');
            rest = arguments.get(end + 1..).unwrap_or("");
        }
    }
    out.push_str(rest);
    out
}

/// Where the `]` closing a bracket already opened falls in `text`, past any pair inside it; the
/// text's end where none does.
fn closing(text: &str) -> usize {
    let mut depth = 0usize;
    for (at, character) in text.char_indices() {
        match character {
            '[' => depth += 1,
            ']' if depth == 0 => return at,
            ']' => depth -= 1,
            _ => {}
        }
    }
    text.len()
}

/// The words that select `properties` and every test of the classes `classes`, by `platform`:
/// on the testing platform with xUnit v3, `--filter-method` for each, once, a class as its
/// methods, `Bank.NewTests.*`, as xUnit keeps only the tests both `--filter-method` and
/// `--filter-class` select, and before 4.0 refuses `--filter`; else one `--filter` expression,
/// `FullyQualifiedName=` a property's full name, `~` a class's and a dot, any of them.
pub fn selection(platform: Platform, properties: &[String], classes: &[String]) -> Vec<String> {
    if platform == (Platform::Testing { xunit: true }) {
        let classes = classes.iter().map(|name| format!("{name}.*"));
        let mut words: Vec<String> = Vec::new();
        let mut seen: BTreeSet<String> = BTreeSet::new();
        for name in properties.iter().cloned().chain(classes) {
            if seen.insert(name.clone()) {
                words.extend(["--filter-method".to_string(), name]);
            }
        }
        return words;
    }
    let methods = properties
        .iter()
        .map(|name| format!("FullyQualifiedName={name}"));
    let classes = classes
        .iter()
        .map(|name| format!("FullyQualifiedName~{name}."));
    let mut terms: Vec<String> = Vec::new();
    for term in methods.chain(classes) {
        if !terms.contains(&term) {
            terms.push(term);
        }
    }
    vec!["--filter".to_string(), terms.join("|")]
}

/// The C# classes, `Bank.AccountTests`, written in a source in `dir` or below it changed since
/// `since` that calls `ForAll(`: each file's namespace and its name, as a class is named for its
/// file; and the F# modules, `Billing.BillTests`, of a source that calls `forAll`.
fn changed(dir: &Path, since: std::time::SystemTime, found: &mut BTreeSet<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            if !name.starts_with('.') && !NOT_PROJECTS.contains(&name.as_str()) {
                changed(&path, since, found);
            }
            continue;
        }
        let newer = path
            .metadata()
            .and_then(|metadata| metadata.modified())
            .is_ok_and(|modified| modified > since);
        let Some((stem, language)) = source(&name).filter(|_| newer) else {
            continue;
        };
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        found.extend(class_of(stem, language, &text));
    }
}

/// The language a source's file is written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    /// C#, a `.cs`.
    CSharp,
    /// F#, a `.fs`.
    FSharp,
}

/// The name of the file `name` without its ending, and its language, where it's a C# or F#
/// source.
pub fn source(name: &str) -> Option<(&str, Language)> {
    name.strip_suffix(".cs")
        .map(|stem| (stem, Language::CSharp))
        .or_else(|| {
            name.strip_suffix(".fs")
                .map(|stem| (stem, Language::FSharp))
        })
}

/// The class the source `stem`, in `language`, holds its properties in, where it calls `ForAll(`
/// in C# or `forAll` in F#: a C# file's namespace and its name; an F# file's module, as
/// [`module`] reads it, else the one F# names for the file.
pub fn class_of(stem: &str, language: Language, text: &str) -> Option<String> {
    match language {
        Language::CSharp => text.contains(FOR_ALL).then(|| match namespace(text) {
            Some(space) => format!("{space}.{stem}"),
            None => stem.to_string(),
        }),
        Language::FSharp => text
            .contains(FSHARP_FOR_ALL)
            .then(|| module(text).unwrap_or_else(|| implicit_module(stem))),
    }
}

/// The module an F# source holds its tests in: the one it declares on the first line that does,
/// `module Billing.BillTests`, `module internal Billing.BillTests` or `module rec …`; in a
/// namespace, `namespace Billing`, its first module, `module BillTests =`, as
/// `Billing.BillTests`.
pub fn module(source: &str) -> Option<String> {
    let mut space: Option<&str> = None;
    for line in source.lines() {
        if let Some(named) = line.strip_prefix("namespace ") {
            space = named.split_whitespace().find(|word| *word != "rec");
            continue;
        }
        let Some(declared) = line.strip_prefix("module ") else {
            continue;
        };
        let mut words = declared
            .split_whitespace()
            .filter(|word| !matches!(*word, "rec" | "public" | "internal" | "private"));
        let named = words.next()?;
        return Some(match (space, words.next()) {
            (None, None) => named.to_string(),
            (Some(space), Some("=")) => format!("{space}.{named}"),
            _ => continue,
        });
    }
    None
}

/// The module F# makes of a file that declares none: its name, its first letter in upper case.
fn implicit_module(stem: &str) -> String {
    let mut letters = stem.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

/// The namespace a C# source declares, file-scoped, `namespace Bank;`, or in a block,
/// `namespace Bank {`: its first.
pub fn namespace(source: &str) -> Option<&str> {
    source.lines().find_map(|line| {
        let named = line.trim_start().strip_prefix("namespace ")?;
        let end = named
            .find(|c: char| c == ';' || c == '{' || c.is_whitespace())
            .unwrap_or(named.len());
        Some(&named[..end]).filter(|name| !name.is_empty())
    })
}

impl Host for Dotnet {
    fn name(&self) -> &'static str {
        "dotnet"
    }

    /// The test projects in the routed folder or below it with a manifest, in order of their
    /// folders.
    fn registered(&self) -> Vec<Module> {
        let mut dirs: Vec<PathBuf> = projects(&self.root)
            .iter()
            .filter_map(|project| project.parent().map(Path::to_path_buf))
            .collect();
        dirs.dedup();
        dirs.iter()
            .map(|dir| self.module(dir))
            .filter(|module| module.files.join(manifest::FILE).is_file())
            .collect()
    }

    /// `PROPTASTIC_DIR` from the routed folder, else its `bin/proptastic`.
    fn files(&self) -> PathBuf {
        crate::files_of(&self.root, self.files.as_deref(), FILES)
    }

    /// Every test of the solution or project: `dotnet test`, and the build's words.
    fn everything(&self, build: &[String]) -> Invocation {
        self.test(Vec::new(), build)
    }

    /// `dotnet test` selecting each property chosen, and every test of each class in `whole`; on
    /// the testing platform, a test project with none of them passes.
    fn only(
        &self,
        chosen: &[(&Module, &Property)],
        whole: &[Whole],
        build: &[String],
    ) -> Invocation {
        let properties: Vec<String> = chosen
            .iter()
            .map(|(_, property)| test_name(property))
            .collect();
        let classes: Vec<String> = whole.iter().map(|class| generic(&class.class)).collect();
        let mut args = selection(self.platform, &properties, &classes);
        if matches!(self.platform, Platform::Testing { .. }) {
            args.extend(["--ignore-exit-code".to_string(), ZERO_TESTS.to_string()]);
        }
        self.test(args, build)
    }

    /// The classes with a source in `module` changed since `since` that calls `ForAll(`, to run
    /// whole.
    fn added(&self, module: &Module, since: std::time::SystemTime) -> Vec<(String, String)> {
        let mut found = BTreeSet::new();
        changed(&module.dir, since, &mut found);
        found
            .into_iter()
            .map(|class| (class, String::new()))
            .collect()
    }

    /// The solution or project built and not run, `dotnet build`, so a pinned line that doesn't
    /// compile is told from a property that fails.
    fn compile(&self, _chosen: &[(&Module, &Property)]) -> Option<Invocation> {
        Some(Invocation {
            program: vec![PROGRAM.to_string()],
            args: vec!["build".to_string(), self.build.clone()],
            dir: self.root.clone(),
            elsewhere: crate::xcode::IN,
        })
    }

    fn test_runtime(
        &self,
        _module: &Module,
        _task: Option<&str>,
        _fallback: &Path,
    ) -> Result<crate::runtime::TestRuntime, String> {
        Err("the C# edition has no worker: fuzz searches in its test apps".to_string())
    }
}

#[cfg(test)]
mod tests;
