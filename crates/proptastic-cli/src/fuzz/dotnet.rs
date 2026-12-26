//! The search on a C# solution or project, as on Swift: there's no worker, as the test app is the
//! process that searches, inside `Check`. fuzz builds the tests, `dotnet build`, and each property
//! then runs in a process of its own, its test project's app on the Microsoft Testing Platform
//! started by `dotnet` for that test alone ([`dotnet::alone`]), armed as a Swift binary is:
//! `PROPTASTIC_FUZZ` its id, `PROPTASTIC_FUZZ_SEED` the next seed of its worker's stream,
//! `PROPTASTIC_BUDGET` its share of `--for`, `PROPTASTIC_TRIES` under `--tries`, and `STOP` on its
//! stdin when the search ends early. It answers in protocol 1's words on its stdout, read as Rust's
//! armed binaries are ([`super::armed`]).
//!
//! The branches it counts are the code under test's, as the library's `proptastic-cover` rewrote
//! them with probes (decision 66), on a copy of each test app's folder, `bin/proptastic-cover`, so
//! the project's own build is never changed: a covered build of its own. It's in `bin`, as the
//! library finds where to write its files from the nearest `bin` above the test app. Where it can't
//! be rewritten, the restore having found no library with the tool, or the tool refusing, the
//! search runs in the apps as built, unguided, each input drawn at random, the first line saying so
//! and why, and the summary counting no branches.
//!
//! Where it can't search, it says why, and fuzz runs host rounds, `dotnet test` with a filter for
//! each property ([`super::rounds`]): on VSTest, whose test projects aren't apps fuzz can start;
//! where the build failed or made no app of a property's project; or where the first app said
//! `NOT-READY`.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write as _;
use std::path::{Path, PathBuf};

use proptastic_hosts::Invocation;
use proptastic_hosts::dotnet::{self, Dotnet, Platform};
use proptastic_hosts::process::{self, Output};

use super::armed::Guided;
use super::armed::processes::{self, Talk, Timing};
use super::binaries::Target;
use super::live::Live;
use super::{Apps, Asked, Plan, Searched};

/// The program that runs a test app, as `dotnet test` runs it.
const PROGRAM: &str = "dotnet";

/// Searches `plan`'s properties in the test apps `dotnet` builds; or why it can't.
pub fn search(plan: &Plan<'_>, dotnet: &Dotnet, asked: &Asked<'_>) -> Guided {
    if dotnet.platform == Platform::VsTest {
        return Guided::Rounds(
            "on VSTest a test project isn't an app fuzz can start: a global.json whose \
             test.runner is Microsoft.Testing.Platform turns the testing platform on"
                .to_string(),
        );
    }
    let building = building(dotnet);
    let shown = building.shown(&asked.environment.cwd);
    if let Err(why) = built(&building, &shown, asked) {
        return Guided::Rounds(why);
    }
    // Stopped while it built, nothing is copied or rewritten.
    if tastic_terminal::stopping() {
        return Guided::Searched(Box::default());
    }
    let built = match apps(plan) {
        Ok(built) => built,
        Err(why) => return Guided::Rounds(why),
    };
    let (built, counting) = covering(built, dotnet, asked);
    let searched = Searched {
        valid: Some(0),
        apps: Some(counting),
        ..Searched::default()
    };
    let targets = targets(plan, &built, dotnet);
    let talk = Talk {
        streams: streams(asked),
        cwd: asked.environment.cwd.clone(),
        dir: super::dir_word(asked.words),
    };
    let live = Live::new(plan.live, plan.budget).with_tab(plan.tab);
    processes::searching(plan, &targets, searched, &talk, (live, Timing::ACTUAL))
}

/// `dotnet build` of the solution or project: fuzz takes no build words of its own.
fn building(dotnet: &Dotnet) -> Invocation {
    Invocation {
        program: vec![PROGRAM.to_string()],
        args: vec!["build".to_string(), dotnet.build.clone()],
        dir: dotnet.root.clone(),
        elsewhere: proptastic_hosts::xcode::IN,
    }
}

/// `building` run, said first where the answer doesn't stream; why fuzz runs rounds when it fails.
fn built(building: &Invocation, shown: &str, asked: &Asked<'_>) -> Result<(), String> {
    if !streams(asked) {
        let _ = writeln!(std::io::stderr(), "proptastic: building {shown}");
    }
    let ran = process::run(building, &[], Output::Kept)
        .map_err(|error| format!("couldn't run {shown}: {error}"))?;
    if ran.passed() || tastic_terminal::stopping() {
        return Ok(());
    }
    let last = ran
        .tail
        .iter()
        .rev()
        .find(|line| line.contains("error"))
        .or(ran.tail.last())
        .map_or("it said nothing", |line| line.trim());
    Err(format!("the build failed: {last}"))
}

/// Each property chosen's project's text, with the `Directory.Build.props` above it, and its test
/// app, as built; or why one can't run, its
/// project having made no app.
fn apps(plan: &Plan<'_>) -> Result<Vec<(String, PathBuf)>, String> {
    plan.chosen
        .iter()
        .map(|(module, _)| {
            dotnet::project_in(&module.dir)
                .and_then(|file| std::fs::read_to_string(file).ok())
                .map(|project| project + &dotnet::build_props(&module.dir))
                .zip(dotnet::app(&module.dir))
                .ok_or_else(|| {
                    format!(
                        "the build made no test app fuzz can start in {}",
                        module.dir.join("bin").display()
                    )
                })
        })
        .collect()
}

/// `built`, each app its covered copy, and how they count branches; or, where any can't be
/// covered, `built` as it is, unguided, and why.
fn covering(
    built: Vec<(String, PathBuf)>,
    dotnet: &Dotnet,
    asked: &Asked<'_>,
) -> (Vec<(String, PathBuf)>, Apps) {
    let mut copies: BTreeMap<PathBuf, PathBuf> = BTreeMap::new();
    let mut assemblies: BTreeSet<String> = BTreeSet::new();
    for (_, app) in &built {
        if copies.contains_key(app) {
            continue;
        }
        match cover(app, dotnet, asked) {
            Ok((copy, rewritten)) => {
                copies.insert(app.clone(), copy);
                assemblies.extend(rewritten);
            }
            Err(why) => return (built, Apps::Unguided(why)),
        }
    }
    let covered = built
        .into_iter()
        .map(|(project, app)| {
            let copy = copies.get(&app).cloned().unwrap_or(app);
            (project, copy)
        })
        .collect();
    (covered, Apps::Covered(listed(&assemblies)))
}

/// `app`'s folder copied to its project's `bin/proptastic-cover` and its code under test
/// rewritten with probes there: the copy's app, and the assemblies rewritten; or why it can't be.
fn cover(app: &Path, dotnet: &Dotnet, asked: &Asked<'_>) -> Result<(PathBuf, Vec<String>), String> {
    let (Some(folder), Some(file), Some(tests)) = (app.parent(), app.file_name(), app.file_stem())
    else {
        return Err(format!("{} isn't a test app", app.display()));
    };
    let project = folder.ancestors().nth(3).unwrap_or(folder);
    let tool = dotnet::cover_tool(project, app).ok_or_else(|| {
        format!(
            "the restore of {} found no Proptastic with proptastic-cover, which rewrites the code \
             under test to count its branches",
            project.display()
        )
    })?;
    let copy = project.join("bin/proptastic-cover");
    let _ = std::fs::remove_dir_all(&copy);
    copied(folder, &copy).map_err(|error| {
        format!(
            "couldn't copy {} to {}: {error}",
            folder.display(),
            copy.display()
        )
    })?;
    let covering = Invocation {
        program: vec![PROGRAM.to_string()],
        args: covering_args(
            &tool,
            &copy,
            &tests.to_string_lossy(),
            asked.line.value("cover"),
        ),
        dir: dotnet.root.clone(),
        elsewhere: proptastic_hosts::xcode::IN,
    };
    if !streams(asked) {
        let _ = writeln!(
            std::io::stderr(),
            "proptastic: rewriting {} to count its branches",
            copy.display()
        );
    }
    let shown = covering.shown(&asked.environment.cwd);
    match process::read(&covering, &[], Output::Kept) {
        Ok((ran, said)) if ran.passed() => Ok((copy.join(file), rewritten(&said))),
        Ok((ran, _)) => {
            let last = ran
                .tail
                .last()
                .map_or("it said nothing", |line| line.trim());
            Err(format!(
                "proptastic-cover couldn't rewrite {}: {last}",
                copy.display()
            ))
        }
        Err(error) => Err(format!("couldn't run {shown}: {error}")),
    }
}

/// What `proptastic-cover` is given: the tool, the copy to rewrite, the test assembly's name, and
/// the assemblies `cover`, `--cover`'s value, names.
fn covering_args(tool: &Path, copy: &Path, tests: &str, cover: Option<&str>) -> Vec<String> {
    let mut args = vec![
        tool.display().to_string(),
        copy.display().to_string(),
        tests.to_string(),
    ];
    args.extend(named(cover));
    args
}

/// The assemblies `--cover` names, comma-separated, for `proptastic-cover` to rewrite in place
/// of the code under test it finds itself: none when it isn't given.
fn named(cover: Option<&str>) -> Vec<String> {
    cover
        .into_iter()
        .flat_map(|names| names.split(','))
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_string)
        .collect()
}

/// The assemblies `proptastic-cover` said it rewrote, with a probe or more: each line
/// `covered\t<name>\t<probes>`.
fn rewritten(said: &str) -> Vec<String> {
    said.lines()
        .filter_map(|line| {
            let mut fields = line.split('\t');
            let (Some("covered"), Some(name), Some(probes)) =
                (fields.next(), fields.next(), fields.next())
            else {
                return None;
            };
            (probes.trim().parse::<u64>().ok()? > 0).then(|| name.to_string())
        })
        .collect()
}

/// `names` as a person lists them: `a`, `a and b`, `a, b and c`; `no assembly` for none.
fn listed(names: &BTreeSet<String>) -> String {
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    match names.split_last() {
        None => "no assembly".to_string(),
        Some((last, [])) => (*last).to_string(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
    }
}

/// `from`'s files and folders copied into `into`, made new. A folder or file that can't be read
/// fails it, as a copy missing one wouldn't run.
fn copied(from: &Path, into: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(into)?;
    let paths: Vec<PathBuf> = std::fs::read_dir(from).and_then(|entries| {
        entries
            .map(|entry| entry.map(|entry| entry.path()))
            .collect()
    })?;
    for path in paths {
        let to = into.join(path.file_name().unwrap_or_default());
        if path.is_dir() {
            copied(&path, &to)?;
        } else {
            std::fs::copy(&path, to)?;
        }
    }
    Ok(())
}

/// How each property chosen runs alone in its app, its project's text and app in `built`, in
/// order, by `dotnet`, in the routed folder.
fn targets<'a>(plan: &Plan<'a>, built: &[(String, PathBuf)], dotnet: &Dotnet) -> Vec<Target<'a>> {
    plan.chosen
        .iter()
        .zip(built)
        .map(|((module, property), (project, app))| {
            let mut args = vec![app.display().to_string()];
            args.extend(dotnet::alone(project, &dotnet::test_name(property)));
            Target {
                module,
                property,
                invocation: Invocation {
                    program: vec![PROGRAM.to_string()],
                    args,
                    dir: dotnet.root.clone(),
                    elsewhere: proptastic_hosts::xcode::IN,
                },
                armed: Vec::new(),
                runner: Vec::new(),
            }
        })
        .collect()
}

/// Whether the answer streams, as an agent's or JSON lines, with nothing else said on stderr.
fn streams(asked: &Asked<'_>) -> bool {
    matches!(asked.said.format, "agent" | "jsonl")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The assemblies rewritten are those `proptastic-cover` said it added a probe or more to;
    /// any other line is left.
    #[test]
    fn the_assemblies_rewritten_are_those_with_probes() {
        let said = [
            "covered\tSort\t12",
            "covered\tShapes\t0",
            "noise\tLists\t3",
            "covered\tLists",
            "covered\tTrees\tmany",
            "covered\tBank\t1",
        ]
        .join("\n");
        assert_eq!(rewritten(&said), ["Sort", "Bank"]);
    }

    /// Assemblies are listed as a person lists them.
    #[test]
    fn the_assemblies_cover_names_are_each_given_to_the_tool() {
        let (tool, copy) = (
            Path::new("/t/cover.dll"),
            Path::new("/p/bin/proptastic-cover"),
        );
        assert_eq!(
            covering_args(
                tool,
                copy,
                "Bank.Tests",
                Some("Humanizer, Humanizer.Extra,")
            ),
            [
                "/t/cover.dll",
                "/p/bin/proptastic-cover",
                "Bank.Tests",
                "Humanizer",
                "Humanizer.Extra"
            ]
        );
        assert_eq!(
            covering_args(tool, copy, "Bank.Tests", None),
            ["/t/cover.dll", "/p/bin/proptastic-cover", "Bank.Tests"]
        );
    }

    #[test]
    fn assemblies_are_listed_as_a_person_lists_them() {
        let names = |names: &[&str]| names.iter().map(|name| (*name).to_string()).collect();
        assert_eq!(listed(&names(&[])), "no assembly");
        assert_eq!(listed(&names(&["Sort"])), "Sort");
        assert_eq!(listed(&names(&["Sort", "Bank"])), "Bank and Sort");
        assert_eq!(
            listed(&names(&["Sort", "Bank", "Lists"])),
            "Bank, Lists and Sort"
        );
    }

    /// A folder is copied whole, its folders too, over what was there.
    #[test]
    fn a_folder_is_copied_whole() {
        let dir = std::env::temp_dir().join(format!("proptastic-copied-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("from/runtimes/linux")).unwrap();
        std::fs::write(dir.join("from/App.dll"), "app").unwrap();
        std::fs::write(dir.join("from/runtimes/linux/native.so"), "native").unwrap();
        copied(&dir.join("from"), &dir.join("into")).unwrap();
        let read = |file: &str| std::fs::read_to_string(dir.join("into").join(file)).unwrap();
        assert_eq!(read("App.dll"), "app");
        assert_eq!(read("runtimes/linux/native.so"), "native");
        assert!(copied(&dir.join("nowhere"), &dir.join("into")).is_err());
        std::fs::create_dir_all(dir.join("empty")).unwrap();
        let under_a_file = dir.join("App.dll/into");
        std::fs::write(dir.join("App.dll"), "").unwrap();
        assert!(copied(&dir.join("empty"), &under_a_file).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// A folder or file in the app that can't be read fails the copy, as a copy missing it
    /// wouldn't run.
    #[cfg(unix)]
    #[test]
    fn what_cant_be_read_fails_the_copy() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("proptastic-unread-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let shut = |path: &Path, mode: u32| {
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
        };
        std::fs::create_dir_all(dir.join("folder/runtimes")).unwrap();
        shut(&dir.join("folder/runtimes"), 0o000);
        std::fs::create_dir_all(dir.join("file")).unwrap();
        std::fs::write(dir.join("file/App.dll"), "app").unwrap();
        shut(&dir.join("file/App.dll"), 0o000);
        let readable = std::fs::read_dir(dir.join("folder/runtimes")).is_ok();
        assert!(readable || copied(&dir.join("folder"), &dir.join("into1")).is_err());
        assert!(readable || copied(&dir.join("file"), &dir.join("into2")).is_err());
        shut(&dir.join("folder/runtimes"), 0o755);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
