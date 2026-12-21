//! A model the code follows (decision 33), from [`lean`] or [`command`]: a process that says, for
//! each try's values, what the code should answer, and which of its outcomes that is. It speaks
//! one JSON line per line: first `{"model": "Trading.reserve", "outcomes": [{"name": "approved",
//! "about": "…"}, …], "proved": ["reserve_keeps_within"], "version": "0.1.0"}`, then, for each
//! line of values in, an array, `{"outcome": "approved", "answer": …}` out, or `{"error": "…"}`.
//! `version` is optional: without it, a Lean model's is its Lake package's, or a hash of its
//! sources ([`version`], decision 37).

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use crate::json::{self, Json};

pub(crate) mod version;

/// A model a property follows, `.follows(model, answer)`: from [`lean`], the program Lake built,
/// or [`command`], any executable that speaks the model protocol. It runs once for the property's
/// every try, as a process of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Model {
    program: Program,
}

/// What a model runs.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Program {
    /// An executable and its arguments.
    Command {
        program: String,
        arguments: Vec<String>,
    },
    /// A Lake project's executable: the project, or where models go when it's `None`; and the
    /// model's name, which a skip says when the program can't start (decision 179).
    Lean {
        project: Option<PathBuf>,
        executable: String,
        name: String,
    },
}

/// A model in any language: an executable that speaks the model protocol, then its arguments,
/// `command(["python3", "models/desk.py"])`. It's run from the directory the tests run in, the
/// package's.
///
/// # Examples
///
/// ```
/// use proptastic::command;
///
/// let model = command(["python3", "models/desk.py"]);
/// # let _ = model;
/// ```
///
/// A model starts a process, which a doctest doesn't, so the property that follows one is an
/// integration test: [`follows_a_command.rs`] follows a model of the leap-year rule, a binary of
/// its package's, `command([env!("CARGO_BIN_EXE_leap-model")])`, and runs in CI.
///
/// [`follows_a_command.rs`]: https://github.com/proptastic/proptastic-rs/blob/main/docs/tests/follows_a_command.rs
///
/// # Panics
///
/// With no executable to run: an empty list.
#[track_caller]
pub fn command<S: Into<String>>(command: impl IntoIterator<Item = S>) -> Model {
    let mut words = command.into_iter().map(Into::into);
    let Some(program) = words.next() else {
        panic!(
            "proptastic: command(…) needs the executable to run, as command([\"python3\", \"model.py\"])"
        );
    };
    Model {
        program: Program::Command {
            program,
            arguments: words.collect(),
        },
    }
}

/// A Lean model, which Lean's Lake built (decision 36): by its name, the program Lake built in
/// `models/lean`, `lean("Trading")`, the program being the name in lower case with a hyphen where
/// a lower-case letter or a digit meets a capital, as `lake new` names one (`TradingDesk` is
/// `trading-desk`), and `PROPTASTIC_MODELS` moving the directory; or a Lake project's path and
/// the executable in it, `lean(("models/lean", "banking"))`. A property following a model that
/// isn't built, or whose Lean isn't installed, is skipped, saying so and how to build it; with
/// `CI` set, or `PROPTASTIC_MODEL_UNAVAILABLE_SKIP=off`, it fails, naming how to build it
/// (decision 179).
///
/// # Examples
///
/// ```
/// use proptastic::lean;
///
/// let by_name = lean("TradingDesk");
/// let by_path = lean(("models/lean", "trading-desk"));
/// # let _ = (by_name, by_path);
/// ```
///
/// A model starts a process, which a doctest doesn't, so the property that follows one is an
/// integration test: [`follows_a_lean_model.rs`] follows `lean("Counter")`, which Lake built, and
/// runs in CI, where Lean is installed.
///
/// [`follows_a_lean_model.rs`]: https://github.com/proptastic/proptastic-rs/blob/main/docs/tests/follows_a_lean_model.rs
pub fn lean(model: impl LeanModel) -> Model {
    model.model()
}

/// What [`lean`] takes: a model's name, `"Trading"`, or a Lake project's path and its executable,
/// `("models/lean", "banking")`.
pub trait LeanModel {
    #[doc(hidden)]
    fn model(self) -> Model;
}

impl LeanModel for &str {
    fn model(self) -> Model {
        Model {
            program: Program::Lean {
                project: None,
                executable: executable_for(self),
                name: self.to_string(),
            },
        }
    }
}

impl LeanModel for String {
    fn model(self) -> Model {
        self.as_str().model()
    }
}

impl<P: Into<PathBuf>, E: Into<String>> LeanModel for (P, E) {
    fn model(self) -> Model {
        let executable: String = self.1.into();
        Model {
            program: Program::Lean {
                project: Some(self.0.into()),
                name: executable.clone(),
                executable,
            },
        }
    }
}

/// The program Lake builds for a model: `Trading` is `trading`, `TradingDesk` `trading-desk`, as
/// `lake new` names an executable.
pub(crate) fn executable_for(name: &str) -> String {
    let mut out = String::new();
    let mut before: Option<char> = None;
    for c in name.chars() {
        let meets = before.is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
        if meets && c.is_ascii_uppercase() {
            out.push('-');
        }
        out.push(c.to_ascii_lowercase());
        before = Some(c);
    }
    out
}

/// One of a model's outcomes, as its first line names it, and what it means, if it says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Outcome {
    pub name: String,
    pub about: Option<String>,
}

/// A model's answer to one try: which of its outcomes it is, and what the code should answer.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Answer {
    pub outcome: String,
    pub answer: Json,
}

/// What a model's first line says: its name, outcomes, what it proved, and its version, if it
/// gives one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Hello {
    pub name: String,
    pub outcomes: Vec<Outcome>,
    pub proved: Vec<String>,
    pub version: Option<String>,
}

/// A model, started: once for a property's every try. Its kind, `Lean` or `command`, its first
/// line and version, and the lines to and from it.
pub(crate) struct Running {
    pub kind: &'static str,
    pub hello: Hello,
    /// Its version: the one its first line gives, else a Lean model's Lake package's or its
    /// sources' hash; none for a command model that gives none.
    pub version: Option<String>,
    to: Box<dyn Write>,
    from: Box<dyn BufRead>,
    child: Option<Child>,
}

impl Model {
    /// The model started, from the directory the tests run in, `models` being where a model named
    /// without a path is: its first line read. Or why it couldn't be, ending in how to build it.
    pub(crate) fn start(&self, models: &Path) -> Result<Running, Unstarted> {
        match &self.program {
            Program::Command { program, arguments } => {
                let child = spawned(program, arguments).map_err(|error| {
                    Unstarted::Failed(couldnt_start(program, arguments, &error, ""))
                })?;
                Ok(Running::over("command", child, None)?)
            }
            Program::Lean {
                project,
                executable,
                name,
            } => {
                let project = project.clone().unwrap_or_else(|| models.join("lean"));
                let program = project.join(".lake/build/bin").join(executable);
                let program = program.display().to_string();
                let child = spawned(&program, &[]).map_err(|error| {
                    let how = format!("run `lake build` in {}", project.display());
                    let said = couldnt_start(&program, &[], &error, &format!(": {how}"));
                    Unstarted::Unavailable(Unavailable {
                        name: name.clone(),
                        program: program.clone(),
                        how,
                        said,
                    })
                })?;
                Ok(Running::over("Lean", child, Some(&project))?)
            }
        }
    }
}

/// Why a model didn't start: a Lean model whose program can't, which a property may skip
/// (decision 179), or what went wrong, as the failure says it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Unstarted {
    Unavailable(Unavailable),
    Failed(String),
}

impl Unstarted {
    /// What the property fails with when it isn't skipped.
    pub(crate) fn said(self) -> String {
        match self {
            Self::Unavailable(unavailable) => unavailable.said,
            Self::Failed(said) => said,
        }
    }
}

impl From<String> for Unstarted {
    fn from(said: String) -> Self {
        Self::Failed(said)
    }
}

/// A Lean model whose program can't start, as Lean isn't installed or `lake build` hasn't run: its
/// name, its program, how to build it, and what a failure says of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Unavailable {
    name: String,
    program: String,
    how: String,
    said: String,
}

impl Unavailable {
    /// The line a property in `test` says as it's skipped, naming the model, its program and how
    /// to build it (decision 179).
    pub(crate) fn line(&self, test: &str) -> String {
        format!(
            "proptastic: {test} skipped: couldn't start the Lean model {}, {}: {}, or set \
             PROPTASTIC_MODEL_UNAVAILABLE_SKIP=off to fail instead",
            self.name, self.program, self.how
        )
    }
}

/// `program` run with `arguments` and its input and output piped.
fn spawned(program: &str, arguments: &[String]) -> std::io::Result<Child> {
    Command::new(program)
        .args(arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
}

/// What a failure says of `program`, run with `arguments`, that couldn't start with `error`, `how`
/// saying how to build it.
fn couldnt_start(program: &str, arguments: &[String], error: &std::io::Error, how: &str) -> String {
    let words: Vec<&str> = std::iter::once(program)
        .chain(arguments.iter().map(String::as_str))
        .collect();
    format!(
        "proptastic: couldn't start the model {} ({error}){how}",
        words.join(" ")
    )
}

impl Running {
    /// The model `child` runs, of `kind`, its first line read; a Lean model's version, when it
    /// gives none, read from its Lake project, `built`.
    fn over(kind: &'static str, mut child: Child, built: Option<&Path>) -> Result<Self, String> {
        let piped = child.stdin.take().zip(child.stdout.take());
        let (to, from) = piped.ok_or("proptastic: the model's input and output weren't piped")?;
        let mut running = Self::talking(kind, Box::new(to), Box::new(BufReader::new(from)))?;
        running.child = Some(child);
        if running.version.is_none() {
            running.version = built.and_then(version::lake);
        }
        Ok(running)
    }

    /// A model of `kind` that's read `from` and written `to`, its first line read.
    pub(crate) fn talking(
        kind: &'static str,
        to: Box<dyn Write>,
        mut from: Box<dyn BufRead>,
    ) -> Result<Self, String> {
        let line = next_line(&mut *from, "")?;
        let hello = hello(&line).map_err(|why| format!("proptastic: {why}"))?;
        Ok(Self {
            kind,
            version: hello.version.clone(),
            hello,
            to,
            from,
            child: None,
        })
    }

    /// `model Trading.reserve 0.1.0`: the model, and its version when it has one (decision 37).
    pub(crate) fn named(&self) -> String {
        match &self.version {
            Some(version) => format!("model {} {version}", self.hello.name),
            None => format!("model {}", self.hello.name),
        }
    }

    /// The model's answer for `values`, a try's draws in an array, or what went wrong: the model
    /// said an error, stopped, or said something that isn't an answer.
    pub(crate) fn ask(&mut self, values: &Json) -> Result<Answer, String> {
        let name = &self.hello.name;
        let sent = writeln!(self.to, "{}", values.line()).and_then(|()| self.to.flush());
        if let Err(error) = sent {
            return Err(format!("the model {name} stopped ({error})"));
        }
        let line = next_line(&mut *self.from, name)?;
        let answer = object(&line, "an answer")?;
        if let Some(error) = answer.get("error") {
            return Err(format!("the model {name} said: {}", error.text()));
        }
        Ok(Answer {
            outcome: answer.get("outcome").map_or_else(String::new, Json::text),
            answer: answer.get("answer").cloned().unwrap_or(Json::Null),
        })
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        if let Some(child) = &mut self.child {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// The next line the model wrote, or that it stopped without one.
fn next_line(from: &mut dyn BufRead, name: &str) -> Result<String, String> {
    let mut line = String::new();
    let read = from.read_line(&mut line);
    let the_model = if name.is_empty() {
        "the model".to_string()
    } else {
        format!("the model {name}")
    };
    match read {
        Ok(0) => Err(format!("{the_model} stopped without a word")),
        Ok(_) => Ok(line.trim_end_matches(['\n', '\r']).to_string()),
        Err(error) => Err(format!("{the_model} couldn't be read ({error})")),
    }
}

/// `line` read as a JSON object, or that it isn't one, `what` saying which line it was.
fn object(line: &str, what: &str) -> Result<Json, String> {
    match json::read(line) {
        Ok(object @ Json::Object(_)) => Ok(object),
        _ => Err(format!("the model's {what} isn't a JSON object: {line}")),
    }
}

/// What a model's first line says, or why it can't be read.
pub(crate) fn hello(line: &str) -> Result<Hello, String> {
    let hello = object(line, "first line, naming the model and its outcomes,")?;
    let outcomes = hello.get("outcomes").map_or(&[][..], Json::items);
    let proved = hello.get("proved").map_or(&[][..], Json::items);
    Ok(Hello {
        name: hello
            .get("model")
            .map_or_else(|| "null".to_string(), Json::text),
        outcomes: outcomes
            .iter()
            .map(|outcome| Outcome {
                name: outcome.get("name").map_or_else(String::new, Json::text),
                about: outcome
                    .get("about")
                    .filter(|about| **about != Json::Null)
                    .map(Json::text),
            })
            .collect(),
        proved: proved.iter().map(Json::text).collect(),
        version: hello
            .get("version")
            .filter(|version| **version != Json::Null)
            .map(Json::text),
    })
}

#[cfg(test)]
mod tests;
