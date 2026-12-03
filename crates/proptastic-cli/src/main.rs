//! `proptastic`, the command: the words after it, answered by [`proptastic_cli::answer`].

use std::io::Write;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let answer = proptastic_cli::answer(&args);
    // A closed pipe, `proptastic --help | head`, isn't an error of proptastic's.
    let _ = std::io::stdout().write_all(answer.stdout.as_bytes());
    let _ = std::io::stderr().write_all(answer.stderr.as_bytes());
    ExitCode::from(answer.exit)
}
