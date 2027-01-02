use super::*;

static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// A workspace at `root` of `bank` and `teller`, each in its own directory.
fn workspace(root: &Path) -> Workspace {
    Workspace {
        root: root.to_path_buf(),
        target: root.join("target"),
        proptastic: true,
        packages: ["bank", "teller"]
            .map(|name| Package {
                defaults: Default::default(),
                name: name.to_string(),
                dir: root.join(name),
                targets: Vec::new(),
            })
            .to_vec(),
    }
}

/// The workspace at `/w`, run from `scope` under it, with `files` as `PROPTASTIC_DIR`.
fn cargo(scope: &str, files: Option<&str>) -> Cargo {
    let root = PathBuf::from("/w");
    Cargo {
        workspace: workspace(&root),
        scope: root.join(scope),
        files: files.map(str::to_string),
        nextest: false,
    }
}

/// A property of the manifest's, by its id and class.
fn property(id: &str, class: &str) -> Property {
    Property {
        id: id.to_string(),
        class: class.to_string(),
        method: id.rsplit([' ', ':']).next().unwrap_or(id).to_string(),
        signature: String::new(),
        key: id.to_string(),
        domains: String::new(),
        seed: "0x1".to_string(),
        seeded: manifest::Seeded::Random,
        tries: 100,
        budget: None,
        profile: manifest::Profile::Local,
        at: None,
        task: None,
    }
}

fn args(invocation: &Invocation) -> String {
    invocation.args.join(" ")
}

#[test]
fn the_members_in_scope_are_those_under_it_or_every_one() {
    let names =
        |cargo: &Cargo| -> Vec<String> { cargo.members().iter().map(|m| m.name.clone()).collect() };
    assert_eq!(names(&cargo("", None)), ["bank", "teller"]);
    assert_eq!(names(&cargo("bank", None)), ["bank"]);
    assert_eq!(names(&cargo("bank/src", None)), ["bank", "teller"]);
    let root = cargo("", None);
    assert!(root.owns(&property("bank tests::total", "bank tests")));
    let bank = cargo("bank", None);
    assert!(bank.owns(&property("bank tests::total", "bank tests")));
    assert!(bank.owns(&property("bank::transfers keeps", "bank::transfers")));
    assert!(bank.owns(&property("totals", "bank")));
    assert!(!bank.owns(&property("teller::bin/teller prints", "teller::bin/teller")));
}

#[test]
fn the_members_in_a_directory_of_several_are_those_under_it() {
    let root = PathBuf::from("/w");
    let mut workspace = workspace(&root);
    for (name, dir) in [
        ("bank", "crates/bank"),
        ("teller", "crates/teller"),
        ("tool", "tools/tool"),
    ] {
        workspace.packages.retain(|package| package.name != name);
        workspace.packages.push(Package {
            defaults: Default::default(),
            name: name.to_string(),
            dir: root.join(dir),
            targets: Vec::new(),
        });
    }
    let crates = Cargo::at(workspace, &root.join("crates"), None);
    let names: Vec<&str> = crates.members().iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, ["bank", "teller"]);
    assert_eq!(
        args(&crates.everything(&[])),
        "test --no-fail-fast -p bank -p teller"
    );
}

#[test]
fn a_first_run_runs_every_test_in_scope() {
    let root = cargo("", None);
    let build = vec!["--features".to_string(), "fast".to_string()];
    let everything = root.everything(&build);
    assert_eq!(everything.program, ["cargo"]);
    assert_eq!(everything.dir, PathBuf::from("/w"));
    assert_eq!(everything.elsewhere, MANIFEST_PATH);
    assert_eq!(
        args(&everything),
        "test --no-fail-fast --workspace --features fast"
    );
    assert_eq!(
        args(&cargo("bank", None).everything(&[])),
        "test --no-fail-fast -p bank"
    );
}

#[test]
fn the_build_before_a_run_builds_every_binary_in_scope_without_the_tests_words() {
    let build: Vec<String> = ["--release", "--", "--nocapture"]
        .map(String::from)
        .to_vec();
    assert_eq!(
        args(&cargo("teller", None).build(&build).unwrap()),
        "test --no-run --message-format=json-render-diagnostics -p teller --release"
    );
}

#[test]
fn the_properties_chosen_run_in_one_call_each_exact() {
    let module = module(Path::new("/w"), PathBuf::from("/w/target/proptastic"));
    let chosen = [
        property("bank tests::total", "bank tests"),
        property("bank::transfers keeps", "bank::transfers"),
        property("teller::bin/teller prints", "teller::bin/teller"),
        property("bank tests::other", "bank tests"),
        property("totals", "bank"),
        property("teller::bench/speed fast", "teller::bench/speed"),
        property("bank::example/statement shows", "bank::example/statement"),
        property("bank::transfers keeps", "bank::transfers"),
    ];
    let pairs: Vec<(&Module, &Property)> = chosen.iter().map(|p| (&module, p)).collect();
    let only = cargo("", None).only(&pairs, &[], &[]);
    assert_eq!(
        args(&only),
        "test --no-fail-fast -p bank -p teller --lib --test transfers --bin teller --bench speed \
         --example statement -- --exact tests::total keeps prints tests::other fast shows"
    );
    let build: Vec<String> = ["--release", "--", "--nocapture"]
        .map(String::from)
        .to_vec();
    assert_eq!(
        args(&cargo("", None).only(&pairs[..1], &[], &build)),
        "test --no-fail-fast -p bank --lib --release -- --nocapture --exact tests::total"
    );
    assert_eq!(
        args(&cargo("", None).only(&pairs[..1], &[], &build[..1])),
        "test --no-fail-fast -p bank --lib --release -- --exact tests::total"
    );
}

#[test]
fn a_property_runs_when_it_has_a_path_and_its_binary_was_built() {
    let cargo = cargo("", None);
    let said = serde_json::json!({
        "reason": "compiler-artifact",
        "manifest_path": "/w/bank/Cargo.toml",
        "target": { "kind": ["test"], "name": "transfers" },
        "profile": { "test": true },
        "executable": "/w/target/debug/deps/transfers-0123",
    })
    .to_string();
    let mut built = cargo.built(&format!("{said}\n{{\"reason\":\"build-finished\"}}\n"));
    assert_eq!(built, ["bank::transfers"]);
    built.push("teller".to_string());
    assert!(cargo.runs(
        &property("bank::transfers keeps", "bank::transfers"),
        &built
    ));
    assert!(!cargo.runs(&property("bank keeps", "bank"), &built));
    assert!(!cargo.runs(&property("keeps", "bank::transfers"), &built));
}

#[test]
fn a_property_s_binary_is_the_binary_id_its_id_starts_with() {
    let cargo = cargo("", None);
    let tested = property(
        "time::tests properties::reads_back",
        "time::tests properties",
    );
    assert_eq!(cargo.binary(&tested), Some("time::tests"));
    assert_eq!(cargo.binary(&property("dates", "time::tests")), None);
}

/// A fresh workspace on disk of `bank` and `teller`.
fn on_disk() -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "proptastic-cargo-host-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn manifest_in(dir: &Path) {
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(dir.join(manifest::FILE), "{}").unwrap();
}

#[test]
fn the_manifest_is_the_workspaces_or_where_proptastic_dir_says() {
    let root = on_disk();
    let at = |scope: &str, files: Option<&str>| Cargo {
        workspace: workspace(&root),
        scope: root.join(scope),
        files: files.map(str::to_string),
        nextest: false,
    };
    assert_eq!(at("", None).registered(), []);
    assert_eq!(at("", None).files(), root.join("target/proptastic"));
    manifest_in(&root.join("target/proptastic"));
    assert_eq!(
        at("bank", None).registered(),
        [module(&root, root.join("target/proptastic"))]
    );
    let shared = root.join("shared");
    let shared_text = shared.display().to_string();
    assert_eq!(at("", Some(&shared_text)).registered(), []);
    manifest_in(&shared);
    assert_eq!(
        at("", Some(&shared_text)).registered(),
        [module(&root, shared.clone())]
    );
    assert_eq!(at("bank", Some(&shared_text)).files(), shared);
    manifest_in(&root.join("teller/out"));
    assert_eq!(
        at("", Some("out")).registered(),
        [module(&root.join("teller"), root.join("teller/out"))]
    );
    assert_eq!(at("bank", Some("out")).registered(), []);
    assert_eq!(at("bank", Some("out")).files(), root.join("bank/out"));
    std::fs::remove_dir_all(root).ok();
}

/// `dir`'s manifest, written `ago` before now.
fn manifest_written(dir: &Path, ago: u64) {
    manifest_in(dir);
    let when = std::time::SystemTime::now() - std::time::Duration::from_secs(ago);
    let file = std::fs::File::options()
        .write(true)
        .open(dir.join(manifest::FILE))
        .unwrap();
    file.set_modified(when).unwrap();
}

/// `example`, `explain` and `corpus` read where the tests last saved (proptastic-rs#152): the
/// target directory's own files, or those of a target directory of its own inside it, as
/// cargo-llvm-cov's `target/llvm-cov-target` is, whichever manifest was written last; never a
/// `<triple>` directory's, a part of the target directory, nor one `PROPTASTIC_DIR` overrules.
#[test]
fn what_a_run_left_is_read_where_the_tests_last_saved() {
    let root = on_disk();
    let at = |files: Option<&str>| Cargo {
        workspace: workspace(&root),
        scope: root.clone(),
        files: files.map(str::to_string),
        nextest: false,
    };
    assert_eq!(at(None).ran(), []);
    let coverage = root.join("target/llvm-cov-target");
    manifest_written(&coverage.join("proptastic"), 60);
    assert_eq!(
        at(None).ran(),
        [],
        "not a target directory without rustc's file"
    );
    std::fs::write(coverage.join(".rustc_info.json"), "{}").unwrap();
    let in_coverage = [module(&root, coverage.join("proptastic"))];
    assert_eq!(at(None).ran(), in_coverage);
    let own = [module(&root, root.join("target/proptastic"))];
    manifest_written(&root.join("target/proptastic"), 120);
    assert_eq!(
        at(None).ran(),
        in_coverage,
        "the coverage run's is the later"
    );
    assert_eq!(at(None).registered(), own);
    manifest_written(&root.join("target/proptastic"), 0);
    assert_eq!(at(None).ran(), own, "a run since is the later");
    let triple = root.join("target/x86_64-unknown-linux-gnu");
    std::fs::create_dir_all(&triple).unwrap();
    std::fs::write(triple.join("CACHEDIR.TAG"), "").unwrap();
    manifest_written(&triple.join("proptastic"), 0);
    assert_eq!(
        at(None).ran(),
        own,
        "a triple's directory is the target directory's"
    );
    // Of two written at once, the one whose path sorts last, whatever order the disk lists them.
    let at_once = std::time::SystemTime::now() + std::time::Duration::from_secs(60);
    let again = root.join("target/z-target");
    manifest_written(&again.join("proptastic"), 0);
    std::fs::write(again.join(".rustc_info.json"), "{}").unwrap();
    for files in [coverage.join("proptastic"), again.join("proptastic")] {
        let manifest = std::fs::File::options()
            .write(true)
            .open(files.join(manifest::FILE));
        manifest.unwrap().set_modified(at_once).unwrap();
    }
    assert_eq!(at(None).ran(), [module(&root, again.join("proptastic"))]);
    let shared = root.join("shared");
    manifest_written(&shared, 600);
    let shared_text = shared.display().to_string();
    assert_eq!(
        at(Some(&shared_text)).ran(),
        [module(&root, shared.clone())]
    );
    std::fs::remove_dir_all(root).ok();
}

#[test]
fn cargo_runs_where_it_is_pointed_and_has_no_jvm() {
    let root = PathBuf::from("/w");
    let found = Cargo::at(workspace(&root), &root.join("bank"), Some("out"));
    assert_eq!(found, cargo("bank", Some("out")));
    assert_eq!(found.name(), "cargo");
    let module = module(&root, root.join("out"));
    assert!(found.test_runtime(&module, None, &root).is_err());
}

#[test]
fn nextest_runs_every_test_in_scope_on_a_first_run() {
    let root = cargo("", None).on_nextest(true);
    assert_eq!(root.name(), "nextest");
    let build = vec!["--features".to_string(), "fast".to_string()];
    let everything = root.everything(&build);
    assert_eq!(everything.program, ["cargo", "nextest"]);
    assert_eq!(everything.dir, PathBuf::from("/w"));
    assert_eq!(
        args(&everything),
        "run --no-fail-fast --no-tests=warn --workspace --features fast"
    );
    assert_eq!(
        everything.shown(Path::new("/")),
        "cargo nextest run --manifest-path w/Cargo.toml --no-fail-fast --no-tests=warn \
         --workspace --features fast"
    );
    assert_eq!(
        args(&cargo("bank", None).on_nextest(true).everything(&[])),
        "run --no-fail-fast --no-tests=warn -p bank"
    );
}

#[test]
fn nextest_chooses_the_properties_by_binary_and_exact_path_joined_by_or() {
    let module = module(Path::new("/w"), PathBuf::from("/w/target/proptastic"));
    let chosen = [
        property("bank tests::total", "bank tests"),
        property("bank::transfers keeps", "bank::transfers"),
        property("totals", "bank"),
        property("teller::bin/teller tests::total", "teller::bin/teller"),
        property("bank::transfers keeps", "bank::transfers"),
    ];
    let pairs: Vec<(&Module, &Property)> = chosen.iter().map(|p| (&module, p)).collect();
    let nextest = cargo("", None).on_nextest(true);
    let only = nextest.only(&pairs, &[], &[]);
    assert_eq!(only.program, ["cargo", "nextest"]);
    assert_eq!(
        only.args,
        [
            "run",
            "--no-fail-fast",
            "--no-tests=warn",
            "-p",
            "bank",
            "-p",
            "teller",
            "--lib",
            "--test",
            "transfers",
            "--bin",
            "teller",
            "-E",
            "binary_id(bank) & test(=tests::total) | binary_id(bank::transfers) & test(=keeps) \
             | binary_id(teller::bin/teller) & test(=tests::total)",
        ]
    );
    let build: Vec<String> = ["--release", "--", "--nocapture"]
        .map(String::from)
        .to_vec();
    assert_eq!(
        args(&nextest.only(&pairs[1..2], &[], &build)),
        "run --no-fail-fast --no-tests=warn -p bank --test transfers -E binary_id(bank::transfers) \
         & test(=keeps) --release -- --nocapture"
    );
    assert_eq!(
        nextest.build(&build).unwrap(),
        cargo("", None).build(&build).unwrap()
    );
}

#[test]
fn cargo_runs_a_path_in_two_binaries_once() {
    let module = module(Path::new("/w"), PathBuf::from("/w/target/proptastic"));
    let chosen = [
        property("bank tests::total", "bank tests"),
        property("teller::bin/teller tests::total", "teller::bin/teller"),
    ];
    let pairs: Vec<(&Module, &Property)> = chosen.iter().map(|p| (&module, p)).collect();
    assert_eq!(
        args(&cargo("", None).only(&pairs, &[], &[])),
        "test --no-fail-fast -p bank -p teller --lib --bin teller -- --exact tests::total"
    );
}

#[test]
fn a_pin_compiles_its_propertys_binary_alone_or_every_one_in_scope() {
    let module = module(Path::new("/w"), PathBuf::from("/w/target/proptastic"));
    let transfers = property("bank::transfers keeps", "bank::transfers");
    let named = property("totals", "bank");
    let compiled = |cargo: &Cargo, chosen: &Property| {
        let invocation = cargo.compile(&[(&module, chosen)]).unwrap();
        assert_eq!(invocation.program, ["cargo"]);
        args(&invocation)
    };
    assert_eq!(
        compiled(&cargo("", None), &transfers),
        "test --no-run -p bank --test transfers"
    );
    assert_eq!(
        compiled(&cargo("", None).on_nextest(true), &transfers),
        "test --no-run -p bank --test transfers"
    );
    assert_eq!(
        compiled(&cargo("teller", None), &named),
        "test --no-run -p teller"
    );
}

#[test]
fn fuzz_builds_its_properties_binaries_in_a_target_directory_of_its_own() {
    let module = module(Path::new("/w"), PathBuf::from("/w/target/proptastic"));
    let transfers = property("bank::transfers keeps", "bank::transfers");
    let total = property("teller::bin/teller tests::total", "teller::bin/teller");
    let named = property("totals", "bank");
    let covered = Path::new("/w/target/proptastic/fuzz");
    let build = [
        "--features".to_string(),
        "x".to_string(),
        "--".to_string(),
        "--ignored".to_string(),
    ];
    let built = cargo("", None).covered_binaries(
        &[(&module, &transfers), (&module, &total), (&module, &named)],
        covered,
        &build,
    );
    assert_eq!(built.program, ["cargo"]);
    assert_eq!(built.dir, PathBuf::from("/w"));
    assert_eq!(
        args(&built),
        "test --no-run --no-fail-fast --message-format=json-render-diagnostics -p bank -p teller \
         --test transfers --bin teller --features x --target-dir /w/target/proptastic/fuzz"
    );
    let none = cargo("teller", None).covered_binaries(&[(&module, &named)], covered, &[]);
    assert_eq!(
        args(&none),
        "test --no-run --no-fail-fast --message-format=json-render-diagnostics -p teller \
         --target-dir /w/target/proptastic/fuzz"
    );
}

#[test]
fn a_propertys_tests_run_in_its_packages_directory() {
    let root = PathBuf::from("/w");
    let shared = module(&root, root.join("target/proptastic"));
    let whole = cargo("", None);
    let home = |class: &str| whole.home(&shared, &property("x", class));
    assert_eq!(home("bank::transfers"), root.join("bank"));
    assert_eq!(home("teller::bin/teller tests"), root.join("teller"));
    assert_eq!(home("bank tests"), root.join("bank"));
    assert_eq!(home("vault::sums"), root);
    assert_eq!(whole.homes(), [root.join("bank"), root.join("teller")]);
    assert_eq!(cargo("bank", None).homes(), [root.join("bank")]);
}

#[test]
fn a_property_runs_alone_by_its_tests_path() {
    let whole = cargo("", None);
    assert!(whole.alone(&property("bank::transfers keeps", "bank::transfers")));
    assert!(!whole.alone(&property("keeps", "bank::transfers")));
}

/// A test binary run whole, by its id.
fn whole(binary: &str) -> Whole {
    Whole {
        module: module(Path::new("/w"), PathBuf::from("/w/target/proptastic")),
        class: binary.to_string(),
        task: None,
    }
}

#[test]
fn a_binary_with_a_property_added_runs_whole_beside_those_chosen() {
    let module = module(Path::new("/w"), PathBuf::from("/w/target/proptastic"));
    let chosen = [property("bank tests::total", "bank tests")];
    let pairs: Vec<(&Module, &Property)> = chosen.iter().map(|p| (&module, p)).collect();
    let added = [whole("bank::transfers")];
    assert_eq!(
        args(&cargo("", None).only(&pairs, &added, &[])),
        "test --no-fail-fast -p bank --lib --test transfers"
    );
    assert_eq!(
        args(&cargo("", None).on_nextest(true).only(&pairs, &added, &[])),
        "run --no-fail-fast --no-tests=warn -p bank --lib --test transfers -E \
         binary_id(bank) & test(=tests::total) | binary_id(bank::transfers)"
    );
    assert_eq!(
        args(&cargo("", None).on_nextest(true).only(&[], &added, &[])),
        "run --no-fail-fast --no-tests=warn -p bank --test transfers -E binary_id(bank::transfers)"
    );
}

#[test]
fn a_members_changed_source_with_a_property_is_its_binary_to_run_whole() {
    let root = on_disk();
    let mut workspace = workspace(&root);
    workspace.packages[1].targets.push(crate::cargo::Target {
        kind: "test".to_string(),
        name: "receipts".to_string(),
        root: root.join("teller/tests/receipts.rs"),
    });
    let cargo = Cargo::at(workspace, &root, None);
    let since = std::time::SystemTime::now() - std::time::Duration::from_secs(60);
    std::fs::create_dir_all(root.join("teller/tests")).unwrap();
    std::fs::write(
        root.join("teller/tests/receipts.rs"),
        "#[test]\nfn holds() { for_all(0..9).check(|_| ()); }\n",
    )
    .unwrap();
    let shared = module(&root, root.join("target/proptastic"));
    assert_eq!(
        cargo.added(&shared, since),
        [("teller::receipts".to_string(), String::new())]
    );
    std::fs::remove_dir_all(&root).unwrap();
}
