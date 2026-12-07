//! Building the models the tests follow, before the tests (the `modelBuild` binding, E31, and D10):
//! each spec in `models/tla` with a config of its own name, `<M>.tla` and `<M>.cfg`, model-checked
//! by TLC through the module proptastic's `Followed` writes, its state graph written beside it,
//! `<M>.dot`, to commit; and the Lake project in `models/lean` built, so `lean(…)` has its program.
//!
//! Cargo has no task graph, and a build script runs on every build, may have no network and mustn't
//! need Java, so these run as a step of their own: [`build`] from an example of the project's own,
//! run before the tests, and [`check`] from a test, so `cargo test` fails while a graph there isn't
//! the one TLC dumps from its spec.
//!
//! ```no_run
//! // examples/models.rs, whose `main` runs it: `cargo run --example models`, before `cargo test`.
//! proptastic::models::build();
//! ```
//!
//! TLC is the setting `PROPTASTIC_TLC`, the path to TLA+'s `tla2tools.jar`, run with `java` from
//! `JAVA_HOME`, else the `PATH` (the `tlc` binding, E18); Lake is found on the `PATH`, in
//! `$ELAN_HOME/bin` or in `~/.elan/bin`. `PROPTASTIC_MODELS` moves the models' directory.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use crate::settings::Settings;
use crate::tla::followed::{self, Written};
use crate::tla::tlc::{self, Work, absolute};

/// How long TLC has to check one spec.
const LIMIT: Duration = Duration::from_secs(600);

/// Writes each spec's state graph beside it, `models/tla/<M>.dot`, and builds the Lean models in
/// `models/lean`, printing what it did. A spec with more than 10,000 states gets no graph, and any
/// there is deleted, as a graph that big isn't worth committing. Without Lake it says how to
/// install it and builds no Lean model.
///
/// # Panics
///
/// When a setting is refused, `PROPTASTIC_TLC` isn't set and there's a spec to check, TLC can't
/// check one, or `lake build` fails: with what went wrong.
#[track_caller]
pub fn build() {
    let built = Settings::from_env()
        .map_err(|refused| refused.said(&|_| None))
        .and_then(|settings| {
            let place = Place::of(&settings);
            built(&place, &Lake::from_env())
        });
    match built {
        Ok(said) => said.iter().for_each(|line| println!("{line}")),
        Err(why) => panic!("{why}"),
    }
}

/// Checks that each spec's state graph, `models/tla/<M>.dot`, is the one TLC dumps from it now,
/// and that a spec too big for one has none, so a spec and the graph its tests follow can't drift
/// apart.
///
/// # Panics
///
/// When a graph there isn't TLC's, naming it and how to write it again, or when it can't check.
#[track_caller]
pub fn check() {
    let checked = Settings::from_env()
        .map_err(|refused| refused.said(&|_| None))
        .and_then(|settings| checked(&Place::of(&settings)));
    if let Err(why) = checked {
        panic!("{why}");
    }
}

/// Where the models are, and the TLC that checks them.
pub(crate) struct Place {
    pub models: PathBuf,
    pub tlc: Option<PathBuf>,
    pub java: PathBuf,
}

impl Place {
    /// Where `settings` say the models are, from the package's directory when cargo gives it.
    fn of(settings: &Settings) -> Self {
        let package = std::env::var_os("CARGO_MANIFEST_DIR").map(PathBuf::from);
        Self {
            models: package.unwrap_or_default().join(&settings.models),
            tlc: settings.tlc.clone(),
            java: tlc::java(std::env::var("JAVA_HOME").ok().as_deref()),
        }
    }

    fn tla(&self) -> PathBuf {
        self.models.join("tla")
    }
}

/// Builds the models at `place`, with `lake`: what it did, a line each.
pub(crate) fn built(place: &Place, lake: &Lake) -> Result<Vec<String>, String> {
    let mut said = Vec::new();
    let tla = place.tla();
    let specs = specs(&tla);
    if !specs.is_empty() {
        let work = Work::new()?;
        for spec in &specs {
            let committed = tla.join(format!("{spec}.dot"));
            match dumped(place, spec, &work.path.join(spec))? {
                Some(dot) => {
                    std::fs::copy(&dot, &committed).map_err(|error| written(&committed, &error))?;
                    said.push(format!("proptastic: wrote {}", committed.display()));
                }
                None => {
                    let deleted = std::fs::remove_file(&committed).is_ok();
                    said.extend(
                        deleted.then(|| format!("proptastic: deleted {}", committed.display())),
                    );
                    said.push(undumped(&tla.join(format!("{spec}.tla"))));
                }
            }
        }
    }
    said.extend(lake.built(&place.models.join("lean"))?);
    Ok(said)
}

/// Checks each graph at `place` is the one TLC dumps: refused naming those that aren't.
pub(crate) fn checked(place: &Place) -> Result<(), String> {
    let tla = place.tla();
    let work = Work::new()?;
    let mut drifted = Vec::new();
    for spec in specs(&tla) {
        let committed = tla.join(format!("{spec}.dot"));
        let same = match dumped(place, &spec, &work.path.join(&spec))? {
            Some(dot) => same(&dot, &committed),
            None => !committed.exists(),
        };
        if !same {
            drifted.push(committed.display().to_string());
        }
    }
    match drifted.len() {
        0 => Ok(()),
        1 => Err(format!(
            "proptastic: {} isn't the graph TLC dumps from the spec: proptastic::models::build() \
             writes it again, to commit",
            drifted[0]
        )),
        _ => Err(format!(
            "proptastic: {} aren't the graphs TLC dumps from the spec: \
             proptastic::models::build() writes them again, to commit",
            drifted.join(", ")
        )),
    }
}

/// `couldn't write models/tla/Counter.dot: …`.
fn written(file: &Path, error: &std::io::Error) -> String {
    format!("proptastic: couldn't write {}: {error}", file.display())
}

/// Why the spec at `module` has no graph: more states than a graph worth committing.
pub(crate) fn undumped(module: &Path) -> String {
    format!(
        "proptastic: {} has more than {} states, too many for a graph worth committing, so none \
         is written: a test follows it by TLC traces",
        module.display(),
        crate::run::grouped(u64::from(followed::MOST_STATES))
    )
}

/// The specs in `tla` a stateful test follows: each `<M>.tla` with a `<M>.cfg` beside it, by
/// name, in order.
pub(crate) fn specs(tla: &Path) -> Vec<String> {
    let mut specs: Vec<String> = std::fs::read_dir(tla)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let spec = name.strip_suffix(".cfg")?.to_string();
            tla.join(format!("{spec}.tla")).is_file().then_some(spec)
        })
        .collect();
    specs.sort();
    specs
}

/// Dumps spec `spec`'s state graph into `work`: the module `Followed` adds `last` to, and the one
/// TLC dumps the graph from, then TLC with `-deadlock`, as a test follows a spec, so a state with
/// no step out is only the end of a run. The graph, `work/<spec>.dot`; none when the spec has more
/// than 10,000 states, where TLC stops.
pub(crate) fn dumped(place: &Place, spec: &str, work: &Path) -> Result<Option<PathBuf>, String> {
    let tla = place.tla();
    let Some(jar) = &place.tlc else {
        return Err(format!(
            "proptastic: set PROPTASTIC_TLC to TLC's tla2tools.jar, to check {}",
            tla.join(format!("{spec}.tla")).display()
        ));
    };
    let read = |name: String| {
        let file = tla.join(name);
        std::fs::read_to_string(&file)
            .map_err(|error| format!("proptastic: couldn't read {}: {error}", file.display()))
    };
    let written = followed::of(&read(format!("{spec}.tla"))?, &read(format!("{spec}.cfg"))?)
        .map_err(|why| {
            format!(
                "proptastic: {}.tla can't be followed: {why}",
                tla.join(spec).display()
            )
        })?;
    let graph = followed::graph(&written);
    dump(place, jar, spec, [&written, &graph], work)
}

/// Dumps spec `spec`'s state graph into `work` from `modules`, the module `Followed` wrote for
/// it and the one TLC dumps the graph from, with TLC's `jar`: the graph, `work/<spec>.dot`; none
/// when TLC stopped at the most states a graph is dumped with.
pub(crate) fn dump(
    place: &Place,
    jar: &Path,
    spec: &str,
    modules: [&Written; 2],
    work: &Path,
) -> Result<Option<PathBuf>, String> {
    let [_, graph] = modules;
    let tla = place.tla();
    let written_into = work.join("followed");
    write_modules(&written_into, &modules)?;
    let dot = work.join(format!("{spec}.dot"));
    let mut command = Command::new(&place.java);
    command
        .arg(tlc::temporary(work))
        .arg(format!("-DTLA-Library={}", absolute(&tla).display()))
        .arg("-cp")
        .arg(absolute(jar))
        .args([
            "tlc2.TLC",
            "-deadlock",
            "-workers",
            "1",
            "-fp",
            "1",
            "-metadir",
        ])
        .arg(work.join("states"))
        .args([
            "-config",
            &format!("{}.cfg", graph.name),
            "-dump",
            "dot,actionlabels",
        ])
        .arg(work.join(spec))
        .arg(&graph.name)
        .current_dir(&written_into);
    let (exit, output) = tlc::printed(command, &work.join("tlc.out"), LIMIT)?;
    if output.contains("Invariant FollowedStates is violated") {
        return Ok(None);
    }
    if exit != Some(0) || !dot.is_file() {
        let code = exit.map_or_else(|| "none".to_string(), |code| code.to_string());
        return Err(format!(
            "proptastic: TLC couldn't check {spec}.tla (exit {code}), so its graph wasn't \
             dumped:\n{}",
            output.trim()
        ));
    }
    Ok(Some(dot))
}

/// Writes each module and its config into `directory`.
fn write_modules(directory: &Path, modules: &[&Written]) -> Result<(), String> {
    std::fs::create_dir_all(directory).map_err(|error| written(directory, &error))?;
    for module in modules {
        for (extension, text) in [("tla", &module.module), ("cfg", &module.config)] {
            let file = directory.join(format!("{}.{extension}", module.name));
            std::fs::write(&file, text).map_err(|error| written(&file, &error))?;
        }
    }
    Ok(())
}

/// Whether `committed` is the graph `dumped`, its lines in any order.
pub(crate) fn same(dumped: &Path, committed: &Path) -> bool {
    let sorted = |file: &Path| {
        std::fs::read_to_string(file).ok().map(|text| {
            let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
            lines.sort();
            lines
        })
    };
    match (sorted(dumped), sorted(committed)) {
        (Some(dumped), Some(committed)) => dumped == committed,
        _ => false,
    }
}

/// Lean's Lake, where elan installs it: the places to look for it.
pub(crate) struct Lake {
    pub places: Vec<PathBuf>,
}

impl Lake {
    /// The places this process's `PATH`, `ELAN_HOME` and home say.
    fn from_env() -> Self {
        let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"));
        Self::of(
            &std::env::var_os("PATH").unwrap_or_default(),
            std::env::var_os("ELAN_HOME"),
            home,
        )
    }

    /// The places to look: each on `path`, then `elan`'s `bin`, else `home`'s `.elan/bin`.
    fn of(path: &OsStr, elan: Option<OsString>, home: Option<OsString>) -> Self {
        let mut places: Vec<PathBuf> = std::env::split_paths(path)
            .filter(|place| !place.as_os_str().is_empty())
            .collect();
        let elan = elan.filter(|elan| !elan.is_empty()).map(PathBuf::from);
        let elan = elan.or_else(|| home.map(|home| PathBuf::from(home).join(".elan")));
        places.extend(elan.map(|elan| elan.join("bin")));
        Self { places }
    }

    /// The first `lake` in its places.
    fn found(&self) -> Option<PathBuf> {
        let names = ["lake", "lake.exe"];
        self.places
            .iter()
            .flat_map(|place| names.iter().map(move |name| place.join(name)))
            .find(|lake| lake.is_file())
    }

    /// `lake build` in `project` when it's a Lake project: what it said. Without Lake, how to
    /// install it; refused when the build fails.
    pub(crate) fn built(&self, project: &Path) -> Result<Vec<String>, String> {
        let lakefile = ["lakefile.toml", "lakefile.lean"]
            .iter()
            .any(|name| project.join(name).is_file());
        if !lakefile {
            return Ok(Vec::new());
        }
        let Some(lake) = self.found() else {
            return Ok(vec![format!(
                "proptastic: Lean's lake isn't installed, so the Lean models in {} weren't built: \
                 install elan (https://lean-lang.org/install), which installs the Lean its \
                 lean-toolchain names. A property that follows one fails until it's built.",
                project.display()
            )]);
        };
        let work = Work::new()?;
        let mut command = Command::new(&lake);
        command.arg("build").current_dir(project);
        let (exit, output) = tlc::printed(command, &work.path.join("lake.out"), LIMIT)?;
        if exit != Some(0) {
            let code = exit.map_or_else(|| "none".to_string(), |code| code.to_string());
            return Err(format!(
                "proptastic: lake build failed in {} (exit {code}):\n{}",
                project.display(),
                output.trim()
            ));
        }
        Ok(output.lines().map(str::to_string).collect())
    }
}

#[cfg(test)]
mod tests;
