//! Stand-in programs for the tests: a `gradlew` or `mvn` that answers as the real one would.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

/// Writes `text` to `file` as an executable script, by way of `sh`, so this process never holds
/// the file open for writing.
///
/// A test thread that writes a script itself has the file open while another thread forks to run
/// a program. The child holds a copy of the write descriptor until it execs, and exec'ing the
/// script in that window fails with "Text file busy". Closing the file first, or renaming it into
/// place, doesn't help, as the copy is of the same file. Written by a child of its own, the file
/// is never open in this process, so no fork can take it.
pub(crate) fn script(file: &Path, text: &str) {
    let mut writer = Command::new("sh")
        .args(["-c", "cat > \"$1\" && chmod 755 \"$1\"", "sh"])
        .arg(file)
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = writer.stdin.take().unwrap();
    input.write_all(text.as_bytes()).unwrap();
    drop(input);
    assert!(writer.wait().unwrap().success(), "couldn't write {file:?}");
}

#[test]
fn a_script_runs_as_soon_as_it_is_written() {
    let file = std::env::temp_dir().join(format!("proptastic-script-{}", std::process::id()));
    script(&file, "#!/bin/sh\necho ran\n");
    let output = Command::new(&file).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&output.stdout), "ran\n");
    std::fs::remove_file(file).ok();
}
