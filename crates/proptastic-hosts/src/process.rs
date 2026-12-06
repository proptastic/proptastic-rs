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

/// The lines of a kept output an error quotes: the last of them.
pub const TAIL: usize = 20;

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
    Set(String, String),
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
    let lines: Vec<&str> = errors.lines().collect();
    let ran = Ran {
        exit: said.status.code(),
        tail: lines[lines.len().saturating_sub(TAIL)..]
            .iter()
            .map(|line| (*line).to_string())
            .collect(),
    };
    Ok((ran, String::from_utf8_lossy(&said.stdout).into_owned()))
}

/// `invocation` as a command, with `variables` on top of this process's own and no input.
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

/// Reads `stream` to its end, keeping its last [`TAIL`] lines in `tail`.
fn hold(stream: Box<dyn Read + Send>, tail: &Mutex<VecDeque<String>>) {
    for line in BufReader::new(stream).lines().map_while(Result::ok) {
        if let Ok(mut held) = tail.lock() {
            if held.len() == TAIL {
                held.pop_front();
            }
            held.push_back(line);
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

    #[test]
    fn a_kept_output_holds_its_last_lines_from_both_streams() {
        let ran = run(
            // The streams are read at once, so the line on stderr comes after a pause, once
            // stdout's are read: the tail is in the order the lines were read.
            &sh(
                "i=0; while [ $i -lt 30 ]; do echo out $i; i=$((i+1)); done; sleep 1; \
                 echo err >&2; exit 3",
            ),
            &[],
            Output::Kept,
        )
        .unwrap();
        assert_eq!(ran.exit, Some(3));
        assert!(!ran.passed());
        assert_eq!(ran.tail.len(), TAIL);
        assert!(ran.tail.contains(&"err".to_string()));
        assert!(ran.tail.contains(&"out 29".to_string()));
        assert!(!ran.tail.contains(&"out 0".to_string()));
    }

    #[test]
    fn the_tail_is_read_to_the_end_of_the_output() {
        // A process the build starts in the background can write after the build has exited:
        // the output ends when the last writer closes it, and the tail waits for that.
        let ran = run(&sh("(sleep 1; echo last) & exit 0"), &[], Output::Kept).unwrap();
        assert!(ran.passed());
        assert_eq!(ran.tail, vec!["last".to_string()]);
    }

    #[test]
    fn the_variables_are_set_and_taken_away() {
        let variables = [
            Variable::Set("PROPTASTIC_COMMANDS".into(), "proptastic".into()),
            Variable::Removed("HOME".into()),
        ];
        let ran = run(
            &sh("echo \"$PROPTASTIC_COMMANDS:${HOME:-none}\""),
            &variables,
            Output::Kept,
        )
        .unwrap();
        assert!(ran.passed());
        assert_eq!(ran.tail, vec!["proptastic:none".to_string()]);
    }

    #[test]
    fn a_shown_output_ends_with_the_exit_and_no_lines_held() {
        let ran = run(&sh("exit 0"), &[], Output::Shown).unwrap();
        assert_eq!(
            ran,
            Ran {
                exit: Some(0),
                tail: vec![]
            }
        );
    }

    #[test]
    fn a_read_output_is_returned_whole_beside_its_errors_tail() {
        let (ran, said) = read(
            &sh("echo '{\"a\":1}'; echo compiling >&2; echo '{\"b\":2}'; exit 4"),
            &[Variable::Set("SAID".into(), "x".into())],
            Output::Kept,
        )
        .unwrap();
        assert_eq!(said, "{\"a\":1}\n{\"b\":2}\n");
        assert_eq!(ran.exit, Some(4));
        assert_eq!(ran.tail, vec!["compiling".to_string()]);
        let (ran, said) = read(&sh("echo \"$SAID\" >&2; echo out"), &[], Output::Shown).unwrap();
        assert_eq!(
            (ran.exit, ran.tail, said.as_str()),
            (Some(0), vec![], "out\n")
        );
        let none = Invocation {
            program: vec![],
            args: vec![],
            dir: PathBuf::from("."),
            elsewhere: "-p",
        };
        assert!(read(&none, &[], Output::Kept).is_err());
        let missing = Invocation {
            program: vec!["/no/such/cargo".into()],
            ..none
        };
        assert!(read(&missing, &[], Output::Kept).is_err());
    }

    #[test]
    fn a_read_errors_tail_is_its_last_lines_once_the_last_writer_is_done() {
        // stdout closes at once, and the program exits, but a process it started writes to stderr
        // a second later: the tail waits for it, and holds the last lines.
        let (ran, said) = read(
            &sh(
                "exec 1>&-; (i=0; while [ $i -lt 25 ]; do echo e$i >&2; i=$((i+1)); done; \
                 sleep 1; echo late >&2) & exit 0",
            ),
            &[],
            Output::Kept,
        )
        .unwrap();
        let mut last: Vec<String> = (6..25).map(|i| format!("e{i}")).collect();
        last.push("late".to_string());
        assert_eq!((said.as_str(), ran.tail), ("", last));
    }

    #[test]
    fn a_started_command_ends_as_it_exits_with_its_last_lines() {
        let mut running = start(&sh("echo said; exit 2"), &[]).unwrap();
        let began = std::time::Instant::now();
        while !running.ended() {
            assert!(began.elapsed().as_secs() < 30, "it never ended");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let ran = running.finish();
        assert_eq!((ran.exit, ran.tail), (Some(2), vec!["said".to_string()]));
        assert!(start(&sh(""), &[Variable::Removed("HOME".into())]).is_ok());
        let none = Invocation {
            program: vec![],
            ..sh("")
        };
        assert!(start(&none, &[]).is_err());
        let missing = Invocation {
            program: vec!["/no/such/cargo".into()],
            ..sh("")
        };
        assert!(start(&missing, &[]).is_err());
        assert!(run(&missing, &[], Output::Kept).is_err());
    }

    #[test]
    fn a_started_command_stopped_ends_at_once_though_its_child_holds_its_output() {
        let began = std::time::Instant::now();
        let mut running = start(&sh("sleep 30 & echo waiting; wait"), &[]).unwrap();
        // Long enough for the shell to start `sleep`, which holds the output open.
        std::thread::sleep(std::time::Duration::from_millis(500));
        assert!(!running.ended());
        running.stop();
        let ran = running.finish();
        assert_eq!(ran.exit, None);
        assert!(began.elapsed().as_secs() < 20, "{:?}", began.elapsed());
    }

    #[test]
    fn a_program_that_isnt_there_is_an_error() {
        let missing = Invocation {
            program: vec!["/no/such/gradlew".into()],
            args: vec![],
            dir: PathBuf::from("."),
            elsewhere: "-p",
        };
        assert!(run(&missing, &[], Output::Shown).is_err());
        let none = Invocation {
            program: vec![],
            args: vec![],
            dir: PathBuf::from("."),
            elsewhere: "-p",
        };
        assert!(run(&none, &[], Output::Kept).is_err());
    }
}
