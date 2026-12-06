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

/// The rerun line: `command` with `seed`, as an option of the CLI's or a plugin's, else before
/// cargo's command in the seed's variable.
pub(crate) fn line(command: &str, seed: &str) -> String {
    if command.starts_with("proptastic ") {
        return format!("{command} --seed={seed}");
    }
    let plugin = PLUGIN_PREFIXES
        .into_iter()
        .find(|prefix| command.contains(&format!(" {prefix}only=")));
    match plugin {
        Some(prefix) => format!("{command} {prefix}seed={seed}"),
        None => format!("PROPTASTIC_SEED={seed} {command}"),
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
