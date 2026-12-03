//! The manifest, `properties.json` in proptastic's directory, `proptastic.manifest/v1`: every
//! property a run has started since the directory was made, the newest run of each, in order of
//! `id` (decision 29). No host can tell a property from a plain test, so this is how the CLI knows
//! which tests are properties, and where each `forAll` is (`at`).

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::Error;

/// The manifest's file name, in proptastic's directory.
pub const FILE: &str = "properties.json";

/// The format and its major version.
pub const SCHEMA: &str = "proptastic.manifest/v1";

/// The manifest: which edition wrote it, and its properties in order of `id`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    pub schema: String,
    pub edition: Edition,
    pub properties: Vec<Property>,
}

/// One property, as its newest run recorded it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Property {
    /// Its exact id in its host's form: Java `com.example.SortTest#sortKeepsSize()`.
    pub id: String,
    /// The test's class, module or file, as the host names it.
    pub class: String,
    /// The test's name, as a failure's header prints it.
    pub method: String,
    /// The name the random stream is keyed on.
    pub signature: String,
    /// The key of its corpus: `id.` and its `.id`, or its class and signature.
    pub key: String,
    /// The domains' shape, whose fingerprint marks corpus entries stale.
    pub domains: String,
    /// This run's seed, `0x` and hex digits.
    pub seed: String,
    pub seeded: Seeded,
    /// The tries the run allows.
    pub tries: u64,
    /// The time budget, as said (`2s`).
    pub budget: Option<String>,
    pub profile: Profile,
    /// Where its `forAll` is called; `None` where the edition can't tell.
    pub at: Option<At>,
    /// The host's task that ran it, as the CLI runs it again (decision 75): a Gradle test task's
    /// name, `test` or `docsTest`; Maven's `test` under Surefire, `verify` under Failsafe. `None`
    /// where the edition can't tell, or in a manifest written before the library said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<String>,
}

/// Which edition wrote a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Edition {
    Java,
    Rust,
    Swift,
}

/// Where a property's seed came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Seeded {
    /// The chain's `.seed`.
    Chain,
    /// `PROPTASTIC_SEED`.
    Setting,
    /// Drawn at random.
    Random,
}

/// The profile a property ran under.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Profile {
    Local,
    Pr,
    Nightly,
}

/// A place in a test's source: the file as the edition's `identity` binding gives it, Java
/// `com/example/SortTest.java` under its source root, and the line.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct At {
    pub path: String,
    pub line: u32,
}

impl Manifest {
    /// The property whose exact id is `id`.
    pub fn property(&self, id: &str) -> Option<&Property> {
        self.properties.iter().find(|property| property.id == id)
    }
}

/// The manifest in proptastic's directory `dir`, `None` when there's none yet: before the first
/// run, or when the run wrote no events.
pub fn read(dir: &Path) -> Result<Option<Manifest>, Error> {
    let file = dir.join(FILE);
    let Some(text) = crate::read_if_there(&file)? else {
        return Ok(None);
    };
    parse(&text)
        .map(Some)
        .map_err(|problem| Error::new(&file, problem))
}

/// A manifest's text.
pub fn parse(text: &str) -> Result<Manifest, String> {
    let manifest: Manifest = serde_json::from_str(text)
        .map_err(|error| format!("isn't a manifest proptastic can read: {error}"))?;
    if manifest.schema != SCHEMA {
        return Err(format!(
            "is a {} manifest, and this proptastic reads {SCHEMA}",
            manifest.schema
        ));
    }
    Ok(manifest)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: &str = r#"{"schema":"proptastic.manifest/v1","edition":"rust","properties":[
{"id":"sort::keeps_size","class":"sort","method":"keeps_size","signature":"keeps_size","key":"id.size","domains":"vecs(u8)","seed":"0x1","seeded":"chain","tries":0,"budget":"2s","profile":"nightly","at":null,"later":true}
]}"#;

    #[test]
    fn a_manifest_is_read_with_its_properties() {
        let manifest = parse(ONE).unwrap();
        assert_eq!(manifest.edition, Edition::Rust);
        let property = manifest.property("sort::keeps_size").unwrap();
        assert_eq!(property.seeded, Seeded::Chain);
        assert_eq!(property.profile, Profile::Nightly);
        assert_eq!(property.budget.as_deref(), Some("2s"));
        assert_eq!(property.at, None);
        assert!(manifest.property("sort::other").is_none());
    }

    #[test]
    fn another_major_version_or_a_broken_file_is_said() {
        let later = ONE.replace("manifest/v1", "manifest/v2");
        assert_eq!(
            parse(&later).unwrap_err(),
            "is a proptastic.manifest/v2 manifest, and this proptastic reads proptastic.manifest/v1"
        );
        assert!(
            parse("{")
                .unwrap_err()
                .starts_with("isn't a manifest proptastic can read: ")
        );
        assert!(parse(&ONE.replace("\"chain\"", "\"guessed\"")).is_err());
    }

    #[test]
    fn no_manifest_is_none_and_a_broken_one_names_its_file() {
        let dir = std::env::temp_dir().join(format!("proptastic-manifest-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(read(&dir).unwrap(), None);
        std::fs::write(dir.join(FILE), "[]").unwrap();
        let error = read(&dir).unwrap_err();
        assert_eq!(error.file, dir.join(FILE));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
