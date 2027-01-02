//! The test binaries cargo built, as `cargo test --no-run --message-format=json-render-diagnostics`
//! says them, each by its binary id as nextest names it (decision 116): `bank` for the library's
//! unit tests, `bank::transfers` for `tests/transfers.rs`, `bank::bin/teller` for a binary's,
//! `bank::example/<name>` and `bank::bench/<name>`. A property's id starts with its binary's, so
//! the CLI knows which of the manifest's properties can run, and with which of cargo's flags.

use std::path::PathBuf;

use serde_json::Value;

use super::Package;

/// A test binary cargo built.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Binary {
    /// Its binary id: `bank::transfers`.
    pub id: String,
    /// The file cargo built.
    pub executable: PathBuf,
}

/// The test binaries of `packages`, the workspace's members, that `output`, cargo's JSON messages
/// a line each, says it built, each once, in the order cargo built them.
pub fn binaries(output: &str, packages: &[Package]) -> Vec<Binary> {
    let mut built: Vec<Binary> = Vec::new();
    for message in output.lines().filter_map(|line| artifact(line, packages)) {
        if !built.contains(&message) {
            built.push(message);
        }
    }
    built
}

/// The test binary one line of cargo's output says it built, when it says one of `packages`'.
fn artifact(line: &str, packages: &[Package]) -> Option<Binary> {
    let message: Value = serde_json::from_str(line).ok()?;
    let tested = message["reason"] == "compiler-artifact" && message["profile"]["test"] == true;
    let executable = message["executable"].as_str().filter(|_| tested)?;
    let manifest = PathBuf::from(message["manifest_path"].as_str()?);
    let package = packages
        .iter()
        .find(|package| Some(package.dir.as_path()) == manifest.parent())?;
    let target = &message["target"];
    let kind = target["kind"][0].as_str()?;
    let name = target["name"].as_str()?;
    Some(Binary {
        id: binary_id(&package.name, kind, name),
        executable: PathBuf::from(executable),
    })
}

/// The binary id of `package`'s target `name`, of cargo's `kind`: the package's alone for its
/// library, of whatever crate type.
pub fn binary_id(package: &str, kind: &str, name: &str) -> String {
    match kind {
        "test" => format!("{package}::{name}"),
        "bin" | "example" | "bench" => format!("{package}::{kind}/{name}"),
        _ => package.to_string(),
    }
}

/// The package a binary id names, and cargo's flag and its value for the target: `--lib` for
/// `bank`, `--bin teller` for `bank::bin/teller`, `--example` and `--bench` likewise, and `--test
/// transfers` for `bank::transfers`.
pub fn target(binary: &str) -> (&str, Vec<&str>) {
    let Some((package, target)) = binary.split_once("::") else {
        return (binary, vec!["--lib"]);
    };
    let flag = match target.split_once('/') {
        Some(("bin", name)) => vec!["--bin", name],
        Some(("example", name)) => vec!["--example", name],
        Some(("bench", name)) => vec!["--bench", name],
        _ => vec!["--test", target],
    };
    (package, flag)
}

/// The rlib that `output`, cargo's JSON messages a line each, says it made of the library of
/// `package`, as Cargo.toml spells its name; none when it made none.
pub fn rlib(output: &str, package: &str) -> Option<PathBuf> {
    let crate_name = package.replace('-', "_");
    output
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|message| {
            message["reason"] == "compiler-artifact" && message["target"]["name"] == *crate_name
        })
        .flat_map(|mut message| match message["filenames"].take() {
            Value::Array(files) => files,
            _ => Vec::new(),
        })
        .filter_map(|file| file.as_str().map(PathBuf::from))
        .find(|file| {
            file.extension()
                .is_some_and(|extension| extension == "rlib")
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn members() -> Vec<Package> {
        ["bank", "teller-app"]
            .map(|name| Package {
                defaults: Default::default(),
                name: name.to_string(),
                dir: PathBuf::from(format!("/w/{name}")),
                targets: Vec::new(),
            })
            .to_vec()
    }

    /// cargo's message for a test binary of `package`'s target `name`, of `kind`.
    fn built(package: &str, kind: &str, name: &str, test: bool) -> String {
        serde_json::json!({
            "reason": "compiler-artifact",
            "manifest_path": format!("/w/{package}/Cargo.toml"),
            "target": { "kind": [kind], "name": name },
            "profile": { "test": test },
            "executable": format!("/w/target/debug/deps/{name}-0123"),
        })
        .to_string()
    }

    /// `message` without the field at `path`.
    fn without(message: &str, path: &[&str]) -> String {
        let mut message: Value = serde_json::from_str(message).unwrap();
        let (last, within) = path.split_last().unwrap();
        let mut held = &mut message;
        for key in within {
            held = &mut held[*key];
        }
        held.as_object_mut().unwrap().remove(*last);
        message.to_string()
    }

    #[test]
    fn each_test_binary_is_named_as_nextest_names_it() {
        let output = [
            built("bank", "lib", "bank", true),
            built("bank", "test", "transfers", true),
            built("teller-app", "bin", "teller", true),
            built("bank", "example", "statement", true),
            built("bank", "bench", "interest", true),
            built("teller-app", "proc-macro", "teller_macros", true),
        ]
        .join("\n");
        let ids: Vec<String> = binaries(&output, &members())
            .into_iter()
            .map(|binary| binary.id)
            .collect();
        assert_eq!(
            ids,
            [
                "bank",
                "bank::transfers",
                "teller-app::bin/teller",
                "bank::example/statement",
                "bank::bench/interest",
                "teller-app",
            ]
        );
    }

    #[test]
    fn only_test_binaries_of_the_members_count_each_once() {
        let output = [
            built("bank", "test", "transfers", true),
            "{\"reason\":\"build-finished\",\"success\":true}".to_string(),
            "Compiling bank".to_string(),
            built("bank", "example", "statement", false),
            built("serde", "lib", "serde", true),
            built("bank", "test", "transfers", true),
            serde_json::json!({
                "reason": "compiler-artifact",
                "manifest_path": "/w/bank/Cargo.toml",
                "target": { "kind": ["lib"], "name": "bank" },
                "profile": { "test": true },
                "executable": null,
            })
            .to_string(),
            serde_json::json!({
                "reason": "compiler-message",
                "manifest_path": "/w/bank/Cargo.toml",
                "target": { "kind": ["lib"], "name": "bank" },
                "profile": { "test": true },
                "executable": "/w/target/debug/deps/bank-0123",
            })
            .to_string(),
            without(&built("bank", "lib", "bank", true), &["manifest_path"]),
            without(&built("bank", "lib", "bank", true), &["target", "kind"]),
            without(&built("bank", "lib", "bank", true), &["target", "name"]),
        ]
        .join("\n");
        assert_eq!(
            binaries(&output, &members()),
            [Binary {
                id: "bank::transfers".to_string(),
                executable: PathBuf::from("/w/target/debug/deps/transfers-0123"),
            }]
        );
    }

    #[test]
    fn a_binary_id_names_its_package_and_cargos_flag() {
        assert_eq!(target("bank"), ("bank", vec!["--lib"]));
        assert_eq!(
            target("bank::transfers"),
            ("bank", vec!["--test", "transfers"])
        );
        assert_eq!(
            target("teller-app::bin/teller"),
            ("teller-app", vec!["--bin", "teller"])
        );
        assert_eq!(
            target("bank::example/statement"),
            ("bank", vec!["--example", "statement"])
        );
        assert_eq!(
            target("bank::bench/interest"),
            ("bank", vec!["--bench", "interest"])
        );
    }

    #[test]
    fn the_rlib_is_the_one_cargo_made_of_the_packages_library() {
        let made = |name: &str, files: &[&str]| {
            serde_json::json!({
                "reason": "compiler-artifact",
                "target": { "kind": ["lib"], "name": name },
                "filenames": files,
            })
            .to_string()
        };
        let output = [
            "Compiling proptastic-probes".to_string(),
            made(
                "proptastic_files",
                &["/t/debug/deps/libproptastic_files-1.rlib"],
            ),
            made(
                "proptastic_probes",
                &[
                    "/t/debug/deps/libproptastic_probes-2.rmeta",
                    "/t/debug/deps/libproptastic_probes-2.rlib",
                ],
            ),
            "{\"reason\":\"build-finished\",\"success\":true}".to_string(),
        ]
        .join("\n");
        assert_eq!(
            rlib(&output, "proptastic-probes"),
            Some(PathBuf::from("/t/debug/deps/libproptastic_probes-2.rlib"))
        );
        assert_eq!(rlib(&output, "proptastic-macros"), None);
        let said = made(
            "proptastic_probes",
            &["/t/debug/deps/libproptastic_probes-3.rlib"],
        )
        .replace("compiler-artifact", "compiler-message");
        assert_eq!(rlib(&said, "proptastic-probes"), None);
        let unmade = made(
            "proptastic_probes",
            &["/t/debug/deps/libproptastic_probes-2.rmeta"],
        );
        assert_eq!(rlib(&unmade, "proptastic-probes"), None);
        let unlisted = made("proptastic_probes", &[]).replace("[]", "null");
        assert_eq!(rlib(&unlisted, "proptastic-probes"), None);
    }
}
