//! The tests here that start a process or wait on the clock: the end-to-end tier, which the
//! unit tier skips (`cargo xtask tiers`).

use super::*;

#[test]
fn a_java_build_is_run_by_its_host() {
    let gradle = tree(&["settings.gradle.kts", "app/src/"]);
    assert_eq!(
        found(&gradle.join("app/src")).unwrap(),
        Project {
            dir: gradle.clone(),
            host: Host::Gradle,
            nextest: false
        }
    );
    let maven = tree(&["pom.xml"]);
    assert_eq!(
        found(&maven).unwrap(),
        Project {
            dir: maven.clone(),
            host: Host::Maven,
            nextest: false
        }
    );
    std::fs::remove_dir_all(gradle).ok();
    std::fs::remove_dir_all(maven).ok();
}

#[test]
fn a_rust_build_with_proptastic_in_its_graph_is_its_workspace() {
    let dir = tree(&["library/src/", "app/tests/"]);
    std::fs::write(
        dir.join("library/Cargo.toml"),
        "[package]\nname = \"proptastic\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .unwrap();
    std::fs::write(dir.join("library/src/lib.rs"), "").unwrap();
    package(&dir.join("app"), "proptastic = { path = \"../library\" }");
    let project = found(&dir.join("app/tests")).unwrap();
    let Host::Cargo(workspace) = &project.host else {
        panic!("a Rust project routed elsewhere");
    };
    assert_eq!(project.dir, dir.join("app"));
    assert_eq!(project.edition(), "rust");
    assert_eq!(workspace.root, dir.join("app"));
    assert!(workspace.proptastic);
    let path = Some(cargo_path());
    let app = dir.join("app").display().to_string();
    let on_cargo = find(&app, None, Some("cargo"), &[], path.as_deref()).unwrap();
    assert_eq!(on_cargo, project);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_rust_build_without_proptastic_says_how_to_add_it() {
    let rust = tree(&[]);
    package(&rust, "");
    let error = found(&rust).unwrap_err();
    assert_eq!(error.code, Code::NoLibrary);
    assert_eq!(
        error.message,
        format!(
            "{0} is a Rust project, by its Cargo.toml, but nothing in it depends on \
                 proptastic, so it has no properties to run. To add it to the package's tests:\n  \
                 cargo add --dev proptastic --manifest-path {0}/Cargo.toml",
            rust.display()
        )
    );
    assert!(
        no_library(&rust, &rust)
            .message
            .ends_with("\n  cargo add --dev proptastic")
    );
    std::fs::remove_dir_all(rust).ok();
}

#[test]
fn a_rust_build_cargo_cant_read_is_said() {
    let rust = tree(&["Cargo.toml"]);
    let dir = rust.display().to_string();
    let broken = found(&rust).unwrap_err();
    assert_eq!(broken.code, Code::Other);
    assert!(
        broken.message.starts_with(&format!(
            "cargo couldn't read {dir}, a Rust project by its Cargo.toml. It said:\nerror:"
        )),
        "{}",
        broken.message
    );
    let no_cargo = find(&dir, None, None, &[], None).unwrap_err();
    assert_eq!(no_cargo.code, Code::Other);
    assert_eq!(
        no_cargo.message,
        format!(
            "{dir} is a Rust project, by its Cargo.toml, and there's no cargo on the PATH to \
                 read it with. Put cargo on the PATH, as rustup installs it, and run again."
        )
    );
    std::fs::remove_dir_all(rust).ok();
}

#[test]
fn an_xcode_project_on_the_library_is_run_by_xcode() {
    let on_library = "XCRemoteSwiftPackageReference \"proptastic-swift\" */ = {";
    let swift = tree(&["Shop.xcodeproj/"]);
    std::fs::write(swift.join("Shop.xcodeproj/project.pbxproj"), on_library).unwrap();
    let xcode = |dir: &PathBuf| Project {
        dir: dir.clone(),
        host: Host::Xcode,
        nextest: false,
    };
    assert_eq!(found(&swift).unwrap(), xcode(&swift));
    assert_eq!(found(&swift).unwrap().edition(), "swift");
    let workspace = tree(&["Shop.xcworkspace/", "Sources/"]);
    assert_eq!(
        found(&workspace.join("Sources")).unwrap(),
        xcode(&workspace)
    );
    let without = tree(&["Shop.xcodeproj/"]);
    std::fs::write(without.join("Shop.xcodeproj/project.pbxproj"), "{}").unwrap();
    let error = found(&without).unwrap_err();
    assert_eq!(error.code, Code::NoLibrary);
    assert_eq!(
        error.message,
        format!(
            "{} is an Xcode project, by its .xcodeproj, but nothing in it depends on proptastic, \
             so it has no properties to run. To add it to the project's tests, in Xcode choose \
             File > Add Package Dependencies, enter \
             https://github.com/proptastic/proptastic-swift.git, and add its Proptastic library \
             to the test target.",
            without.display()
        )
    );
    for dir in [swift, workspace, without] {
        std::fs::remove_dir_all(dir).ok();
    }
}

#[test]
fn a_package_beside_an_xcode_project_is_swiftpms_unless_the_host_says() {
    let on_library = ".product(name: \"Proptastic\", package: \"proptastic-swift\")";
    let both = tree(&["Shop.xcodeproj/"]);
    std::fs::write(both.join("Package.swift"), on_library).unwrap();
    std::fs::write(both.join("Shop.xcodeproj/project.pbxproj"), "{}").unwrap();
    let dir = both.display().to_string();
    assert_eq!(found(&both).unwrap().host, Host::SwiftPM);
    let hosted = find(&dir, None, Some("xcode"), &[], None).unwrap();
    assert_eq!(hosted.host, Host::Xcode);
    let package = tree(&[]);
    std::fs::write(package.join("Package.swift"), on_library).unwrap();
    let alone = find(
        &package.display().to_string(),
        None,
        Some("xcode"),
        &[],
        None,
    );
    assert_eq!(alone.unwrap().host, Host::Xcode);
    // A package that doesn't depend on the library, beside a project that does, is the project's.
    let app = tree(&["Shop.xcodeproj/"]);
    std::fs::write(
        app.join("Package.swift"),
        "let package = Package(name: \"tools\")",
    )
    .unwrap();
    std::fs::write(
        app.join("Shop.xcodeproj/project.pbxproj"),
        "productName = Proptastic;",
    )
    .unwrap();
    assert_eq!(found(&app).unwrap().host, Host::Xcode);
    for dir in [both, package, app] {
        std::fs::remove_dir_all(dir).ok();
    }
}

#[test]
fn a_host_with_no_build_of_its_own_says_what_it_looks_for() {
    let empty = tree(&[]);
    let nowhere = find(&empty.display().to_string(), None, Some("xcode"), &[], None);
    assert!(nowhere.unwrap_err().message.contains(
        "--host=xcode looks for a .xcodeproj, .xcworkspace or Package.swift there or above it"
    ));
    let nowhere = find(
        &empty.display().to_string(),
        None,
        Some("swiftpm"),
        &[],
        None,
    );
    assert!(
        nowhere
            .unwrap_err()
            .message
            .starts_with("there's no Swift package in ")
    );
    std::fs::remove_dir_all(empty).ok();
}

#[test]
fn a_swift_package_on_the_library_is_run_by_swiftpm_and_any_other_waits() {
    let swift = tree(&["Tests/LedgerTests/"]);
    let manifest = ".product(name: \"Proptastic\", package: \"proptastic-swift\")";
    std::fs::write(swift.join("Package.swift"), manifest).unwrap();
    assert_eq!(
        found(&swift.join("Tests/LedgerTests")).unwrap(),
        Project {
            dir: swift.clone(),
            host: Host::SwiftPM,
            nextest: false
        }
    );
    assert_eq!(found(&swift).unwrap().edition(), "swift");
    std::fs::write(
        swift.join("Package.swift"),
        "let package = Package(name: \"shop\")",
    )
    .unwrap();
    let error = found(&swift).unwrap_err();
    assert_eq!(error.code, Code::NoLibrary);
    let elsewhere = format!(" --package-path {}", swift.display());
    assert_eq!(
        error.message,
        format!(
            "{} is a Swift project, by its Package.swift, but nothing in it depends on \
             proptastic, so it has no properties to run. To add it to the package's tests:\n  \
             swift package{elsewhere} add-dependency \
             https://github.com/proptastic/proptastic-swift.git --from 1.2.0\n  swift \
             package{elsewhere} add-target-dependency Proptastic <test target> --package \
             proptastic-swift",
            swift.display()
        ),
        "{}",
        error.message
    );
    std::fs::remove_dir_all(swift).ok();
}

#[test]
fn two_editions_are_the_persons_to_choose() {
    let both = tree(&["pom.xml"]);
    package(&both, "");
    let dir = both.display().to_string();
    let path = Some(cargo_path());
    let error = find(&dir, None, None, &[], path.as_deref()).unwrap_err();
    assert_eq!(error.code, Code::WhichEdition);
    assert!(
        error
            .message
            .ends_with("say which with --edition=java or --edition=rust")
    );
    assert_eq!(
        find(&dir, Some("java"), None, &[], path.as_deref()).unwrap(),
        Project {
            dir: both.clone(),
            host: Host::Maven,
            nextest: false
        }
    );
    assert_eq!(
        find(&dir, Some("rust"), None, &[], path.as_deref())
            .unwrap_err()
            .code,
        Code::NoLibrary
    );
    std::fs::remove_dir_all(both).ok();
}

#[test]
fn no_build_or_no_directory_is_said_with_what_to_type() {
    let empty = tree(&["shop/"]);
    let dir = empty.display().to_string();
    let error = find(&dir, None, None, &args(&format!("run {dir}")), None).unwrap_err();
    assert_eq!(error.code, Code::NoProject);
    assert_eq!(
        error.message,
        format!(
            "there's no project in {dir} for proptastic to run.\nIt looked in {dir} and every \
                 directory above it, for build.gradle(.kts), settings.gradle(.kts), pom.xml, \
                 Cargo.toml, Package.swift, .xcodeproj, .xcworkspace, .slnx, .sln, .csproj or \
                 .fsproj.\nGo to your project, or name its directory:\n  proptastic run <project \
                 directory>"
        )
    );
    assert_eq!(
        find(&dir, Some("java"), None, &[], None).unwrap_err().code,
        Code::NoProject
    );
    let typo = format!("{dir}/sohp");
    let missing = find(&typo, None, None, &args(&format!("run {typo}")), None).unwrap_err();
    assert_eq!(missing.code, Code::NoDirectory);
    assert_eq!(
        missing.message,
        format!(
            "there's no directory {typo}. There's a directory called shop.\n  proptastic run {dir}/shop"
        )
    );
    // A relative one is said with where it was looked for.
    let relative = "no-such-project-sohp";
    let missing = find(relative, None, None, &[], None).unwrap_err();
    let cwd = std::env::current_dir().unwrap();
    assert_eq!(
        missing.message,
        format!("there's no directory {relative} in {}.", cwd.display())
    );
    // And beside what's there: `src` is in the crate's directory, where its tests run.
    let missing = find("scr", None, None, &args("run scr"), None).unwrap_err();
    assert!(
        missing
            .message
            .ends_with(" There's a directory called src.\n  proptastic run src"),
        "{}",
        missing.message
    );
    std::fs::remove_dir_all(empty).ok();
}

#[test]
fn an_edition_named_reads_its_own_builds_alone() {
    let gradle = tree(&["settings.gradle.kts"]);
    let dir = gradle.display().to_string();
    let rust = find(
        &dir,
        Some("rust"),
        None,
        &args(&format!("fuzz {dir}")),
        None,
    )
    .unwrap_err();
    assert_eq!(rust.code, Code::NoProject);
    assert_eq!(
        rust.message,
        format!(
            "there's no Rust project in {dir} for proptastic to run: --edition=rust looks for \
                 a Cargo.toml there or above it.\nGo to your project, or name its directory:\n  \
                 proptastic fuzz <project directory> --edition=rust"
        )
    );
    let swift_only = tree(&["Package.swift"]);
    let swift_only_dir = swift_only.display().to_string();
    assert_eq!(
        find(&swift_only_dir, Some("rust"), None, &[], None)
            .unwrap_err()
            .code,
        Code::NoProject
    );
    std::fs::remove_dir_all(swift_only).ok();
    let here = no_edition_project(".", "rust", &[]);
    assert!(here.message.starts_with("there's no Rust project here "));
    assert!(here.message.contains("\n  proptastic run <project"));
    let swift = find(&dir, Some("swift"), None, &[], None).unwrap_err();
    assert_eq!(swift.code, Code::NoProject);
    assert_eq!(
        swift.message,
        format!(
            "there's no Swift project in {dir} for proptastic to run: --edition=swift looks for \
             a Package.swift there or above it.\nGo to your project, or name its directory:\n  \
             proptastic run <project directory> --edition=swift"
        )
    );
    assert_eq!(title(""), "");
    std::fs::remove_dir_all(gradle).ok();
}

#[test]
fn a_host_chooses_its_own_build_beside_another() {
    let both = tree(&["settings.gradle.kts", "pom.xml"]);
    let dir = both.display().to_string();
    let hosted = |host| find(&dir, None, Some(host), &[], None).map(|project| project.host);
    assert_eq!(found(&both).unwrap().host, Host::Gradle);
    assert_eq!(hosted("maven").unwrap(), Host::Maven);
    assert_eq!(hosted("gradle").unwrap(), Host::Gradle);
    assert_eq!(
        find(&dir, Some("java"), Some("maven"), &[], None)
            .unwrap()
            .host,
        Host::Maven
    );
    std::fs::remove_dir_all(both).ok();
}

#[test]
fn a_host_whose_build_isnt_there_says_what_it_looked_for() {
    let gradle = tree(&["settings.gradle.kts"]);
    let dir = gradle.display().to_string();
    let typed = args(&format!("run {dir} --host=cargo"));
    let cargo = find(&dir, None, Some("cargo"), &typed, None).unwrap_err();
    assert_eq!(cargo.code, Code::NoProject);
    assert_eq!(
        cargo.message,
        format!(
            "there's no Rust project in {dir} for proptastic to run: --host=cargo looks for a \
                 Cargo.toml there or above it.\nGo to your project, or name its directory:\n  \
                 proptastic run <project directory> --host=cargo"
        )
    );
    let maven = find(&dir, None, Some("maven"), &[], None).unwrap_err();
    assert!(
        maven.message.starts_with(&format!(
            "there's no Maven build in {dir} for proptastic to run: --host=maven looks for a \
                 pom.xml there or above it."
        )),
        "{}",
        maven.message
    );
    std::fs::remove_dir_all(gradle).ok();
    let pom = tree(&["pom.xml"]);
    let gradle = no_hosted_project(".", "gradle", &[]);
    assert!(
        gradle.message.starts_with(
            "there's no Gradle build here for proptastic to run: --host=gradle looks for \
                 build.gradle(.kts) or settings.gradle(.kts) there or above it."
        ),
        "{}",
        gradle.message
    );
    let pom_dir = pom.display().to_string();
    assert_eq!(
        find(&pom_dir, None, Some("nextest"), &[], None)
            .unwrap_err()
            .code,
        Code::NoProject
    );
    std::fs::remove_dir_all(pom).ok();
}

#[test]
fn a_host_of_another_edition_than_the_one_named_is_refused_with_the_line() {
    let gradle = tree(&["settings.gradle.kts"]);
    let dir = gradle.display().to_string();
    let typed = args(&format!("run {dir} --edition=java --host=cargo"));
    let error = find(&dir, Some("java"), Some("cargo"), &typed, None).unwrap_err();
    assert_eq!(error.code, Code::OptionValue);
    assert_eq!(
        error.message,
        format!(
            "--host=cargo runs the Rust edition's properties, and --edition=java names \
                 Java's: say one of them.\n  proptastic run {dir} --host=cargo"
        )
    );
    let spaced = args(&format!("run --edition rust {dir} --host=maven"));
    let error = find(&dir, Some("rust"), Some("maven"), &spaced, None).unwrap_err();
    assert!(
        error.message.ends_with(&format!(
            "names Rust's: say one of them.\n  proptastic run {dir} --host=maven"
        )),
        "{}",
        error.message
    );
    std::fs::remove_dir_all(gradle).ok();
}

/// `dir`'s C# project `name`, depending on proptastic's C# library.
fn csproj(dir: &Path, name: &str) {
    let project = dir.join(name);
    std::fs::create_dir_all(project.parent().unwrap()).unwrap();
    std::fs::write(project, r#"<PackageReference Include="Proptastic" />"#).unwrap();
}

/// `find` from `dir` with `--edition` and `--host` as given.
fn found_as(dir: &Path, edition: Option<&str>, host: Option<&str>) -> Result<Project, Failure> {
    find(&dir.display().to_string(), edition, host, &[], None)
}

#[test]
fn a_csharp_solution_or_project_is_run_on_dotnet_from_the_nearest() {
    let dir = tree(&["Bank.slnx", "Bank.sln"]);
    csproj(&dir, "tests/Bank.Tests/Bank.Tests.csproj");
    let solution = found_as(&dir, None, None).unwrap();
    assert_eq!(
        (solution.host.clone(), solution.edition()),
        (Host::Dotnet, "csharp")
    );
    assert_eq!(solution.dir, dir);
    let project = found_as(&dir.join("tests/Bank.Tests"), None, None).unwrap();
    assert_eq!(project.dir, dir.join("tests/Bank.Tests"));
    let below = dir.join("tests/Bank.Tests/Accounts");
    std::fs::create_dir_all(&below).unwrap();
    assert_eq!(
        found_as(&below, None, None).unwrap().dir,
        dir.join("tests/Bank.Tests")
    );
    let chosen = found_as(&dir, Some("csharp"), Some("dotnet")).unwrap();
    assert_eq!(chosen.host, Host::Dotnet);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_csharp_build_nearer_than_another_editions_is_chosen_and_one_beside_it_is_asked() {
    let dir = tree(&["build.gradle.kts", "app/Cargo.toml"]);
    csproj(&dir, "tests/Bank.Tests/Bank.Tests.csproj");
    csproj(&dir, "app/App.csproj");
    let nearer = found_as(&dir.join("tests/Bank.Tests"), None, None).unwrap();
    assert_eq!(nearer.host, Host::Dotnet);
    assert_eq!(found_as(&dir, None, None).unwrap().host, Host::Gradle);
    let beside = found_as(&dir.join("app"), None, None).unwrap_err();
    assert_eq!(beside.code, Code::WhichEdition);
    assert_eq!(
        beside.message,
        format!(
            "{} has both Cargo.toml and App.csproj, so either edition could read it: say \
             which with --edition=rust or --edition=csharp",
            dir.join("app").display()
        )
    );
    let csharp = found_as(&dir.join("app"), Some("csharp"), None).unwrap();
    assert_eq!(csharp.host, Host::Dotnet);
    let java = found_as(&dir.join("tests/Bank.Tests"), Some("java"), None).unwrap();
    assert_eq!((java.host, java.dir), (Host::Gradle, dir.clone()));
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_csharp_build_without_the_library_is_told_how_to_add_it() {
    let dir = tree(&["Bank.slnx", "src/Bank/Bank.csproj", "One/One.csproj"]);
    let solution = found_as(&dir, None, None).unwrap_err();
    assert_eq!(solution.code, Code::NoLibrary);
    assert_eq!(
        solution.message,
        format!(
            "{} is a C# solution, by its Bank.slnx, but no project in it depends on \
             Proptastic, so it has no properties to run. To add it to a test project:\n  \
             dotnet add <test project> package Proptastic",
            dir.display()
        )
    );
    let project = found_as(&dir.join("One"), None, None).unwrap_err();
    assert!(
        project
            .message
            .contains("is a C# project, by its One.csproj")
    );
    std::fs::remove_dir_all(dir).ok();
}

/// `dir`'s F# project `name`, depending on proptastic's F# library by `reference`.
fn fsproj(dir: &Path, name: &str, reference: &str) {
    let project = dir.join(name);
    std::fs::create_dir_all(project.parent().unwrap()).unwrap();
    std::fs::write(project, reference).unwrap();
}

#[test]
fn an_fsharp_project_is_run_on_dotnet_from_the_nearest_not_a_solution_above_it() {
    let dir = tree(&["Billing.slnx"]);
    csproj(&dir, "tests/Billing.Tests/Billing.Tests.csproj");
    fsproj(
        &dir,
        "fsharp/Billing.Tests/Billing.Tests.fsproj",
        r#"<PackageReference Include="Proptastic.FSharp" />"#,
    );
    let fsharp = dir.join("fsharp/Billing.Tests");
    let project = found_as(&fsharp, None, None).unwrap();
    assert_eq!((project.host, project.dir), (Host::Dotnet, fsharp.clone()));
    let below = fsharp.join("Bills");
    std::fs::create_dir_all(&below).unwrap();
    assert_eq!(found_as(&below, None, None).unwrap().dir, fsharp);
    assert_eq!(found_as(&dir, None, None).unwrap().dir, dir);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn an_fsharp_solution_depends_on_proptastic_by_its_fsharp_package_or_project() {
    for reference in [
        r#"<PackageReference Include="Proptastic.FSharp" Version="1.4.0" />"#,
        r#"<ProjectReference Include="../../src/Proptastic.FSharp/Proptastic.FSharp.fsproj" />"#,
        r#"<ProjectReference Include="..\..\src\Proptastic.FSharp\Proptastic.FSharp.fsproj" />"#,
    ] {
        let dir = tree(&["Billing.slnx"]);
        fsproj(&dir, "Billing.Tests/Billing.Tests.fsproj", reference);
        let solution = found_as(&dir, None, None).unwrap();
        assert_eq!(
            (solution.edition(), solution.host, solution.dir),
            ("csharp", Host::Dotnet, dir.clone()),
            "{reference}"
        );
        std::fs::remove_dir_all(dir).ok();
    }
}

#[test]
fn an_fsharp_build_without_the_library_is_told_to_add_its_fsharp_package() {
    let dir = tree(&["Billing.slnx"]);
    fsproj(&dir, "Billing.Tests/Billing.Tests.fsproj", "<Project />");
    let solution = found_as(&dir, None, None).unwrap_err();
    assert_eq!(solution.code, Code::NoLibrary);
    assert_eq!(
        solution.message,
        format!(
            "{} is an F# solution, by its Billing.slnx, but no project in it depends on \
             Proptastic.FSharp, so it has no properties to run. To add it to a test project:\n  \
             dotnet add <test project> package Proptastic.FSharp",
            dir.display()
        )
    );
    let project = found_as(&dir.join("Billing.Tests"), None, None).unwrap_err();
    assert!(
        project
            .message
            .contains("is an F# project, by its Billing.Tests.fsproj"),
        "{}",
        project.message
    );
    // A solution with a C# project too is told to add the C# package.
    std::fs::create_dir_all(dir.join("Billing")).unwrap();
    std::fs::write(dir.join("Billing/Billing.csproj"), "<Project />").unwrap();
    let mixed = found_as(&dir, None, None).unwrap_err();
    assert!(
        mixed.message.contains(
            "is a C# solution, by its Billing.slnx, but no project in it depends on \
                       Proptastic,"
        ),
        "{}",
        mixed.message
    );
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn no_csharp_build_is_said_with_what_was_looked_for() {
    let dir = tree(&["empty/"]);
    let edition = found_as(&dir, Some("csharp"), None).unwrap_err();
    assert_eq!(edition.code, Code::NoProject);
    assert!(
        edition.message.contains("there's no C# project in ")
            && edition
                .message
                .contains("--edition=csharp looks for a .slnx, .sln, .csproj or .fsproj"),
        "{}",
        edition.message
    );
    let host = found_as(&dir, None, Some("dotnet")).unwrap_err();
    assert!(
        host.message
            .contains("there's no C# or F# solution or project in ")
            && host
                .message
                .contains("--host=dotnet looks for a .slnx, .sln, .csproj or .fsproj"),
        "{}",
        host.message
    );
    let wrong = found_as(&dir, Some("java"), Some("dotnet")).unwrap_err();
    assert_eq!(wrong.code, Code::OptionValue);
    assert!(
        wrong.message.contains("runs the C# edition's properties"),
        "{}",
        wrong.message
    );
    std::fs::remove_dir_all(dir).ok();
}
