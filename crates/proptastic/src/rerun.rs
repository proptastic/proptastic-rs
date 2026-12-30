//! The `rerun:` line (decisions 14, 16 and 63; the `rerun` binding, E3): the command that runs the
//! one test that failed again, from the seed it failed on, as it's typed.
//!
//! Under cargo it's built from the test binary's id (decision 116, [`crate::binary`]): `cargo test
//! -p <package> --lib -- --exact <path>` for the library's tests, and `--bin <name>`, `--test
//! <stem>`, `--example <name>` or `--bench <name>` for the others'; under nextest, `cargo nextest
//! run -E 'binary_id(<binary id>) & test(=<path>)'`. Each comes after `PROPTASTIC_SEED=0x…`. Where
//! there's no binary id or no test's path to go by, as in a doctest, there's no line.
//!
//! With `PROPTASTIC_COMMANDS=proptastic`, which the CLI sets on every run it starts, the line is the
//! CLI's on any host, `proptastic run --only='<id>' --seed=0x…`; and with a build plugin's command
//! and option prefix, `./gradlew proptasticRun -Pproptastic.`, the plugin's (decision 102).
//!
//! The line keeps the settings that shaped the run (decision 142): a seed draws the same tries
//! only under the same tries asked, so a failure at try 6,865 of `PROPTASTIC_TRIES=20000` comes
//! back only with them. On cargo's line each is a variable after the seed's; the CLI and the
//! plugins take the tries and the profile as options after the seed, and the rest as variables
//! before the command.

use crate::identity::Identity;

/// What `PROPTASTIC_COMMANDS` says when the CLI started the run, and the CLI's command.
const CLI: &str = "proptastic";

/// The option prefixes a build plugin's command ends in, Gradle's and Maven's.
const PLUGIN_PREFIXES: [&str; 2] = ["-Pproptastic.", "-Dproptastic."];

/// The command that runs the test `identity` names alone, without its seed: the CLI's when
/// `commands`, `PROPTASTIC_COMMANDS`, says `proptastic`; a plugin's when it's a plugin's command and
/// option prefix; else cargo's, or nextest's under `nextest`. None where it can't tell.
pub(crate) fn command(
    identity: &Identity,
    commands: Option<&str>,
    nextest: bool,
) -> Option<String> {
    let only = |command: &str| format!("{command}only='{}'", identity.id);
    match commands {
        Some(CLI) => return Some(format!("{CLI} run --{}", only(""))),
        Some(plugin) if is_plugin(plugin) => return Some(only(plugin)),
        _ => {}
    }
    let path = identity.path.as_deref()?;
    let binary = identity.binary.as_deref()?;
    if nextest {
        return Some(format!(
            "cargo nextest run -E 'binary_id({binary}) & test(={path})'"
        ));
    }
    let (package, target) = cargo_target(binary);
    Some(format!(
        "cargo test -p {package} {target} -- --exact {path}"
    ))
}

/// The settings a seed reproduces a failure only under, in the order a rerun line writes them,
/// each with the option the CLI and the plugins take it as: the tries and the profile, then
/// `require`'s two, which they take only as variables (decision 142). The budget, shrinking,
/// redraws and the corpus's directory are left out, as the seed reproduces the failure without
/// them.
const SHAPING: [(&str, Option<&str>); 4] = [
    ("PROPTASTIC_TRIES", Some("tries")),
    ("PROPTASTIC_PROFILE", Some("profile")),
    ("PROPTASTIC_CERTAINTY", None),
    ("PROPTASTIC_INCOMPLETE", None),
];

/// The settings that shaped a run, as its environment set them: each of [`SHAPING`] that isn't
/// blank, with its value as the shell reads it, the profile in lower case.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Shaping(Vec<(&'static str, Option<&'static str>, String)>);

impl Shaping {
    /// The shaping settings `lookup`, a variable's name to its value, gives.
    pub(crate) fn read(lookup: &dyn Fn(&str) -> Option<String>) -> Self {
        let said = SHAPING.into_iter().filter_map(|(variable, option)| {
            let value = lookup(variable).filter(|value| !value.trim().is_empty())?;
            let value = if variable == "PROPTASTIC_PROFILE" {
                value.trim().to_lowercase()
            } else {
                value
            };
            Some((variable, option, shell(&value)))
        });
        Self(said.collect())
    }
}

/// The rerun line: `command` with `seed`, as an option of the CLI's or a plugin's, else before
/// cargo's command in the seed's variable; and the settings that `shaping` says shaped the run,
/// an option where the command takes one, else a variable.
pub(crate) fn line(command: &str, seed: &str, shaping: &Shaping) -> String {
    let prefix = option_prefix(command);
    let mut variables = String::new();
    let mut options = String::new();
    for (variable, option, value) in &shaping.0 {
        match (prefix, option) {
            (Some(prefix), Some(option)) => options.push_str(&format!(" {prefix}{option}={value}")),
            _ => variables.push_str(&format!("{variable}={value} ")),
        }
    }
    match prefix {
        Some(prefix) => format!("{variables}{command} {prefix}seed={seed}{options}"),
        None => format!("PROPTASTIC_SEED={seed} {variables}{command}"),
    }
}

/// The line that runs one input alone, from its replay `token` (decision 226): `command` with it, as
/// the rerun line has a seed, or the variable alone where the command isn't known. No other
/// setting shapes that run, so none is kept.
pub(crate) fn replay(command: Option<&str>, token: &str) -> String {
    let Some(command) = command else {
        return format!("PROPTASTIC_REPLAY={token}");
    };
    match option_prefix(command) {
        Some(prefix) => format!("{command} {prefix}replay={token}"),
        None => format!("PROPTASTIC_REPLAY={token} {command}"),
    }
}

/// How `command` takes an option: `--` for the CLI's, `-Pproptastic.` or `-Dproptastic.` for a
/// plugin's; none for cargo's, which takes settings as variables.
fn option_prefix(command: &str) -> Option<&'static str> {
    if command.starts_with("proptastic ") {
        return Some("--");
    }
    PLUGIN_PREFIXES
        .into_iter()
        .find(|prefix| command.contains(&format!(" {prefix}only=")))
}

/// `value`, never blank, trimmed, as the shell reads it: as typed when it's only letters, digits
/// and `._+-`, else in single quotes, each quote in it closed, escaped and opened again.
fn shell(value: &str) -> String {
    let trimmed = value.trim();
    let plain = trimmed
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b"._+-".contains(&b));
    if plain {
        trimmed.to_string()
    } else {
        format!("'{}'", trimmed.replace('\'', "'\\''"))
    }
}

/// Whether `commands` is a build plugin's command and its option prefix: something, a space, then
/// `-Pproptastic.` or `-Dproptastic.`.
fn is_plugin(commands: &str) -> bool {
    PLUGIN_PREFIXES.into_iter().any(|prefix| {
        commands.strip_suffix(prefix).is_some_and(|command| {
            command.ends_with(' ') && !command.starts_with(char::is_whitespace)
        })
    })
}

/// The package and cargo's flag for the target a binary id names: `bank` is the library's, `--lib`;
/// `bank::bin/teller` a binary's, `--bin teller`; `bank::example/<name>` and `bank::bench/<name>`
/// likewise; and `bank::transfers` an integration test's, `--test transfers`.
fn cargo_target(binary: &str) -> (&str, String) {
    let Some((package, target)) = binary.split_once("::") else {
        return (binary, "--lib".to_string());
    };
    let flag = match target.split_once('/') {
        Some((kind @ ("bin" | "example" | "bench"), name)) => format!("--{kind} {name}"),
        _ => format!("--test {target}"),
    };
    (package, flag)
}

#[cfg(test)]
mod tests;
