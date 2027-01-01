//! The worker's jars, `proptastic-fuzz` and `proptastic-agent` at the project's proptastic version
//! (the `search` binding, E21): the local Maven repository's first, `~/.m2/repository`, where a
//! build of proptastic installs them; else proptastic's cache, `~/.cache/proptastic/jars` (or
//! under `XDG_CACHE_HOME`), fetched there from Maven Central by `curl`, as `scripts/tlc.sh`
//! fetches TLC: only a version whose SHA-256 is pinned here, and only a jar whose SHA-256 is the
//! pinned one, checked before every use. Central's own `.sha1` and `.md5` agree with each pin.

use std::path::{Path, PathBuf};
use std::process::Command;

use sha2::{Digest as _, Sha256};

/// Maven Central, where a release's jars are.
pub const CENTRAL: &str = "https://repo1.maven.org/maven2";

/// A jar proptastic knows: its artifact, version and SHA-256.
#[derive(Debug, Clone, Copy)]
pub struct Pin {
    pub artifact: &'static str,
    pub version: &'static str,
    pub sha256: &'static str,
}

/// The worker's jars on Maven Central, by version.
pub const PINS: &[Pin] = &[
    Pin {
        artifact: "proptastic-agent",
        version: "1.0.0",
        sha256: "c84e0958da1179ae3eaf80f2d4278011a188d18773a87c228aea32f9ce4b0dcf",
    },
    Pin {
        artifact: "proptastic-fuzz",
        version: "1.0.0",
        sha256: "4f997001d4319ae0283b3bd1908e531e549b26a1108fcfe0f41aed838e50e106",
    },
    Pin {
        artifact: "proptastic-agent",
        version: "1.1.0",
        sha256: "e999a5e8281071f16dc25fffc9fb57acc3438082414f36d6c7d74685c466f9cb",
    },
    Pin {
        artifact: "proptastic-fuzz",
        version: "1.1.0",
        sha256: "32c1480c918f9977113ad74cc87af4561f18d207a27e4eced7d472fc28577175",
    },
    Pin {
        artifact: "proptastic-agent",
        version: "1.2.0",
        sha256: "e999a5e8281071f16dc25fffc9fb57acc3438082414f36d6c7d74685c466f9cb",
    },
    Pin {
        artifact: "proptastic-fuzz",
        version: "1.2.0",
        sha256: "b4aa650528e72d5fe41ea05b93f067d4167dddd7d38faca88188f7728ee12ce2",
    },
    Pin {
        artifact: "proptastic-agent",
        version: "1.3.0",
        sha256: "cc6ec4160a8bc062a249a98b00944e0bbd04068a553c509961e17771115228e3",
    },
    Pin {
        artifact: "proptastic-fuzz",
        version: "1.3.0",
        sha256: "af4f1cfb0874a01383ee68fb55b1cb12d39c8fa447f217b135e23ee7555bba9d",
    },
    Pin {
        artifact: "proptastic-agent",
        version: "1.4.0",
        sha256: "cc6ec4160a8bc062a249a98b00944e0bbd04068a553c509961e17771115228e3",
    },
    Pin {
        artifact: "proptastic-fuzz",
        version: "1.4.0",
        sha256: "0f7c3bf9c59c00db44cc842d5bc1c860bb7d00fe3c36bc7da4b90964307caafc",
    },
];

/// Where the jars are looked for, and where they're fetched from.
#[derive(Debug)]
pub struct Jars<'a> {
    /// The local Maven repository, looked in first.
    pub repository: PathBuf,
    /// proptastic's cache, where a fetched jar is kept.
    pub cache: PathBuf,
    /// The Maven repository fetched from.
    pub remote: String,
    /// The jars that may be fetched.
    pub pins: &'a [Pin],
    /// The program that fetches them: `curl`, found on `PATH`.
    pub curl: PathBuf,
}

impl Jars<'static> {
    /// The places `environment` gives: its home's Maven repository and cache, and Maven Central.
    pub fn of(environment: &crate::Environment) -> Jars<'static> {
        let home = Path::new(environment.get("HOME").unwrap_or("."));
        let cache = environment
            .get("XDG_CACHE_HOME")
            .map_or_else(|| home.join(".cache"), PathBuf::from);
        Jars {
            repository: home.join(".m2/repository"),
            cache: cache.join("proptastic/jars"),
            remote: CENTRAL.to_string(),
            pins: PINS,
            curl: PathBuf::from("curl"),
        }
    }
}

impl Jars<'_> {
    /// `artifact`'s jar at `version`: the local repository's, else the cache's, else fetched into
    /// the cache; why not, when none is there and it can't be fetched.
    pub fn find(&self, artifact: &str, version: &str) -> Result<PathBuf, String> {
        let name = format!("{artifact}-{version}.jar");
        let installed = self
            .repository
            .join(format!("io/proptastic/{artifact}/{version}"))
            .join(&name);
        if installed.is_file() {
            return Ok(installed);
        }
        let missing = format!(
            "{artifact} {version} isn't in {}",
            self.repository.display()
        );
        let Some(pin) = self
            .pins
            .iter()
            .find(|pin| pin.artifact == artifact && pin.version == version)
        else {
            return Err(format!(
                "{missing}, and this proptastic fetches only {} from Maven Central",
                self.known(artifact)
            ));
        };
        let cached = self.cache.join(&name);
        if sha256(&cached).is_some_and(|sum| sum == pin.sha256) {
            return Ok(cached);
        }
        self.fetch(pin, &cached)
            .map(|()| cached)
            .map_err(|why| format!("{missing}, and {why}"))
    }

    /// The versions of `artifact` that may be fetched, as a person reads them.
    fn known(&self, artifact: &str) -> String {
        let versions: Vec<&str> = self
            .pins
            .iter()
            .filter(|pin| pin.artifact == artifact)
            .map(|pin| pin.version)
            .collect();
        if versions.is_empty() {
            "no version of it".to_string()
        } else {
            versions.join(", ")
        }
    }

    /// Fetches `pin`'s jar into `file`, kept only when its SHA-256 is the pinned one.
    fn fetch(&self, pin: &Pin, file: &Path) -> Result<(), String> {
        let (artifact, version) = (pin.artifact, pin.version);
        let url = format!(
            "{}/io/proptastic/{artifact}/{version}/{artifact}-{version}.jar",
            self.remote
        );
        std::fs::create_dir_all(&self.cache).map_err(|error| {
            format!("its cache {} can't be made: {error}", self.cache.display())
        })?;
        let part = file.with_extension(format!("jar.{}.part", std::process::id()));
        let fetched = curl(&self.curl, &url, &part);
        let sum = fetched.and_then(|()| {
            sha256(&part).ok_or_else(|| format!("{} can't be read", part.display()))
        });
        let kept = sum.and_then(|sum| {
            if sum == pin.sha256 {
                std::fs::rename(&part, file)
                    .map_err(|error| format!("{} can't be kept: {error}", file.display()))
            } else {
                Err(format!(
                    "{url} isn't the jar this proptastic knows: its SHA-256 is {sum}, not {}",
                    pin.sha256
                ))
            }
        });
        std::fs::remove_file(&part).ok();
        kept
    }
}

/// Fetches `url` into `file` with `program`, curl: why not, in curl's words, when it can't.
fn curl(program: &Path, url: &str, file: &Path) -> Result<(), String> {
    let output = Command::new(program)
        .args(["--fail", "--silent", "--show-error", "--location"])
        .args(["--connect-timeout", "10", "--max-time", "120"])
        // A server busy or down for a moment (a 429 or a 5xx) is asked again, three times.
        .args(["--retry", "3"])
        .arg("--output")
        .arg(file)
        .arg(url)
        .output()
        .map_err(|error| {
            format!("curl, which fetches it from Maven Central, can't run: {error}")
        })?;
    if output.status.success() {
        return Ok(());
    }
    let said = String::from_utf8_lossy(&output.stderr);
    let why = said
        .lines()
        .rfind(|line| !line.trim().is_empty())
        .unwrap_or("");
    Err(format!(
        "fetching it from Maven Central failed: {}",
        if why.is_empty() {
            format!("curl ended with {}", output.status)
        } else {
            why.trim().to_string()
        }
    ))
}

/// The SHA-256 of `file`'s bytes, in lower-case hex, when it can be read.
fn sha256(file: &Path) -> Option<String> {
    let bytes = std::fs::read(file).ok()?;
    let digest = Sha256::digest(bytes);
    Some(digest.iter().map(|byte| format!("{byte:02x}")).collect())
}

#[cfg(test)]
mod tests;
