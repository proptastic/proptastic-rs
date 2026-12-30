//! When the build beats an option (decision 49). A setting reaches the tests as its variable, but
//! the Java edition's system property wins over it (E1), so a build file's
//! `systemProperty("proptastic.tries", "1000")` quietly beats `--tries=50`; and a chain's own
//! `.seed(…)` beats `--seed`. The manifest says what each property ran with, so after the run each
//! setting asked for is compared with what the properties that ran used, and a difference is said,
//! naming the setting, the build's value and the option it beat.

use proptastic_files::manifest::{Property, Seeded};
use serde_json::{Value, json};

use crate::line::Line;
use crate::select;

/// A setting asked for that some properties ran without.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Overridden {
    /// The setting, as its variable's name ends: `seed`, `tries` or `profile`.
    pub setting: &'static str,
    /// The option as typed: `--tries=50`, or `--replay`.
    pub option: String,
    /// What the option asked for.
    pub asked: String,
    /// What the properties ran with instead.
    pub ran: String,
    /// Whether the property's own chain set it, `.seed(…)`, rather than the build.
    pub chain: bool,
    /// The properties that ran with it, by the manifest's ids.
    pub properties: Vec<String>,
    /// Whether they're every property that ran.
    pub all: bool,
}

/// The settings `line` asked for that the properties in `ran`, as the manifest has them after the
/// run, didn't run with, each value they ran with once. A property whose saved counterexample
/// failed again (`true` beside it) ran from that counterexample's seed, not the one asked for, so
/// its seed says nothing of the build.
pub fn overridden(line: &Line, ran: &[(&Property, bool)]) -> Vec<Overridden> {
    let mut found: Vec<Overridden> = Vec::new();
    for (property, replayed) in ran {
        let differ = differences(line, property)
            .into_iter()
            .filter(|(setting, ..)| !(*replayed && *setting == "seed"));
        for (setting, option, asked, used, chain) in differ {
            let same = found
                .iter_mut()
                .find(|had| had.setting == setting && had.ran == used && had.chain == chain);
            match same {
                Some(had) => had.properties.push(property.id.clone()),
                None => found.push(Overridden {
                    setting,
                    option,
                    asked,
                    ran: used,
                    chain,
                    properties: vec![property.id.clone()],
                    all: false,
                }),
            }
        }
    }
    for overridden in &mut found {
        overridden.all = overridden.properties.len() == ran.len();
    }
    found
}

/// Each setting `line` asked for that `property` ran without: the setting, the option as typed,
/// what it asked, what ran, and whether the chain set it.
fn differences(
    line: &Line,
    property: &Property,
) -> Vec<(&'static str, String, String, String, bool)> {
    let mut differ = Vec::new();
    if let Some(asked) = line
        .value("seed")
        .filter(|asked| hex(asked) != hex(&property.seed))
    {
        let chain = property.seeded == Seeded::Chain;
        differ.push((
            "seed",
            format!("--seed={asked}"),
            asked.to_string(),
            property.seed.clone(),
            chain,
        ));
    }
    if let Some(asked) = line.value("profile") {
        let ran = profile(property);
        if asked != ran {
            differ.push((
                "profile",
                format!("--profile={asked}"),
                asked.to_string(),
                ran.to_string(),
                false,
            ));
        }
    }
    let tries = if line.token().is_some() {
        // The one input it holds, whatever the tries would have been.
        None
    } else if line.flag("replay") {
        Some(("--replay".to_string(), "0".to_string()))
    } else {
        line.value("tries")
            .map(|asked| (format!("--tries={asked}"), asked.to_string()))
    };
    if let Some((option, asked)) =
        tries.filter(|(_, asked)| asked.parse::<u64>().ok() != Some(property.tries))
    {
        differ.push(("tries", option, asked, property.tries.to_string(), false));
    }
    differ
}

/// A seed's value, `0x` and hex digits in any case; `None` when it isn't one.
fn hex(seed: &str) -> Option<u64> {
    let digits = seed
        .strip_prefix("0x")
        .or_else(|| seed.strip_prefix("0X"))
        .unwrap_or(seed);
    u64::from_str_radix(digits, 16).ok()
}

/// The profile `property` ran under, as `--profile` names it.
fn profile(property: &Property) -> &'static str {
    use proptastic_files::manifest::Profile;
    match property.profile {
        Profile::Local => "local",
        Profile::Pr => "pr",
        Profile::Nightly => "nightly",
    }
}

impl Overridden {
    /// The warning, in a person's words: `the build sets proptastic.tries=1000, which wins over
    /// --tries=50`, and which properties when not all of them.
    pub fn said(&self) -> String {
        let names: Vec<&str> = self.properties.iter().map(String::as_str).collect();
        if self.chain {
            let (fixes, its) = if names.len() == 1 {
                ("fixes", "its")
            } else {
                ("fix", "their")
            };
            return format!(
                "{} {fixes} {its} seed in the chain, .seed({}), which wins over {}",
                select::listed(names.into_iter()),
                self.ran,
                self.option
            );
        }
        let whose = if self.all {
            String::new()
        } else {
            format!(" for {}", select::listed(names.into_iter()))
        };
        format!(
            "the build sets proptastic.{}={}{whose}, which wins over {}",
            self.setting, self.ran, self.option
        )
    }

    /// The warning as `run-finished` carries it.
    pub fn event(&self) -> Value {
        json!({
            "setting": self.setting,
            "option": self.option,
            "asked": self.asked,
            "ran": self.ran,
            "by": if self.chain { "chain" } else { "build" },
            "properties": self.properties,
        })
    }
}

#[cfg(test)]
mod tests;
