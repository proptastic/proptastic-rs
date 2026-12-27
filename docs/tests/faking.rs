//! The guide on testing a fake: a fake disk and a real one, given the same calls, and the call
//! they answer differently.

mod support;

use std::collections::BTreeMap;
use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::{self, Write as _};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use proptastic::{Steps, elements, for_all, steps};
use support::Failing;

// snippet: faking-disk
/// What the watchlist needs of a disk.
trait Disk {
    fn create(&mut self, file: &str) -> io::Result<()>;
    fn append(&mut self, file: &str, line: &str) -> io::Result<()>;
    fn rename(&mut self, from: &str, to: &str) -> io::Result<()>;
    fn lines(&self, file: &str) -> Vec<String>;
}
// end snippet

// snippet: faking-fake
/// A disk in memory, for fast tests.
#[derive(Debug, Default)]
struct FakeDisk {
    files: BTreeMap<String, Vec<String>>,
}

impl Disk for FakeDisk {
    fn create(&mut self, file: &str) -> io::Result<()> {
        self.files.insert(file.into(), Vec::new());
        Ok(())
    }

    fn append(&mut self, file: &str, line: &str) -> io::Result<()> {
        let lines = self.files.entry(file.into()).or_default();
        lines.push(line.into());
        Ok(())
    }

    fn rename(&mut self, from: &str, to: &str) -> io::Result<()> {
        let lines = self.files.remove(from).unwrap_or_default();
        self.files.insert(to.into(), lines);
        Ok(())
    }

    fn lines(&self, file: &str) -> Vec<String> {
        self.files.get(file).cloned().unwrap_or_default()
    }
}
// end snippet

// snippet: faking-real
/// A folder on the real disk.
struct RealDisk {
    folder: PathBuf,
}

impl Disk for RealDisk {
    fn create(&mut self, file: &str) -> io::Result<()> {
        fs::write(self.folder.join(file), "")
    }

    fn append(&mut self, file: &str, line: &str) -> io::Result<()> {
        let path = self.folder.join(file);
        let mut end = OpenOptions::new().create(true).append(true).open(path)?;
        writeln!(end, "{line}")
    }

    fn rename(&mut self, from: &str, to: &str) -> io::Result<()> {
        fs::rename(self.folder.join(from), self.folder.join(to))
    }

    fn lines(&self, file: &str) -> Vec<String> {
        let text = fs::read_to_string(self.folder.join(file));
        text.unwrap_or_default().lines().map(String::from).collect()
    }
}
// end snippet

impl fmt::Debug for RealDisk {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a folder")
    }
}

impl RealDisk {
    /// A disk in a folder of its own, gone with the disk.
    fn new() -> Self {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let count = COUNT.fetch_add(1, Ordering::Relaxed);
        let folder = std::env::temp_dir().join(format!("faking-{}-{count}", std::process::id()));
        fs::create_dir_all(&folder).expect("a folder for the disk");
        Self { folder }
    }
}

impl Drop for RealDisk {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

// snippet: faking-both
const FILES: [&str; 2] = ["watchlist", "watchlist.new"];

/// A real disk and a fake one, given the same calls.
#[derive(Debug)]
struct Both<F> {
    real: RealDisk,
    fake: F,
}

impl<F: Disk> Both<F> {
    /// Makes the call on each, and checks a caller couldn't tell them apart.
    fn check(&mut self, call: impl Fn(&mut dyn Disk) -> io::Result<()>) {
        let said = |answer: io::Result<()>| match answer {
            Ok(()) => "worked",
            Err(_) => "refused",
        };
        let real = said(call(&mut self.real));
        let fake = said(call(&mut self.fake));
        assert_eq!(fake, real);
        for file in FILES {
            assert_eq!(self.fake.lines(file), self.real.lines(file), "{file}");
        }
    }
}
// end snippet

// snippet: faking-steps
/// The calls to make on both disks.
fn calls<F: Disk + 'static>(disks: Steps<Both<F>>) -> Steps<Both<F>> {
    let files = || elements(FILES);
    let symbols = elements(["AAPL", "MSFT", "NVDA"]);
    disks
        .step("create", files(), |both: &mut Both<F>, file| {
            both.check(|disk| disk.create(file));
        })
        .step("append", (files(), symbols), |both, (file, symbol)| {
            both.check(|disk| disk.append(file, symbol));
        })
        .step("rename", (files(), files()), |both, (from, to)| {
            both.check(|disk| disk.rename(from, to));
        })
}
// end snippet

#[ignore = "fails on purpose: its page shows the failure"]
// snippet: faking-property
#[test]
fn the_fake_does_what_the_real_disk_does() {
    let disks = steps(|| Both {
        real: RealDisk::new(),
        fake: FakeDisk::default(),
    });
    for_all(calls(disks)).check();
}
// end snippet

/// The fake, refusing what a real disk refuses.
#[derive(Debug, Default)]
struct FixedDisk {
    files: BTreeMap<String, Vec<String>>,
}

impl Disk for FixedDisk {
    // snippet: faking-fixed
    fn rename(&mut self, from: &str, to: &str) -> io::Result<()> {
        let lines = self.files.remove(from).ok_or(io::ErrorKind::NotFound)?;
        self.files.insert(to.into(), lines);
        Ok(())
    }
    // end snippet

    fn create(&mut self, file: &str) -> io::Result<()> {
        self.files.insert(file.into(), Vec::new());
        Ok(())
    }

    fn append(&mut self, file: &str, line: &str) -> io::Result<()> {
        let lines = self.files.entry(file.into()).or_default();
        lines.push(line.into());
        Ok(())
    }

    fn lines(&self, file: &str) -> Vec<String> {
        self.files.get(file).cloned().unwrap_or_default()
    }
}

#[test]
fn the_fixed_fake_does_what_the_real_disk_does() {
    let disks = steps(|| Both {
        real: RealDisk::new(),
        fake: FixedDisk::default(),
    });
    for_all(calls(disks)).check();
}

#[test]
fn the_failure_is_the_pages() {
    support::failures(
        "faking",
        &[Failing {
            name: "rename",
            test: "the_fake_does_what_the_real_disk_does",
            seed: "0x5eed",
            under: &[],
        }],
    );
}
