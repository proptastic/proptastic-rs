use super::*;

#[test]
fn a_propertys_header_is_its_class_and_method() {
    assert_eq!(
        header_of("com.example.SortTest#sortKeepsSize()"),
        "SortTest#sortKeepsSize"
    );
    assert_eq!(header_of("Outer$Inner#holds(int)"), "Inner#holds");
    assert_eq!(header_of("Plain"), "Plain#");
    assert_eq!(header_of("a.Sums#add(int, int)"), "Sums#add");
}

#[test]
fn a_rust_propertys_header_is_its_module_and_function() {
    assert_eq!(
        header_of("bank account::tests::sort_keeps_size"),
        "tests::sort_keeps_size"
    );
    assert_eq!(
        header_of("bank::transfers a_transfer_keeps_the_total"),
        "a_transfer_keeps_the_total"
    );
}

/// A Rust project at `root`, run from `scope`.
fn rust_project(root: &Path, scope: &Path) -> Project {
    let workspace = proptastic_hosts::cargo::Workspace {
        root: root.to_path_buf(),
        target: root.join("target"),
        proptastic: true,
        packages: Vec::new(),
    };
    Project {
        dir: scope.to_path_buf(),
        host: Host::Cargo(workspace),
        nextest: false,
    }
}

#[test]
fn a_rust_propertys_source_is_from_its_workspaces_root() {
    let root = std::env::temp_dir().join(format!("proptastic-example-{}", std::process::id()));
    std::fs::create_dir_all(root.join("bank/src")).unwrap();
    std::fs::write(root.join("bank/src/lib.rs"), "").unwrap();
    let project = rust_project(&root, &root.join("bank"));
    let module = Module {
        dir: root.join("bank"),
        files: root.join("bank/out"),
        path: String::new(),
    };
    assert_eq!(
        source(&project, &module, "bank/src/lib.rs"),
        Some(root.join("bank/src/lib.rs"))
    );
    assert_eq!(source(&project, &module, "bank/src/gone.rs"), None);
    assert_eq!(source(&project, &module, "bank/src"), None);
    assert_eq!(call(&project), "for_all");
    let java = Project {
        dir: root.clone(),
        host: Host::Maven,
        nextest: false,
    };
    assert_eq!(call(&java), "forAll");
    assert_eq!(source(&java, &module, "bank/src/lib.rs"), None);
    std::fs::remove_dir_all(root).ok();
}

#[test]
fn a_counterexample_is_shown_on_one_line() {
    assert_eq!(one_line("year = 1"), "year = 1");
    assert_eq!(
        one_line("steps:\n  add(1)\n\n  remove(1)\n"),
        "steps: · add(1) · remove(1)"
    );
}

#[test]
fn counts_have_their_noun() {
    assert_eq!(counted(1, "proposal", "proposals"), "1 proposal");
    assert_eq!(counted(1_200, "proposal", "proposals"), "1,200 proposals");
}

#[test]
fn a_compile_that_cant_start_is_said_before_anything_runs() {
    let root = std::env::temp_dir().join(format!("proptastic-example-gone-{}", std::process::id()));
    let project = rust_project(&root, &root.join("bank"));
    let args = ["example".to_string()];
    let Ok(crate::line::Asked::Command(line)) = crate::line::read(&args) else {
        panic!("example isn't read as a command");
    };
    let words = crate::project::words(&line).unwrap();
    let environment = Environment::with(&[]);
    let asked = Asked {
        line: &line,
        words: &words,
        project: &project,
        environment: &environment,
        color: false,
    };
    let manifest = r#"{"schema":"proptastic.manifest/v1","edition":"rust","properties":[
{"id":"bank::transfers keeps","class":"bank::transfers","method":"keeps","signature":"keeps","key":"bank::transfers keeps","domains":"i64","seed":"0x1","seeded":"random","tries":100,"budget":null,"profile":"local","at":{"path":"bank/tests/transfers.rs","line":5}}
]}"#;
    let files = root.join("target/proptastic");
    std::fs::create_dir_all(&files).unwrap();
    std::fs::write(files.join("properties.json"), manifest).unwrap();
    let property = proptastic_files::manifest::read(&files)
        .unwrap()
        .unwrap()
        .properties
        .remove(0);
    let module = Module {
        dir: root.clone(),
        files,
        path: String::new(),
    };
    let failure = checked(&(module, property), &asked).err().unwrap();
    assert_eq!(failure.code, Code::Other);
    assert!(
        failure.message.starts_with("couldn't run cargo test ")
            && failure
                .message
                .contains(" --no-run -p bank --test transfers: "),
        "{}",
        failure.message
    );
    std::fs::remove_dir_all(root).ok();
}

#[test]
fn a_pin_on_several_lines_is_shown_as_the_source_has_it_two_spaces_in() {
    assert_eq!(indented("        .example(1)"), ".example(1)");
    assert_eq!(
        indented("        .example(vec![\n            1,\n\n        ])\n        .via(\"v\")"),
        ".example(vec![\n      1,\n\n  ])\n  .via(\"v\")"
    );
    assert_eq!(indented(""), "");
}
