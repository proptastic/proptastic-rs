//! `proptastic`, the command: the words after it, answered by [`proptastic_cli::answer`].

use std::io::Write;
use std::process::ExitCode;

use proptastic_cli::fuzz::armed;
use proptastic_cli::{Environment, failure};

fn main() -> ExitCode {
    // `fuzz` builds a Rust project's test binaries with proptastic as cargo's wrapper of rustc.
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    armed::wrapping(std::env::var_os(armed::WRAPPING), &args).map_or_else(answered, ExitCode::from)
}

/// The command's answer, written.
fn answered() -> ExitCode {
    // A panic is proptastic's bug, not the person's: said as one, with where to report it, exit 4.
    std::panic::set_hook(Box::new(|panic| {
        let bug = failure::internal(panic);
        let _ = std::io::stderr().write_all(bug.rendered().as_bytes());
        std::process::exit(i32::from(bug.code.exit()));
    }));
    let args: Vec<String> = std::env::args().skip(1).collect();
    let answer = proptastic_cli::answer(&args, &Environment::of_process());
    // A closed pipe, `proptastic --help | head`, isn't an error of proptastic's.
    let _ = std::io::stdout().write_all(answer.stdout.as_bytes());
    let _ = std::io::stderr().write_all(answer.stderr.as_bytes());
    ExitCode::from(answer.exit)
}
