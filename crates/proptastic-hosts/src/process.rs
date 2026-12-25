//! A host's command, run: with the settings as variables, its output shown as it comes or kept,
//! and how it exited.
//!
//! Shown, the build's output goes to stderr as the build writes it, so stdout holds only
//! proptastic's summary, and Gradle's console stays live on a terminal. Kept, for a tool or an
//! agent reading proptastic's own lines, it's read and only its last lines are held, for an error
//! to quote. Ctrl-C reaches the build as it reaches proptastic, from the terminal.

use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use crate::Invocation;

/// The lines of a kept output an error quotes: the last of them, a compiler's errors kept
/// before any other line, so a build's error isn't lost under its warnings.
pub const TAIL: usize = 20;

/// Whether `line` is a compiler's error, as MSBuild writes one: `File.cs(3,1): error CS0103: …`.
pub fn is_error(line: &str) -> bool {
    line.contains(": error ")
}

/// `line` added to `held`, the last [`TAIL`] lines: once it's full, the oldest that's no error
/// goes, else the oldest.
fn keep(held: &mut VecDeque<String>, line: String) {
    if held.len() == TAIL {
        let oldest = held.iter().position(|kept| !is_error(kept)).unwrap_or(0);
        held.remove(oldest);
    }
    held.push_back(line);
}

/// What becomes of the build's output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Output {
    /// Written to stderr as it comes.
    Shown,
    /// Read, its last [`TAIL`] lines held.
    Kept,
}

/// A variable a host run sets, or takes away.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Variable {
    /// The variable, by its name, set to the value.
    Set(String, String),
    /// The variable, by its name, taken out of the run's environment.
    Removed(String),
}

/// How the build ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ran {
    /// Its exit status; `None` when a signal stopped it.
    pub exit: Option<i32>,
    /// The last lines of its output, when it was kept.
    pub tail: Vec<String>,
}

impl Ran {
    /// Whether the build passed.
    pub fn passed(&self) -> bool {
        self.exit == Some(0)
    }
}

/// Runs `invocation` with `variables` on top of this process's own, its output as `output` says.
/// An error is the program's, which couldn't be started.
pub fn run(
    invocation: &Invocation,
    variables: &[Variable],
    output: Output,
) -> std::io::Result<Ran> {
    let mut command = command(invocation, variables)?;
    match output {
        Output::Shown => {
            let status = command
                .stdout(Stdio::from(std::io::stderr()))
                .stderr(Stdio::inherit())
                .status()?;
            Ok(Ran {
                exit: status.code(),
                tail: Vec::new(),
            })
        }
        Output::Kept => kept(&mut command),
    }
}

/// Runs `invocation` as [`run`] does, but with its stdout read whole and returned, as it's for
/// proptastic to read, as cargo's JSON is: only its stderr is shown or kept as `output` says.
pub fn read(
    invocation: &Invocation,
    variables: &[Variable],
    output: Output,
) -> std::io::Result<(Ran, String)> {
    let errors = match output {
        Output::Shown => Stdio::inherit(),
        Output::Kept => Stdio::piped(),
    };
    let said = command(invocation, variables)?
        .stdout(Stdio::piped())
        .stderr(errors)
        .output()?;
    let errors = String::from_utf8_lossy(&said.stderr);
    let mut tail = VecDeque::with_capacity(TAIL);
    for line in errors.lines() {
        keep(&mut tail, line.to_string());
    }
    let ran = Ran {
        exit: said.status.code(),
        tail: tail.into_iter().collect(),
    };
    Ok((ran, String::from_utf8_lossy(&said.stdout).into_owned()))
}

/// `invocation` as a command, with `variables` on top of this process's own and no input: for
/// xcodebuild, each `PROPTASTIC_*` written as it hands it to a test, `TEST_RUNNER_PROPTASTIC_*`.
fn command(invocation: &Invocation, variables: &[Variable]) -> std::io::Result<Command> {
    let Some((program, rest)) = invocation.program.split_first() else {
        return Err(std::io::Error::other("no program to run"));
    };
    let mut command = Command::new(program);
    command
        .args(rest)
        .args(&invocation.args)
        .current_dir(&invocation.dir)
        .stdin(Stdio::null());
    let runner;
    let variables = if invocation.elsewhere == crate::xcode::IN {
        let inherited: Vec<(String, String)> = std::env::vars_os()
            .filter_map(|(name, value)| name.into_string().ok().zip(value.into_string().ok()))
            .collect();
        runner = crate::xcode::for_runner(variables, &inherited);
        &runner[..]
    } else {
        variables
    };
    for variable in variables {
        match variable {
            Variable::Set(name, value) => command.env(name, value),
            Variable::Removed(name) => command.env_remove(name),
        };
    }
    Ok(command)
}

/// Runs `command` with its output read from both streams at once, so neither fills and stops it,
/// and its last lines held.
fn kept(command: &mut Command) -> std::io::Result<Ran> {
    Ok(Running::spawned(command)?.finish())
}

/// Starts `invocation` with `variables` on top of this process's own, its output kept as [`run`]
/// keeps it, for a caller that watches it as it runs and may stop it: fuzz, which gives a test
/// binary its share of a round.
pub fn start(invocation: &Invocation, variables: &[Variable]) -> std::io::Result<Running> {
    Running::spawned(&mut command(invocation, variables)?)
}

/// A host's command, started, its output read as it comes and its last lines held.
pub struct Running {
    child: Child,
    tail: Arc<Mutex<VecDeque<String>>>,
    readers: Vec<JoinHandle<()>>,
    stopped: bool,
}

impl Running {
    /// `command`, started, with a reader on each of its streams.
    fn spawned(command: &mut Command) -> std::io::Result<Running> {
        let mut child = command
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let tail = Arc::new(Mutex::new(VecDeque::with_capacity(TAIL)));
        let streams = [
            child
                .stdout
                .take()
                .map(|out| Box::new(out) as Box<dyn Read + Send>),
            child
                .stderr
                .take()
                .map(|err| Box::new(err) as Box<dyn Read + Send>),
        ];
        let readers = streams
            .into_iter()
            .flatten()
            .map(|stream| {
                let tail = Arc::clone(&tail);
                std::thread::spawn(move || hold(stream, &tail))
            })
            .collect();
        Ok(Running {
            child,
            tail,
            readers,
            stopped: false,
        })
    }

    /// Whether it has exited.
    pub fn ended(&mut self) -> bool {
        !matches!(self.child.try_wait(), Ok(None))
    }

    /// Kills it, before its time.
    pub fn stop(&mut self) {
        let _ = self.child.kill();
        self.stopped = true;
    }

    /// How it ended, once it has: after its output's end, unless it was stopped, when a process
    /// it started may hold its output open, and the lines it said by then are all there are. An
    /// exit that can't be waited for is said as a signal's, with none.
    pub fn finish(mut self) -> Ran {
        let status = self.child.wait().ok();
        if !self.stopped {
            for reader in self.readers {
                let _ = reader.join();
            }
        }
        Ran {
            exit: status.and_then(|status| status.code()),
            tail: held(&self.tail),
        }
    }
}

/// The lines `tail` holds, in order.
fn held(tail: &Mutex<VecDeque<String>>) -> Vec<String> {
    tail.lock()
        .map(|held| held.iter().cloned().collect())
        .unwrap_or_default()
}

/// Reads `stream` to its end, keeping its last [`TAIL`] lines in `tail`, errors first.
fn hold(stream: Box<dyn Read + Send>, tail: &Mutex<VecDeque<String>>) {
    for line in BufReader::new(stream).lines().map_while(Result::ok) {
        if let Ok(mut held) = tail.lock() {
            keep(&mut held, line);
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn sh(script: &str) -> Invocation {
        Invocation {
            program: vec!["sh".into(), "-c".into(), script.into()],
            args: vec![],
            dir: PathBuf::from("."),
            elsewhere: "-p",
        }
    }

    /// The tests that start a process or wait on the clock: the end-to-end tier.
    mod e2e;
}
