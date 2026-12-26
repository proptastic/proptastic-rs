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
    let csharp = Project {
        dir: root.clone(),
        host: Host::Dotnet,
        nextest: false,
    };
    assert_eq!(call(&csharp), "ForAll");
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
fn a_pin_on_several_lines_is_shown_as_the_source_has_it_two_spaces_in() {
    assert_eq!(indented("        .example(1)"), ".example(1)");
    assert_eq!(
        indented("        .example(vec![\n            1,\n\n        ])\n        .via(\"v\")"),
        ".example(vec![\n      1,\n\n  ])\n  .via(\"v\")"
    );
    assert_eq!(indented(""), "");
}

/// The tests that start a process or wait on the clock: the end-to-end tier.
mod e2e;

#[test]
fn a_pin_that_doesnt_compile_says_the_builds_errors_once_each() {
    let tail: Vec<String> = [
        "A.cs(3,1): warning CA1000: noise",
        "A.cs(9,13): error CS0103: The name 'Write' does not exist",
        "Build FAILED.",
        "  A.cs(9,13): error CS0103: The name 'Write' does not exist",
    ]
    .map(str::to_string)
    .to_vec();
    assert_eq!(
        build_errors(&tail),
        ["A.cs(9,13): error CS0103: The name 'Write' does not exist"]
    );
    assert!(build_errors(&tail[..1]).is_empty());
}

#[test]
fn a_failed_build_is_quoted_by_its_errors_else_its_last_lines() {
    let lines = |said: &[&str]| {
        said.iter()
            .map(|line| (*line).to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(build_said(&[]), "");
    assert_eq!(
        build_said(&lines(&["warning CA1000: noise", "", "Build FAILED."])),
        " Its last lines:\n  warning CA1000: noise\n  Build FAILED.\n"
    );
    assert_eq!(
        build_said(&lines(&[
            "A.cs(9,13): error CS0103: no Write",
            "Build FAILED."
        ])),
        " Its errors:\n  A.cs(9,13): error CS0103: no Write\n"
    );
}

#[test]
fn a_typed_pins_line_to_paste_notes_its_using() {
    assert_eq!(
        pasted(".Example(Write([0]))", "c1", Some("Bank.WrittenStep")),
        ".Example(Write([0])).Via(\"proptastic: c1\")  // using static Bank.WrittenStep;"
    );
    assert_eq!(
        pasted(".Example(1)", "c1", None),
        ".Example(1).Via(\"proptastic: c1\")"
    );
}

/// A C# test project in a folder of its own under `root`, with `files` written in it: its folder.
fn csharp_project(root: &Path, files: &[(&str, &str)]) -> PathBuf {
    let dir = root.join("tests/Bank.Tests");
    for (name, text) in files {
        let file = dir.join(name);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }
    dir
}

/// A folder of its own under the system's temporary folder, for one test.
fn fresh(name: &str) -> PathBuf {
    let folder =
        std::env::temp_dir().join(format!("proptastic-usings-{}-{name}", std::process::id()));
    std::fs::remove_dir_all(&folder).ok();
    folder
}

/// Test projects' files, each case named, and whether they give every file the using.
#[expect(
    clippy::type_complexity,
    reason = "a table of cases, read where it's written"
)]
const GLOBAL_CASES: [(&str, &[(&str, &str)], bool); 10] = [
    (
        "global",
        &[("Usings.cs", "  global using static Bank.WrittenStep;\n")],
        true,
    ),
    (
        "local",
        &[("A.cs", "using static Bank.WrittenStep;\n")],
        false,
    ),
    (
        "other",
        &[(
            "Usings.cs",
            "global using Xunit;\nusing static Bank.WrittenStep;\n",
        )],
        false,
    ),
    (
        "nested",
        &[("Steps/Usings.cs", "global using static Bank.WrittenStep;\n")],
        true,
    ),
    (
        "bin",
        &[("bin/Usings.cs", "global using static Bank.WrittenStep;\n")],
        false,
    ),
    (
        "hidden",
        &[(".git/Usings.cs", "global using static Bank.WrittenStep;\n")],
        false,
    ),
    (
        "obj",
        &[("obj/Usings.cs", "global using static Bank.WrittenStep;\n")],
        false,
    ),
    (
        "text",
        &[("Usings.txt", "global using static Bank.WrittenStep;\n")],
        false,
    ),
    (
        "csproj",
        &[(
            "Bank.Tests.csproj",
            "<Using Include=\"Bank.WrittenStep\" Static=\"true\" />\n",
        )],
        true,
    ),
    (
        "unstatic",
        &[(
            "Bank.Tests.csproj",
            "<Using Include=\"Bank.WrittenStep\" />\n<Using Include=\"Xunit\" Static=\"true\" />\n",
        )],
        false,
    ),
];

#[test]
fn a_projects_global_usings_are_read_from_its_files() {
    let owner = "Bank.WrittenStep";
    let cases = GLOBAL_CASES;
    for (name, files, global) in cases {
        let project = fresh(name);
        let dir = csharp_project(&project, files);
        assert_eq!(global_using(&dir, &project, owner), global, "{name}");
        std::fs::remove_dir_all(project).ok();
    }
}

#[test]
fn a_projects_global_usings_are_read_from_its_props_up_to_the_root() {
    let owner = "Bank.WrittenStep";
    let root = fresh("props-root");
    let props = root.join("props");
    let dir = csharp_project(&props, &[("A.cs", "")]);
    let item = "<Using Include=\"Bank.WrittenStep\" Static=\"true\" />\n";
    std::fs::write(props.join("tests/Directory.Build.props"), item).unwrap();
    std::fs::write(props.join("Bank.Tests.props"), item).unwrap();
    assert!(global_using(&dir, &props, owner), "a props file above it");
    std::fs::remove_file(props.join("tests/Directory.Build.props")).unwrap();
    std::fs::write(root.join("Directory.Build.props"), item).unwrap();
    assert!(
        !global_using(&dir, &props, owner),
        "no props above the root"
    );
    std::fs::write(dir.join("Usings.props"), item).unwrap();
    assert!(!global_using(&dir, &props, owner), "only a .csproj");
    std::fs::remove_dir_all(root).ok();
}

/// A .NET project at `root`.
fn dotnet_project(root: &Path) -> Project {
    Project {
        dir: root.to_path_buf(),
        host: Host::Dotnet,
        nextest: false,
    }
}

#[test]
fn an_fsharp_pipeline_moved_down_by_a_pin_above_it_is_found_where_it_is() {
    let project = dotnet_project(Path::new("/work/billing"));
    let at = At {
        path: "BillTests.fs".into(),
        line: 5,
    };
    let source = "let ``a`` () =\n    forAll xs\n    |> example 1 |> via \"proptastic: c00000001\"\n    \
                  |> check ignore\n    forAll (bills, people)\n    |> check ignore\n";
    assert_eq!(line_now(&project, source, &at, None), 5);
    let moved = source.replacen(
        "    |> check ignore\n",
        "    |> example 2 |> via \"proptastic: c00000002\"\n    |> check ignore\n",
        1,
    );
    assert_eq!(line_now(&project, &moved, &at, None), 6);
}

#[test]
fn an_fsharp_source_names_its_call_forall() {
    let project = dotnet_project(Path::new("/work/billing"));
    assert_eq!(call_in(&project, "Billing/BillTests.fs"), "forAll");
    assert_eq!(call_in(&project, "Billing/BillTests.cs"), "ForAll");
    assert!(is_fsharp("BillTests.fs"));
    assert!(!is_fsharp("BillTests.fsx"));
}
