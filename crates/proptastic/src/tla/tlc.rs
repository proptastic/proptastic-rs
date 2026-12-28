//! TLC run once, as a process of its own (the `tlc` binding, E18): `java -cp <PROPTASTIC_TLC>
//! tlc2.TLC`, `java` from `JAVA_HOME`, else the `PATH`, on modules proptastic wrote into a
//! directory of their own that extend a spec in `library`. One worker, so the same modules print
//! the same, and the directory is deleted after.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// The modules to write, by name, each one's text, and the config of the one checked, `module`.
pub(crate) struct Job {
    pub module: String,
    pub modules: Vec<(String, String)>,
    pub config: String,
}

/// The `java` that runs TLC: `JAVA_HOME`'s, else the one on the `PATH`.
pub(crate) fn java(home: Option<&str>) -> PathBuf {
    match home.filter(|home| !home.trim().is_empty()) {
        Some(home) => Path::new(home).join("bin").join("java"),
        None => PathBuf::from("java"),
    }
}

/// What TLC printed checking `job`, run by `java` with the jar `tlc`, finding the spec in `library`: refused
/// when it couldn't start, or printed nothing in `limit`.
pub(crate) fn run(
    java: &Path,
    tlc: &Path,
    library: &Path,
    job: &Job,
    limit: Duration,
) -> Result<String, String> {
    let work = Work::new()?;
    for (name, text) in &job.modules {
        work.write(&format!("{name}.tla"), text)?;
    }
    work.write(&format!("{}.cfg", job.module), &job.config)?;
    let mut command = Command::new(java);
    command
        .arg("-XX:+UseParallelGC")
        .arg(temporary(&work.path))
        .arg(format!("-DTLA-Library={}", absolute(library).display()))
        .arg("-cp")
        .arg(tlc)
        .args(["tlc2.TLC", "-deadlock", "-workers", "1", "-metadir"])
        .arg(work.path.join("states"))
        .args(["-config", &format!("{}.cfg", job.module), &job.module])
        .current_dir(&work.path);
    printed(command, &work.path.join("tlc.out"), limit).map(|(_, output)| output)
}

/// How `command` exited, its code when it has one, and what it printed, its output and errors both,
/// into `out`, once it ended; refused when it couldn't start or ran past `limit`.
pub(crate) fn printed(
    mut command: Command,
    out: &Path,
    limit: Duration,
) -> Result<(Option<i32>, String), String> {
    let file = std::fs::File::create(out).map_err(|error| error.to_string())?;
    let errors = file.try_clone().map_err(|error| error.to_string())?;
    let mut child = command
        .stdin(Stdio::null())
        .stdout(file)
        .stderr(errors)
        .spawn()
        .map_err(|error| {
            format!(
                "couldn't start {}: {error}",
                command.get_program().to_string_lossy()
            )
        })?;
    let started = Instant::now();
    loop {
        if let Some(status) = child.try_wait().map_err(|error| error.to_string())? {
            let output = std::fs::read_to_string(out).map_err(|error| error.to_string())?;
            return Ok((status.code(), output));
        }
        if started.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("nothing in {}s", limit.as_secs()));
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The JVM's temporary directory, `directory`: TLC copies each standard module it reads from its
/// jar, `TLC.tla` and the rest, into the temporary directory under the module's own name, so two
/// runs sharing `/tmp` can each read a module the other is writing, cut off.
pub(crate) fn temporary(directory: &Path) -> String {
    format!("-Djava.io.tmpdir={}", absolute(directory).display())
}

/// `path` from the root, as TLC, run in a directory of its own, needs it.
pub(crate) fn absolute(path: &Path) -> PathBuf {
    std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf())
}

/// TLC's first word on what went wrong, or `otherwise`: for a module that doesn't parse, the
/// first error the parser gave.
pub(crate) fn error(output: &str, otherwise: &str) -> String {
    if let Some(at) = output.find("*** Errors:") {
        let said: Vec<&str> = output[at..]
            .lines()
            .skip(1)
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .take(2)
            .collect();
        return said.join(": ");
    }
    output
        .lines()
        .map(str::trim)
        .find(|line| {
            line.starts_with("Error")
                || line.starts_with("Unknown")
                || line.starts_with("Attempted")
        })
        .unwrap_or(otherwise)
        .to_string()
}

/// A directory of its own for one job, deleted when it's dropped.
pub(crate) struct Work {
    pub path: PathBuf,
}

impl Work {
    /// A new directory under the system's temporary one, this person's alone: on a shared machine
    /// that one is everyone's, and what's written here is run.
    pub(crate) fn new() -> Result<Self, String> {
        Self::under(&std::env::temp_dir())
    }

    /// The same, under `temp`.
    fn under(temp: &Path) -> Result<Self, String> {
        static MADE: AtomicU64 = AtomicU64::new(0);
        let made = MADE.fetch_add(1, Ordering::Relaxed);
        // The time too, so a directory a process of the same id left behind isn't this one.
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let name = format!("proptastic-tlc-{}-{made}-{now}", std::process::id());
        let path = temp.join(name);
        created(&path).map_err(|error| format!("couldn't make {}: {error}", path.display()))?;
        Ok(Self { path })
    }

    /// Writes `text` to the file `name` in it.
    pub(crate) fn write(&self, name: &str, text: &str) -> Result<(), String> {
        let file = self.path.join(name);
        std::fs::write(&file, text)
            .map_err(|error| format!("couldn't write {}: {error}", file.display()))
    }
}

/// Makes the directory `path`, readable and writable by this person alone, and fails when anything
/// is there already.
fn created(path: &Path) -> std::io::Result<()> {
    #[cfg_attr(not(unix), expect(unused_mut, reason = "only Unix has a mode to set"))]
    let mut builder = std::fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(path)
}

impl Drop for Work {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

#[cfg(test)]
pub(crate) mod tests;

/// TLC for the tests: `PROPTASTIC_TEST_TLC`, the path to its `tla2tools.jar`. Unset, a test that
/// needs it skips, as the everyday task may; CI sets it, so there they run, and one that's set
/// but isn't there fails.
#[cfg(test)]
pub(crate) fn for_tests() -> Option<PathBuf> {
    let jar = std::env::var_os("PROPTASTIC_TEST_TLC").filter(|jar| !jar.is_empty())?;
    let jar = PathBuf::from(jar);
    assert!(
        jar.is_file(),
        "PROPTASTIC_TEST_TLC is {}, which isn't there",
        jar.display()
    );
    Some(jar)
}
