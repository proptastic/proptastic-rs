//! The search on a C# solution or project, as on Swift: there's no worker, as the test app is the
//! process that searches, inside `Check`. fuzz builds the tests, `dotnet build`, and each property
//! then runs in a process of its own, its test project's app on the Microsoft Testing Platform
//! started by `dotnet` for that test alone ([`dotnet::alone`]), armed as a Swift binary is:
//! `PROPTASTIC_FUZZ` its id, `PROPTASTIC_FUZZ_SEED` the next seed of its worker's stream,
//! `PROPTASTIC_BUDGET` its share of `--for`, `PROPTASTIC_TRIES` under `--tries`, and `STOP` on its
//! stdin when the search ends early. It answers in protocol 1's words on its stdout, read as Rust's
//! armed binaries are ([`super::armed`]).
//!
//! The C# edition counts no branches yet, so the search is unguided: each input drawn at random,
//! in one process for as long as the property's share, the first line saying so and the summary
//! counting no branches.
//!
//! Where it can't search, it says why, and fuzz runs host rounds, `dotnet test` with a filter for
//! each property ([`super::rounds`]): on VSTest, whose test projects aren't apps fuzz can start;
//! where the build failed or made no app of a property's project; or where the first app said
//! `NOT-READY`.

use std::io::Write as _;

use proptastic_hosts::Invocation;
use proptastic_hosts::dotnet::{self, Dotnet, Platform};
use proptastic_hosts::process::{self, Output};

use super::armed::Guided;
use super::armed::processes::{self, Talk, Timing};
use super::binaries::Target;
use super::live::Live;
use super::{Asked, Plan, Searched};
use crate::failure::Failure;

/// The program that runs a test app, as `dotnet test` runs it.
const PROGRAM: &str = "dotnet";

/// Searches `plan`'s properties in the test apps `dotnet` builds; or why it can't.
pub fn search(plan: &Plan<'_>, dotnet: &Dotnet, asked: &Asked<'_>) -> Result<Guided, Failure> {
    if dotnet.platform == Platform::VsTest {
        return Ok(Guided::Rounds(
            "on VSTest a test project isn't an app fuzz can start: a global.json whose \
             test.runner is Microsoft.Testing.Platform turns the testing platform on"
                .to_string(),
        ));
    }
    let searched = Searched {
        valid: Some(0),
        unguided: true,
        ..Searched::default()
    };
    let building = building(dotnet, &asked.line.build);
    let shown = building.shown(&asked.environment.cwd);
    if let Err(why) = built(&building, &shown, asked) {
        return Ok(Guided::Rounds(why));
    }
    if tastic_terminal::stopping() {
        return Ok(Guided::Searched(Box::new(searched)));
    }
    let targets = match targets(plan, dotnet) {
        Ok(targets) => targets,
        Err(why) => return Ok(Guided::Rounds(why)),
    };
    let talk = Talk {
        streams: streams(asked),
        cwd: asked.environment.cwd.clone(),
        dir: super::dir_word(asked.words),
    };
    let live = Live::new(plan.live, plan.budget).with_tab(plan.tab);
    Ok(processes::searching(
        plan,
        &targets,
        searched,
        &talk,
        (live, Timing::ACTUAL),
    ))
}

/// `dotnet build` of the solution or project, with the build's words.
fn building(dotnet: &Dotnet, build: &[String]) -> Invocation {
    let mut args = vec!["build".to_string(), dotnet.build.clone()];
    args.extend(build.iter().cloned());
    Invocation {
        program: vec![PROGRAM.to_string()],
        args,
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

/// How each property chosen runs alone in its test project's app, by `dotnet`, in the routed
/// folder; or why one can't, its project having made no app.
fn targets<'a>(plan: &Plan<'a>, dotnet: &Dotnet) -> Result<Vec<Target<'a>>, String> {
    plan.chosen
        .iter()
        .map(|(module, property)| {
            let made = dotnet::project_in(&module.dir)
                .and_then(|file| std::fs::read_to_string(file).ok())
                .zip(dotnet::app(&module.dir));
            let Some((project, app)) = made else {
                return Err(format!(
                    "the build made no test app fuzz can start in {}",
                    module.dir.join("bin").display()
                ));
            };
            let mut args = vec![app.display().to_string()];
            args.extend(dotnet::alone(&project, &property.id));
            Ok(Target {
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
            })
        })
        .collect()
}

/// Whether the answer streams, as an agent's or JSON lines, with nothing else said on stderr.
fn streams(asked: &Asked<'_>) -> bool {
    matches!(asked.said.format, "agent" | "jsonl")
}
