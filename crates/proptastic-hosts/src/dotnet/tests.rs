use super::*;
use proptastic_files::manifest::{Profile, Seeded};

static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// A directory with `files`, each with its text.
fn tree(files: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "proptastic-dotnet-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    for (file, text) in files {
        let path = dir.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    std::fs::canonicalize(dir).unwrap()
}

/// A property of the manifest's, by its id.
fn property(id: &str) -> Property {
    let (class, method) = id.rsplit_once('#').unwrap();
    Property {
        id: id.into(),
        class: class.into(),
        method: method.into(),
        signature: method.into(),
        key: id.into(),
        domains: String::new(),
        seed: "0x1".into(),
        seeded: Seeded::Random,
        tries: 100,
        budget: None,
        profile: Profile::Local,
        at: None,
        task: None,
    }
}

/// The solution `Bank.slnx` at `/work/bank`, its tests run on `platform`.
fn bank(platform: Platform) -> Dotnet {
    Dotnet {
        root: PathBuf::from("/work/bank"),
        build: "Bank.slnx".into(),
        platform,
        files: None,
    }
}

const XUNIT_ON_THE_PLATFORM: Platform = Platform::Testing { xunit: true };

#[test]
fn a_full_name_is_the_ids_with_a_dot_and_a_generic_as_nunit_names_it() {
    assert_eq!(
        full_name("Bank.AccountTests#KeepsTotal"),
        "Bank.AccountTests.KeepsTotal"
    );
    assert_eq!(
        full_name("Bank.AccountTests+Transfers#KeepsTotal"),
        "Bank.AccountTests+Transfers.KeepsTotal"
    );
    assert_eq!(
        full_name("Bank.Box`1[Int32]#Keeps"),
        "Bank.Box<Int32>.Keeps"
    );
    assert_eq!(
        full_name("Bank.Pair`2[Int32;String]+Inner#Keeps"),
        "Bank.Pair<Int32,String>+Inner.Keeps"
    );
    assert_eq!(full_name("Global#Keeps"), "Global.Keeps");
}

/// NUnit names a generic fixture's arguments as it names the fixture, so a property of
/// `Deep<Int32,List<String>>`, or of `Box<Int32[]>`, is selected by that name.
#[test]
fn a_generic_argument_is_named_as_nunit_names_it_too() {
    assert_eq!(
        full_name("Bank.Deep`2[Int32;List`1[String]]#Nests"),
        "Bank.Deep<Int32,List<String>>.Nests"
    );
    assert_eq!(
        full_name("Bank.Box`1[Int32[]]#Keeps"),
        "Bank.Box<Int32[]>.Keeps"
    );
    assert_eq!(
        full_name("Bank.Box`1[Int32[;]]#Keeps"),
        "Bank.Box<Int32[,]>.Keeps"
    );
    assert_eq!(full_name("Bank.Box`1[Int32"), "Bank.Box<Int32>");
    assert_eq!(
        selection(
            Platform::Testing { xunit: false },
            &[full_name("Bank.Box`1[Int32]#Keeps")],
            &[full_name("Bank.Deep`2[Int32;List`1[String]]")]
        ),
        [
            "--filter",
            "FullyQualifiedName=Bank.Box<Int32>.Keeps|FullyQualifiedName~Bank.Deep<Int32,List<String>>."
        ]
    );
}

#[test]
fn the_first_run_tests_the_solution_on_its_platform() {
    let everything = bank(XUNIT_ON_THE_PLATFORM).everything(&["-c".into(), "Release".into()]);
    assert_eq!(everything.program, ["dotnet"]);
    assert_eq!(
        everything.args,
        ["test", "--solution", "Bank.slnx", "-c", "Release"]
    );
    assert_eq!(
        everything.shown(Path::new("/work/bank")),
        "dotnet test --solution Bank.slnx -c Release"
    );
    assert_eq!(
        everything.shown(Path::new("/work")),
        "cd bank && dotnet test --solution Bank.slnx -c Release"
    );
    let project = Dotnet {
        build: "Bank.Tests.csproj".into(),
        ..bank(XUNIT_ON_THE_PLATFORM)
    };
    assert_eq!(
        project.everything(&[]).args,
        ["test", "--project", "Bank.Tests.csproj"]
    );
    assert_eq!(
        bank(Platform::VsTest).everything(&[]).args,
        ["test", "Bank.slnx"]
    );
    let fsharp = Dotnet {
        build: "Billing.Tests.fsproj".into(),
        ..bank(XUNIT_ON_THE_PLATFORM)
    };
    assert_eq!(
        fsharp.everything(&[]).args,
        ["test", "--project", "Billing.Tests.fsproj"]
    );
}

#[test]
fn an_fsharp_test_named_with_spaces_is_selected_as_one_word() {
    let module = Module {
        dir: PathBuf::from("/work/bank"),
        files: PathBuf::from("/work/bank/bin/proptastic"),
        path: String::new(),
    };
    // The id spells the method's spaces as `_`, as it does a Java signature's; the manifest's
    // `method` is the test's own name, which the filters take.
    let splits = Property {
        method: "splitting a bill keeps every cent".into(),
        ..property("Billing.BillTests#splitting_a_bill_keeps_every_cent")
    };
    let fsharp = Dotnet {
        build: "Billing.Tests.fsproj".into(),
        ..bank(XUNIT_ON_THE_PLATFORM)
    };
    let only = fsharp.only(&[(&module, &splits)], &[], &[]);
    assert_eq!(
        only.args,
        [
            "test",
            "--project",
            "Billing.Tests.fsproj",
            "--filter-method",
            "Billing.BillTests.splitting a bill keeps every cent",
            "--ignore-exit-code",
            "8"
        ]
    );
    assert_eq!(
        only.shown(Path::new("/work/bank")),
        "dotnet test --project Billing.Tests.fsproj --filter-method \
         'Billing.BillTests.splitting a bill keeps every cent' --ignore-exit-code 8"
    );
    let vstest = Dotnet {
        platform: Platform::VsTest,
        ..fsharp
    };
    assert_eq!(
        vstest.only(&[(&module, &splits)], &[], &[]).args[2..],
        [
            "--filter",
            "FullyQualifiedName=Billing.BillTests.splitting a bill keeps every cent"
        ]
    );
    assert_eq!(
        alone(
            r#"<PackageReference Include="xunit.v3" />"#,
            &test_name(&splits)
        ),
        [
            "-method",
            "Billing.BillTests.splitting a bill keeps every cent"
        ]
    );
}

#[test]
fn an_fsharp_module_is_added_when_its_file_calls_for_all() {
    let before = std::time::SystemTime::now() - std::time::Duration::from_secs(60);
    let dir = tree(&[
        (
            "BillTests.fs",
            "/// Splitting a bill.\nmodule Billing.BillTests\n\nlet ``splits`` () = forAll (integers ()) |> check ignore",
        ),
        (
            "Ledgers/LedgerTests.fs",
            "namespace Billing.Ledgers\n\nmodule LedgerTests =\n    let k () = forAll (integers ())",
        ),
        ("Rules.fs", "module internal Billing.Rules\n\nlet rate = 3"),
        ("totals.fs", "let k () = forAll (integers ())"),
        ("obj/Generated.fs", "module X\nlet k () = forAll (i ())"),
    ]);
    let module = Module {
        dir: dir.clone(),
        files: dir.join(FILES),
        path: String::new(),
    };
    let added: Vec<String> = bank(XUNIT_ON_THE_PLATFORM)
        .added(&module, before)
        .into_iter()
        .map(|(class, _)| class)
        .collect();
    assert_eq!(
        added,
        ["Billing.BillTests", "Billing.Ledgers.LedgerTests", "Totals"]
    );
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_source_is_a_cs_or_an_fs_and_its_class_is_its_languages() {
    assert_eq!(
        source("BillTests.fs"),
        Some(("BillTests", Language::FSharp))
    );
    assert_eq!(
        source("AccountTests.cs"),
        Some(("AccountTests", Language::CSharp))
    );
    assert_eq!(source("Bills.fsx"), None);
    assert_eq!(source("Notes.md"), None);
    let fsharp = "module Billing.Bills\nlet k () = forAll (integers ())";
    assert_eq!(class_of("Bills", Language::CSharp, fsharp), None);
    assert_eq!(
        class_of("Bills", Language::FSharp, fsharp).as_deref(),
        Some("Billing.Bills")
    );
    assert_eq!(implicit_module("totals"), "Totals");
    assert_eq!(implicit_module(""), "");
}

#[test]
fn a_test_with_no_method_in_the_manifest_is_named_by_its_id() {
    let unnamed = Property {
        method: String::new(),
        ..property("Bank.Box`1[Int32]#Keeps")
    };
    assert_eq!(test_name(&unnamed), "Bank.Box<Int32>.Keeps");
    let named = Property {
        method: "keeps every cent".into(),
        ..property("Bank.Box`1[Int32]#keeps_every_cent")
    };
    assert_eq!(test_name(&named), "Bank.Box<Int32>.keeps every cent");
}

#[test]
fn an_fsharp_module_is_read_however_it_is_declared() {
    assert_eq!(
        module("module Billing.BillTests\n").as_deref(),
        Some("Billing.BillTests")
    );
    assert_eq!(
        module("module rec Billing.Bills\n").as_deref(),
        Some("Billing.Bills")
    );
    assert_eq!(module("module internal Bills\n").as_deref(), Some("Bills"));
    assert_eq!(
        module("namespace Billing\n\nopen System\n\nmodule Bills =\n").as_deref(),
        Some("Billing.Bills")
    );
    assert_eq!(module("let x = 1\nmodule Inner =\n").as_deref(), None);
    assert_eq!(
        module("namespace rec Billing\n\nmodule Bills =\n").as_deref(),
        Some("Billing.Bills")
    );
    assert_eq!(module("module \nmodule Billing.Bills\n").as_deref(), None);
    assert_eq!(module("// module Billing\n").as_deref(), None);
}

#[test]
fn xunit_on_the_platform_selects_by_method_and_lets_a_project_run_none() {
    let module = Module {
        dir: PathBuf::from("/work/bank/tests"),
        files: PathBuf::from("/work/bank/tests/bin/proptastic"),
        path: String::new(),
    };
    let keeps = property("Bank.AccountTests#KeepsTotal");
    let boxed = property("Bank.Box`1[Int32]#Keeps");
    let whole = Whole {
        module: module.clone(),
        class: "Bank.NewTests".into(),
        task: None,
    };
    let chosen = [(&module, &keeps), (&module, &boxed), (&module, &keeps)];
    let only = bank(XUNIT_ON_THE_PLATFORM).only(&chosen, &[], &[]);
    assert_eq!(
        only.args,
        [
            "test",
            "--solution",
            "Bank.slnx",
            "--filter-method",
            "Bank.AccountTests.KeepsTotal",
            "--filter-method",
            "Bank.Box<Int32>.Keeps",
            "--ignore-exit-code",
            "8"
        ]
    );
    let with_new = bank(XUNIT_ON_THE_PLATFORM).only(&chosen, &[whole], &[]);
    assert_eq!(
        with_new.args[3..],
        [
            "--filter-method",
            "Bank.AccountTests.KeepsTotal",
            "--filter-method",
            "Bank.Box<Int32>.Keeps",
            "--filter-method",
            "Bank.NewTests.*",
            "--ignore-exit-code",
            "8"
        ]
    );
}

#[test]
fn elsewhere_one_filter_expression_selects_them() {
    let module = Module {
        dir: PathBuf::from("/work/bank"),
        files: PathBuf::from("/work/bank/bin/proptastic"),
        path: String::new(),
    };
    let keeps = property("Bank.AccountTests#KeepsTotal");
    let whole = Whole {
        module: module.clone(),
        class: "Bank.NewTests".into(),
        task: None,
    };
    let only = bank(Platform::VsTest).only(&[(&module, &keeps)], std::slice::from_ref(&whole), &[]);
    assert_eq!(
        only.args,
        [
            "test",
            "Bank.slnx",
            "--filter",
            "FullyQualifiedName=Bank.AccountTests.KeepsTotal|FullyQualifiedName~Bank.NewTests."
        ]
    );
    assert_eq!(
        only.shown(Path::new("/work/bank")),
        "dotnet test Bank.slnx --filter \
         'FullyQualifiedName=Bank.AccountTests.KeepsTotal|FullyQualifiedName~Bank.NewTests.'"
    );
    let mstest = bank(Platform::Testing { xunit: false }).only(&[(&module, &keeps)], &[], &[]);
    assert_eq!(
        mstest.args,
        [
            "test",
            "--solution",
            "Bank.slnx",
            "--filter",
            "FullyQualifiedName=Bank.AccountTests.KeepsTotal",
            "--ignore-exit-code",
            "8"
        ]
    );
}

#[test]
fn a_solution_comes_before_a_project_and_the_platform_is_global_jsons() {
    let dir = tree(&[
        ("Bank.csproj", ""),
        ("Bank.sln", ""),
        ("Bank.slnx", ""),
        ("A.slnx", ""),
        (
            "tests/global.json",
            r#"{"test": {"runner": "Microsoft.Testing.Platform"}}"#,
        ),
        ("tests/Bank.Tests/Bank.Tests.csproj", ""),
        ("other/global.json", r#"{"sdk": {"version": "10.0.100"}}"#),
    ]);
    assert_eq!(build_in(&dir).as_deref(), Some("A.slnx"));
    assert_eq!(routed(&dir), Some(("A.slnx".to_string(), ".slnx")));
    assert_eq!(
        build_in(&dir.join("tests/Bank.Tests")).as_deref(),
        Some("Bank.Tests.csproj")
    );
    assert_eq!(build_in(&dir.join("tests")), None);
    let fsharp = tree(&[("Billing.Tests.fsproj", ""), ("Billing.Tests.csproj", "")]);
    assert_eq!(build_in(&fsharp).as_deref(), Some("Billing.Tests.csproj"));
    std::fs::remove_file(fsharp.join("Billing.Tests.csproj")).unwrap();
    assert_eq!(
        routed(&fsharp),
        Some(("Billing.Tests.fsproj".to_string(), ".fsproj"))
    );
    std::fs::remove_dir_all(fsharp).ok();
    assert!(on_testing_platform(&dir.join("tests/Bank.Tests")));
    assert!(!on_testing_platform(&dir.join("other")));
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_project_depends_on_the_library_by_its_package_or_its_project() {
    assert!(depends(
        r#"<PackageReference Include="Proptastic" Version="1.4.0" />"#
    ));
    assert!(depends(
        r#"<ProjectReference Include="../../src/Proptastic/Proptastic.csproj" />"#
    ));
    assert!(depends(
        r#"<ProjectReference Include="..\Proptastic\Proptastic.csproj" />"#
    ));
    assert!(!depends(
        r#"<PackageReference Include="Proptastic.Extras" />"#
    ));
    assert!(depends(
        r#"<PackageReference Include="Proptastic.FSharp" Version="1.4.0" />"#
    ));
    assert!(depends(
        r#"<ProjectReference Include="../../src/Proptastic.FSharp/Proptastic.FSharp.fsproj" />"#
    ));
    assert!(depends(
        r#"<ProjectReference Include="..\Proptastic.FSharp\Proptastic.FSharp.fsproj" />"#
    ));
    assert!(!depends(
        r#"<PackageReference Include="Proptastic.FSharp.Extras" />"#
    ));
    assert!(!depends(r#"<PackageReference Include="xunit.v3" />"#));
}

#[test]
fn each_test_project_with_a_manifest_is_a_module_and_output_is_never_looked_in() {
    let manifest = r#"{"schema":"proptastic.manifest/v1","edition":"csharp","properties":[]}"#;
    let dir = tree(&[
        ("Bank.slnx", ""),
        (
            "global.json",
            r#"{"test": {"runner": "Microsoft.Testing.Platform"}}"#,
        ),
        ("src/Bank/Bank.csproj", ""),
        (
            "src/Bank.Tests/Bank.Tests.csproj",
            r#"<PackageReference Include="xunit.v3" />"#,
        ),
        ("src/Bank.Tests/bin/proptastic/properties.json", manifest),
        ("src/Bank.Tests/bin/Debug/Copy.csproj", ""),
        ("tests/Ledger.Tests/Ledger.Tests.csproj", ""),
        (
            "tests/Ledger.Tests/bin/proptastic/properties.json",
            manifest,
        ),
        (".hidden/Hidden.csproj", ""),
    ]);
    let found: Vec<PathBuf> = projects(&dir)
        .into_iter()
        .map(|project| project.strip_prefix(&dir).unwrap().to_path_buf())
        .collect();
    assert_eq!(
        found,
        [
            PathBuf::from("src/Bank/Bank.csproj"),
            PathBuf::from("src/Bank.Tests/Bank.Tests.csproj"),
            PathBuf::from("tests/Ledger.Tests/Ledger.Tests.csproj"),
        ]
    );
    let dotnet = Dotnet {
        root: dir.clone(),
        build: "Bank.slnx".into(),
        platform: XUNIT_ON_THE_PLATFORM,
        files: None,
    };
    let modules: Vec<PathBuf> = dotnet
        .registered()
        .into_iter()
        .map(|module| module.files)
        .collect();
    assert_eq!(
        modules,
        [
            dir.join("src/Bank.Tests/bin/proptastic"),
            dir.join("tests/Ledger.Tests/bin/proptastic"),
        ]
    );
    assert_eq!(dotnet.files(), dir.join("bin/proptastic"));
    let elsewhere = Dotnet {
        files: Some("out/files".into()),
        ..dotnet
    };
    assert_eq!(elsewhere.files(), dir.join("out/files"));
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_class_is_added_by_its_files_namespace_and_name_when_it_calls_for_all() {
    let before = std::time::SystemTime::now() - std::time::Duration::from_secs(60);
    let dir = tree(&[
        (
            "AccountTests.cs",
            "namespace Bank.Tests;\n\npublic class AccountTests { void K() => ForAll(Integers()); }",
        ),
        (
            "Nested/LedgerTests.cs",
            "namespace Bank.Ledgers\n{\n    class LedgerTests { void K() => ForAll(Integers()); }\n}",
        ),
        ("Plain.cs", "namespace Bank.Tests;\nclass Plain {}"),
        (
            "NoSpace.cs",
            "class NoSpace { void K() => ForAll(Integers()); }",
        ),
        (
            "obj/Generated.cs",
            "namespace X; class Generated { void K() => ForAll(I()); }",
        ),
    ]);
    let module = Module {
        dir: dir.clone(),
        files: dir.join(FILES),
        path: String::new(),
    };
    let dotnet = bank(XUNIT_ON_THE_PLATFORM);
    let added: Vec<String> = dotnet
        .added(&module, before)
        .into_iter()
        .map(|(class, _)| class)
        .collect();
    assert_eq!(
        added,
        [
            "Bank.Ledgers.LedgerTests",
            "Bank.Tests.AccountTests",
            "NoSpace"
        ]
    );
    let later = std::time::SystemTime::now() + std::time::Duration::from_secs(60);
    assert!(dotnet.added(&module, later).is_empty());
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn the_tests_are_compiled_by_building_the_solution() {
    let compile = bank(Platform::VsTest).compile(&[]).unwrap();
    assert_eq!(compile.args, ["build", "Bank.slnx"]);
    assert_eq!(
        bank(Platform::VsTest).test_runtime(&bank_module(), None, Path::new("/")),
        Err("the C# edition has no worker: fuzz searches in its test apps".to_string())
    );
}

fn bank_module() -> Module {
    Module {
        dir: PathBuf::from("/work/bank"),
        files: PathBuf::from("/work/bank/bin/proptastic"),
        path: String::new(),
    }
}

/// A directory holding an executable `dotnet`, as the PATH would.
#[cfg(unix)]
fn with_dotnet() -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let bin = tree(&[("dotnet", "#!/bin/sh\n")]);
    let program = bin.join("dotnet");
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    bin
}

/// `dotnet test` passes a solution's options to each test project, and MSTest's stops at
/// `--filter-method`, so a solution of xUnit v3's and MSTest's tests is selected by `--filter`;
/// a project that runs no tests, the library's own, doesn't count.
#[test]
fn only_a_solution_whose_test_projects_are_all_xunits_selects_by_method() {
    let xunit = r#"<PackageReference Include="xunit.v3" />"#;
    let library = r#"<PackageReference Include="System.Memory" />"#;
    let alone = tree(&[("A/A.csproj", xunit), ("Lib/Lib.csproj", library)]);
    assert!(only_xunit(&alone));
    for other in [
        r#"<PackageReference Include="MSTest" />"#,
        r#"<PackageReference Include="NUnit" />"#,
        r#"<PackageReference Include="TUnit" />"#,
        "<IsTestProject>true</IsTestProject>",
    ] {
        let mixed = tree(&[("A/A.csproj", xunit), ("B/B.csproj", other)]);
        assert!(!only_xunit(&mixed), "{other}");
    }
    assert!(!only_xunit(&tree(&[("Lib/Lib.csproj", library)])));
}

#[cfg(unix)]
#[test]
fn a_solution_is_run_by_the_dotnet_on_the_path_on_its_platform() {
    let bin = with_dotnet();
    let path = bin.display().to_string();
    let xunit = r#"<PackageReference Include="xunit.v3" />"#;
    let dir = tree(&[
        ("Bank.slnx", ""),
        (
            "global.json",
            r#"{"test": {"runner": "Microsoft.Testing.Platform"}}"#,
        ),
        ("tests/Bank.Tests/Bank.Tests.csproj", xunit),
        ("vstest/Bank.Tests.csproj", xunit),
        (
            "mstest/global.json",
            r#"{"test": {"runner": "Microsoft.Testing.Platform"}}"#,
        ),
        (
            "mstest/Bank.Tests.csproj",
            r#"<PackageReference Include="MSTest" />"#,
        ),
    ]);
    std::fs::write(dir.join("vstest/global.json"), "{}").unwrap();
    std::fs::create_dir(dir.join("empty")).unwrap();
    let found = Dotnet::at(&dir, Some(&path), Some("out")).unwrap();
    assert_eq!(found.name(), "dotnet");
    // The MSTest project below it makes the solution's test projects mixed.
    assert_eq!(
        found,
        Dotnet {
            root: dir.clone(),
            build: "Bank.slnx".into(),
            platform: Platform::Testing { xunit: false },
            files: Some("out".into()),
        }
    );
    let xunit_only = Dotnet::at(&dir.join("tests/Bank.Tests"), Some(&path), None).unwrap();
    assert_eq!(xunit_only.platform, XUNIT_ON_THE_PLATFORM);
    let vstest = Dotnet::at(&dir.join("vstest"), Some(&path), None).unwrap();
    assert_eq!(vstest.platform, Platform::VsTest);
    let mstest = Dotnet::at(&dir.join("mstest"), Some(&path), None).unwrap();
    assert_eq!(mstest.platform, Platform::Testing { xunit: false });
    assert_eq!(Dotnet::at(&dir.join("empty"), Some(&path), None), None);
    assert_eq!(Dotnet::at(&dir, Some("/nowhere"), None), None);
    assert_eq!(Dotnet::at(&dir, None, None), None);
    assert!(!library(&dir));
    std::fs::write(
        dir.join("tests/Bank.Tests/Bank.Tests.csproj"),
        r#"<PackageReference Include="Proptastic" />"#,
    )
    .unwrap();
    assert!(library(&dir));
    std::fs::remove_dir_all(dir).ok();
    std::fs::remove_dir_all(bin).ok();
}

/// xUnit v3 keeps only the tests both `--filter-method` and `--filter-class` select, and before
/// 4.0 refuses `--filter`, so a run of properties and a new class names the class's methods.
#[test]
fn xunit_selects_properties_and_classes_together_by_method() {
    let xunit = Platform::Testing { xunit: true };
    let properties = ["Bank.A.K".to_string()];
    let classes = ["Bank.B".to_string()];
    assert_eq!(
        selection(xunit, &properties, &classes),
        ["--filter-method", "Bank.A.K", "--filter-method", "Bank.B.*"]
    );
    assert_eq!(
        selection(xunit, &properties, &[]),
        ["--filter-method", "Bank.A.K"]
    );
    assert_eq!(
        selection(xunit, &[], &classes),
        ["--filter-method", "Bank.B.*"]
    );
}

#[test]
fn a_class_alone_is_named_as_its_filter_takes_it() {
    assert_eq!(full_name("Bank.Box`1[Int32]"), "Bank.Box<Int32>");
}

#[test]
fn a_term_is_in_the_expression_once() {
    let twice = ["Bank.A.K".to_string(), "Bank.A.K".to_string()];
    assert_eq!(
        selection(
            Platform::VsTest,
            &twice,
            &["Bank.A".into(), "Bank.A".into()]
        ),
        [
            "--filter",
            "FullyQualifiedName=Bank.A.K|FullyQualifiedName~Bank.A."
        ]
    );
}

#[test]
fn a_file_named_only_by_its_ending_or_no_folder_has_no_build() {
    let dir = tree(&[(".csproj", ""), (".slnx", "")]);
    assert_eq!(build_in(&dir), None);
    assert_eq!(build_in(&dir.join("missing")), None);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_project_is_looked_for_six_folders_down_and_no_further() {
    let dir = tree(&[
        ("1/2/3/4/5/6/Deep.csproj", ""),
        ("1/2/3/4/5/6/7/Deeper.csproj", ""),
        ("A/One.csproj", ""),
        ("A/Two.csproj", ""),
        ("A/bin/proptastic/properties.json", "{}"),
    ]);
    let names: Vec<String> = projects(&dir)
        .iter()
        .map(|project| project.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["Deep.csproj", "One.csproj", "Two.csproj"]);
    let dotnet = Dotnet {
        root: dir.clone(),
        ..bank(XUNIT_ON_THE_PLATFORM)
    };
    let modules: Vec<PathBuf> = dotnet.registered().into_iter().map(|m| m.dir).collect();
    assert_eq!(modules, [dir.join("A")], "a folder of two projects, once");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_namespace_is_read_however_its_line_is_laid_out() {
    assert_eq!(namespace("    namespace Bank.Tests;\n"), Some("Bank.Tests"));
    assert_eq!(namespace("namespace Bank{\n}"), Some("Bank"));
    assert_eq!(namespace("namespace Bank\n{"), Some("Bank"));
    assert_eq!(namespace("namespace ;"), None);
    assert_eq!(namespace("class A {}"), None);
}

#[test]
fn a_source_not_changed_since_or_in_a_hidden_folder_isnt_added() {
    let dir = tree(&[
        (
            "Old.cs",
            "namespace Bank; class Old { void K() => ForAll(I()); }",
        ),
        (
            ".hidden/Hidden.cs",
            "namespace Bank; class Hidden { void K() => ForAll(I()); }",
        ),
    ]);
    let since = std::fs::metadata(dir.join("Old.cs"))
        .unwrap()
        .modified()
        .unwrap();
    let module = Module {
        dir: dir.clone(),
        files: dir.join(FILES),
        path: String::new(),
    };
    let before = since - std::time::Duration::from_secs(60);
    let dotnet = bank(XUNIT_ON_THE_PLATFORM);
    let added: Vec<String> = dotnet
        .added(&module, before)
        .into_iter()
        .map(|(class, _)| class)
        .collect();
    assert_eq!(added, ["Bank.Old"]);
    assert!(dotnet.added(&module, since).is_empty());
    std::fs::remove_dir_all(dir).ok();
}

/// A test project's app is its `.dll` under `bin`, the newest of its configurations' and
/// frameworks'; before a build there's none.
#[test]
fn a_test_projects_app_is_its_newest_build() {
    let dir = tree(&[
        ("Bank.Tests.csproj", ""),
        ("bin/Debug/net8.0/Bank.Tests.dll", ""),
        ("bin/Debug/net8.0/Other.dll", ""),
    ]);
    assert_eq!(app(&dir), Some(dir.join("bin/Debug/net8.0/Bank.Tests.dll")));
    let file = std::fs::File::create(dir.join("bin/Release.dll")).unwrap();
    drop(file);
    let later = dir.join("bin/Release/net10.0/Bank.Tests.dll");
    std::fs::create_dir_all(later.parent().unwrap()).unwrap();
    std::fs::write(&later, "").unwrap();
    let earlier = std::time::SystemTime::now() - std::time::Duration::from_secs(60);
    std::fs::File::options()
        .write(true)
        .open(dir.join("bin/Debug/net8.0/Bank.Tests.dll"))
        .unwrap()
        .set_modified(earlier)
        .unwrap();
    assert_eq!(app(&dir), Some(later));
    assert_eq!(app(&tree(&[("Bank.Tests.csproj", "")])), None);
    assert_eq!(app(&tree(&[("README.md", "")])), None);
}

/// The cover tool is where the restore found the library: in its package's `tools/cover`, in
/// the first package folder that has it; or, from the library's source, in its sibling project's
/// build of the app's configuration and framework. A library too old to have it, another
/// package, a project not restored, or restored assets that aren't JSON, have none.
#[test]
fn the_cover_tool_is_where_the_restore_found_the_library() {
    let packages = tree(&[
        ("empty/proptastic/1.4.0/lib/net10.0/Proptastic.dll", ""),
        ("full/proptastic/1.4.0/tools/cover/proptastic-cover.dll", ""),
        ("full/proptastic/1.3.0/lib/net10.0/Proptastic.dll", ""),
    ]);
    let restored = |version: &str| {
        format!(
            r#"{{"libraries": {{"Proptastic.Generators/9.0.0": {{"type": "package", "path": "x"}},
                "Proptastic/{version}": {{"type": "package", "path": "proptastic/{version}"}}}},
              "packageFolders": {{"{}/empty/": {{}}, "{}/full/": {{}}}}}}"#,
            packages.display(),
            packages.display()
        )
    };
    let dir = tree(&[("obj/project.assets.json", &restored("1.4.0"))]);
    let app = dir.join("bin/Debug/net10.0/Bank.Tests.dll");
    assert_eq!(
        cover_tool(&dir, &app),
        Some(packages.join("full/proptastic/1.4.0/tools/cover/proptastic-cover.dll"))
    );
    let old = tree(&[("obj/project.assets.json", &restored("1.3.0"))]);
    assert_eq!(cover_tool(&old, &app), None);
    let source = tree(&[
        (
            "tests/Bank.Tests/obj/project.assets.json",
            r#"{"libraries": {"Proptastic/1.0.0": {"type": "project", "path": "../../src/Proptastic/Proptastic.csproj"}}}"#,
        ),
        (
            "src/Proptastic.Cover/bin/Release/net10.0/proptastic-cover.dll",
            "",
        ),
    ]);
    let tests = source.join("tests/Bank.Tests");
    assert_eq!(
        cover_tool(&tests, &tests.join("bin/Release/net10.0/Bank.Tests.dll")),
        Some(tests.join("../../src/Proptastic.Cover/bin/Release/net10.0/proptastic-cover.dll"))
    );
    assert_eq!(
        cover_tool(&tests, &tests.join("bin/Debug/net10.0/Bank.Tests.dll")),
        None
    );
    let other = tree(&[(
        "obj/project.assets.json",
        r#"{"libraries": {"Proptastic/1.0.0": {"type": "reference", "path": "x"}}}"#,
    )]);
    assert_eq!(cover_tool(&other, &app), None);
    assert_eq!(cover_tool(&tree(&[]), &app), None);
    assert_eq!(
        cover_tool(&tree(&[("obj/project.assets.json", "{")]), &app),
        None
    );
}

/// Restored assets of any other shape name no cover tool, and neither does an app whose folders
/// have no names: each is none, never a panic.
#[test]
fn restored_assets_of_another_shape_name_no_cover_tool() {
    let app = Path::new("/a/bin/Debug/net10.0/Bank.Tests.dll");
    let project =
        r#""Proptastic/1.0.0": {"type": "project", "path": "../src/Proptastic/Proptastic.csproj"}"#;
    for assets in [
        r#"{"libraries": []}"#.to_string(),
        r#"{"libraries": {"Other/1.0.0": {"type": "package", "path": "other/1.0.0"}}}"#.to_string(),
        r#"{"libraries": {"Proptastic/1.0.0": {"type": "package", "path": 1}}}"#.to_string(),
        r#"{"libraries": {"Proptastic/1.0.0": {"type": 1, "path": "x"}}}"#.to_string(),
        r#"{"libraries": {"Proptastic/1.0.0": {"type": "package", "path": "x"}}, "packageFolders": []}"#
            .to_string(),
        r#"{"libraries": {"Proptastic/1.0.0": {"type": "project", "path": "/"}}}"#.to_string(),
    ] {
        let dir = tree(&[("obj/project.assets.json", &assets)]);
        assert_eq!(cover_tool(&dir, app), None, "{assets}");
    }
    let dir = tree(&[(
        "obj/project.assets.json",
        &format!("{{\"libraries\": {{{project}}}}}"),
    )]);
    for app in [
        "",
        "Bank.Tests.dll",
        "/a/../net10.0/Bank.Tests.dll",
        "/a/../Bank.Tests.dll",
    ] {
        assert_eq!(cover_tool(&dir, Path::new(app)), None, "{app}");
    }
}

/// A property alone in its own project's app: by xUnit's own `-method` in xUnit v3's, by the
/// platform's filter in another's.
#[test]
fn a_property_alone_is_selected_as_its_projects_framework_selects() {
    let id = "Bank.AccountTests.KeepsTotal";
    assert_eq!(
        alone(r#"<PackageReference Include="xunit.v3" />"#, id),
        ["-method", "Bank.AccountTests.KeepsTotal"]
    );
    let platform = r#"<PackageReference Include="xunit.v3" />
        <UseMicrosoftTestingPlatformRunner> true </UseMicrosoftTestingPlatformRunner>"#;
    assert_eq!(
        alone(platform, id),
        ["--filter-method", "Bank.AccountTests.KeepsTotal"]
    );
    let not = r#"<PackageReference Include="xunit.v3" />
        <UseMicrosoftTestingPlatformRunner>false</UseMicrosoftTestingPlatformRunner>"#;
    assert_eq!(alone(not, id), ["-method", "Bank.AccountTests.KeepsTotal"]);
    // Only the property's own value counts, not another's before it.
    let other = r#"<IsTestProject>true</IsTestProject><PackageReference Include="xunit.v3" />
        <UseMicrosoftTestingPlatformRunner>false</UseMicrosoftTestingPlatformRunner>"#;
    assert_eq!(
        alone(other, id),
        ["-method", "Bank.AccountTests.KeepsTotal"]
    );
    assert_eq!(
        alone(r#"<PackageReference Include="MSTest" />"#, id),
        [
            "--filter",
            "FullyQualifiedName=Bank.AccountTests.KeepsTotal"
        ]
    );
}

/// A folder's project is its `.csproj`, the first by name, else its `.fsproj`; none in a folder
/// with none, or none.
#[test]
fn a_folders_project_is_its_first_csproj_else_its_fsproj() {
    // Many, made in a shuffled order with the first by name in the middle, so neither the order
    // they were made in nor its reverse, as tmpfs lists them, nor a hash's puts it first.
    let names: Vec<String> = (0..100)
        .map(|number| format!("P{:02}.csproj", (number * 37 + 50) % 100))
        .collect();
    let mut files: Vec<(&str, &str)> = names.iter().map(|name| (name.as_str(), "")).collect();
    files.extend([("Aardvark.fsproj", ""), ("A.txt", "")]);
    let dir = tree(&files);
    assert_eq!(project_in(&dir), Some(dir.join("P00.csproj")));
    assert_eq!(project_in(&tree(&[("A.txt", "")])), None);
    let fsharp = tree(&[("Billing.Tests.fsproj", ""), ("A.txt", "")]);
    assert_eq!(
        project_in(&fsharp),
        Some(fsharp.join("Billing.Tests.fsproj"))
    );
    assert_eq!(project_in(&dir.join("nowhere")), None);
}

/// The `Directory.Build.props` a project imports are read from its folder up, nearest first.
#[test]
fn a_projects_build_props_are_read_from_its_folder_up() {
    let root = std::env::temp_dir().join(format!("pt-props-{}", std::process::id()));
    let tests = root.join("tests/Bank.Tests");
    std::fs::create_dir_all(&tests).unwrap();
    std::fs::write(root.join("Directory.Build.props"), "<Root />").unwrap();
    std::fs::write(root.join("tests/Directory.Build.props"), "<Tests />").unwrap();
    let read = build_props(&tests);
    assert!(read.find("<Tests />").unwrap() < read.find("<Root />").unwrap());
    std::fs::remove_dir_all(root).ok();
}

#[test]
fn a_build_vstest_refuses_says_what_to_put_in_global_json() {
    let said = |line: &str| remedy(&["Determining projects to restore...".into(), line.into()]);
    let refused = "Microsoft.Testing.Platform.MSBuild.targets(395,5): error : Testing with VSTest \
                   target is no longer supported by Microsoft.Testing.Platform on .NET 10 SDK and \
                   later.";
    assert_eq!(
        said(refused),
        "To fix it, say in global.json, beside the solution or above it, that the tests run on \
         Microsoft.Testing.Platform:\n  { \"test\": { \"runner\": \
         \"Microsoft.Testing.Platform\" } }\n"
    );
    assert_eq!(said("error CS1002: ; expected"), "");
    assert_eq!(remedy(&[]), "");
}

#[test]
fn a_build_whose_output_wasnt_kept_says_it_as_an_if_where_a_project_has_the_platform() {
    const ASSETS: &str = "tests/Bank.Tests/obj/project.assets.json";
    let with = |assets: &str, global: &str| {
        let dir = tree(&[
            // The library the tests are for, which never has the platform.
            ("src/Bank/Bank.csproj", "<Project/>"),
            ("tests/Bank.Tests/Bank.Tests.csproj", "<Project/>"),
            (ASSETS, assets),
            ("global.json", global),
        ]);
        let said = likely_remedy(&dir);
        std::fs::remove_dir_all(dir).ok();
        said
    };
    let platform = r#"{"libraries": {"Microsoft.Testing.Platform.MSBuild/2.5.3": {}}}"#;
    let named = r#"{"test": {"runner": "Microsoft.Testing.Platform"}}"#;
    let said = with(platform, "{}");
    assert!(
        said.starts_with(
            "If it says testing with VSTest is no longer supported, say in global.json"
        ),
        "{said}"
    );
    assert_eq!(with(platform, named), "");
    assert_eq!(with(r#"{"libraries": {"xunit/2.9.3": {}}}"#, "{}"), "");
}
