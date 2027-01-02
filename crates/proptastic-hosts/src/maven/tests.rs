use super::*;
#[cfg(unix)]
use crate::script::script;
use proptastic_files::manifest::{Profile, Seeded};

static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// A directory with `files`, each with its text.
fn tree(files: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "proptastic-maven-{}-{}",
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

fn property(class: &str, method: &str) -> Property {
    Property {
        id: format!("{class}#{method}()"),
        class: class.into(),
        method: method.into(),
        signature: format!("{method}()"),
        key: format!("{class}#{method}()"),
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

const FAILSAFE_POM: &str = "<project><build><plugins><plugin>\
    <artifactId>maven-failsafe-plugin</artifactId></plugin></plugins></build></project>";

#[test]
fn a_module_finds_the_wrapper_and_the_failsafe_of_the_pom_above_it() {
    let dir = tree(&[
        ("pom.xml", FAILSAFE_POM),
        ("mvnw", ""),
        ("core/pom.xml", "<project/>"),
    ]);
    let maven = Maven::at(&dir.join("core"), None, None).unwrap();
    assert_eq!(
        maven.program.last(),
        Some(&dir.join("mvnw").display().to_string())
    );
    assert!(maven.failsafe);
    assert_eq!(maven.module(&dir.join("core")).path, ".");
    let top = Maven::at(&dir, None, None).unwrap();
    assert_eq!(top.module(&dir.join("core")).path, "core");
    assert_eq!(
        top.module(&dir.join("core")).files,
        dir.join("core/target/proptastic")
    );
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn the_modules_registered_are_those_with_a_manifest_under_target() {
    let dir = tree(&[
        ("pom.xml", "<project/>"),
        ("mvnw", ""),
        ("target/proptastic/properties.json", "{}"),
        ("core/target/proptastic/properties.json", "{}"),
        ("app/pom.xml", "<project/>"),
        ("build/proptastic/properties.json", "{}"),
    ]);
    let maven = Maven::at(&dir, None, None).unwrap();
    assert_eq!(maven.name(), "Maven");
    let paths: Vec<String> = maven.registered().into_iter().map(|m| m.path).collect();
    assert_eq!(paths, vec![".", "core"]);
    // What its tests left is read where they're registered, whoever ran them.
    assert_eq!(maven.ran(), maven.registered());
    assert_eq!(maven.homes(), [dir.clone(), dir.join("core")]);
    let core = &maven.registered()[1];
    let sorts = property("com.example.SortTest", "sorts");
    assert_eq!(maven.home(core, &sorts), dir.join("core"));
    assert!(maven.alone(&sorts));
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn the_first_run_is_test_or_verify_with_failsafe() {
    let dir = tree(&[("pom.xml", "<project/>"), ("mvnw", "")]);
    let maven = Maven::at(&dir, None, None).unwrap();
    let run = maven.everything(&["-o".to_string()]);
    assert_eq!(run.args, vec!["test", "-o"]);
    assert_eq!(run.elsewhere, "-f");
    std::fs::write(dir.join("pom.xml"), FAILSAFE_POM).unwrap();
    let maven = Maven::at(&dir, None, None).unwrap();
    assert_eq!(maven.everything(&[]).args, vec!["verify"]);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn several_modules_run_on_past_one_that_fails() {
    let dir = tree(&[
        ("pom.xml", "<project/>"),
        ("mvnw", ""),
        ("core/pom.xml", "<project/>"),
        ("app/pom.xml", "<project/>"),
    ]);
    let maven = Maven::at(&dir, None, None).unwrap();
    assert_eq!(
        maven.everything(&["-o".to_string()]).args,
        ["test", "--fail-at-end", "-o"]
    );
    // From a module with none below it, only its own tests run.
    let inside = Maven::at(&dir.join("core"), None, None).unwrap();
    assert_eq!(inside.everything(&[]).args, ["test"]);
    let (core, app) = (
        maven.module(&dir.join("core")),
        maven.module(&dir.join("app")),
    );
    let sorts = property("com.example.SortTest", "sorts");
    let whole = |module: &Module| Whole {
        module: module.clone(),
        class: "com.example.NewTest".into(),
        task: None,
    };
    let goes_on = |run: Invocation| run.args.contains(&"--fail-at-end".to_string());
    assert!(!goes_on(maven.only(&[(&core, &sorts)], &[], &[])));
    assert!(!goes_on(maven.only(
        &[(&core, &sorts)],
        &[whole(&core)],
        &[]
    )));
    assert!(goes_on(maven.only(
        &[(&core, &sorts), (&app, &sorts)],
        &[],
        &[]
    )));
    assert!(goes_on(maven.only(&[(&core, &sorts)], &[whole(&app)], &[])));
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn chosen_properties_join_methods_by_plus_and_classes_by_commas() {
    let dir = tree(&[("pom.xml", "<project/>"), ("mvnw", "")]);
    let maven = Maven::at(&dir, None, None).unwrap();
    let module = maven.module(&dir);
    let reverses = property("com.example.ListsProperties", "reversesTwice");
    let sorts = property("com.example.ListsProperties", "sortsAsTheJdkDoes");
    let counts = property("com.example.CounterProperties", "counts");
    let run = maven.only(
        &[
            (&module, &reverses),
            (&module, &counts),
            (&module, &sorts),
            (&module, &reverses),
        ],
        &[],
        &["-q".to_string()],
    );
    assert_eq!(
        run.args,
        vec![
            "test",
            "-Dtest=com.example.ListsProperties#reversesTwice+sortsAsTheJdkDoes,\
             com.example.CounterProperties#counts",
            "-Dsurefire.failIfNoSpecifiedTests=false",
            "-q"
        ]
    );
    assert_eq!(
        run.shown(&dir),
        "sh ./mvnw test -Dtest='com.example.ListsProperties#reversesTwice+sortsAsTheJdkDoes,\
         com.example.CounterProperties#counts' -Dsurefire.failIfNoSpecifiedTests=false -q"
    );
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn failsafes_properties_run_under_verify_with_it_test() {
    let dir = tree(&[("pom.xml", FAILSAFE_POM), ("mvnw", "")]);
    let maven = Maven::at(&dir, None, None).unwrap();
    let module = maven.module(&dir);
    let it = property("com.example.ListsIT", "reversesTwiceInTheJar");
    let unit = property("com.example.ListsProperties", "reversesTwice");
    assert!(maven.integration(it.task.as_deref(), &it.class));
    assert!(!maven.integration(unit.task.as_deref(), &unit.class));
    let alone = maven.only(&[(&module, &it)], &[], &[]);
    assert_eq!(
        alone.args,
        vec![
            "verify",
            "-Dtest=!*",
            "-Dsurefire.failIfNoSpecifiedTests=false",
            "-Dit.test=com.example.ListsIT#reversesTwiceInTheJar",
            "-Dit.failIfNoSpecifiedTests=false"
        ]
    );
    let mut said = unit.clone();
    said.task = Some("verify".into());
    assert!(
        maven.integration(said.task.as_deref(), &said.class),
        "the manifest's task wins over the name"
    );
    let mut named = it.clone();
    named.task = Some("test".into());
    assert!(!maven.integration(named.task.as_deref(), &named.class));
    let both = maven.only(&[(&module, &unit), (&module, &it)], &[], &[]);
    assert_eq!(
        both.args[1],
        "-Dtest=com.example.ListsProperties#reversesTwice"
    );
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn classes_with_forall_that_surefire_doesnt_include_are_named() {
    let call = "class X { void p() { forAll(integers()).check(x -> {}); } }";
    let dir = tree(&[
        ("pom.xml", "<project/>"),
        ("mvnw", ""),
        ("src/test/java/com/example/ListsProperties.java", call),
        ("src/test/java/com/example/SortTest.java", call),
        ("src/test/java/com/example/Plain.java", "class Plain {}"),
        ("src/test/java/com/example/Ran.java", call),
        ("core/src/test/java/CoreProperties.java", call),
    ]);
    let maven = Maven::at(&dir, None, None).unwrap();
    assert_eq!(
        maven.not_included(&["com.example.Ran"]),
        vec!["CoreProperties", "com.example.ListsProperties"]
    );
    assert!(!maven.names_its_own());
    std::fs::write(
        dir.join("pom.xml"),
        "<project><includes>\n  <include>**/*Properties.java</include>\n</includes></project>",
    )
    .unwrap();
    std::fs::write(dir.join("core/pom.xml"), "<project/>").unwrap();
    let maven = Maven::at(&dir, None, None).unwrap();
    assert!(maven.not_included(&["com.example.Ran"]).is_empty());
    assert!(maven.names_its_own());
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn an_include_reads_as_surefire_reads_it() {
    assert!(glob(
        "**/*Properties.java",
        "com/example/ListsProperties.java"
    ));
    assert!(glob("**/*Properties.java", "ListsProperties.java"));
    assert!(glob(
        "*Properties.class",
        "com/example/ListsProperties.java"
    ));
    assert!(glob(
        "com/example/?ists*",
        "com/example/ListsProperties.java"
    ));
    assert!(!glob(
        "com/*/Lists*",
        "com/example/deeper/ListsProperties.java"
    ));
    assert!(!glob("**/*Test.java", "com/example/ListsProperties.java"));
    assert_eq!(
        class_file("com.example.Outer$Inner"),
        "com/example/Outer.java"
    );
}

#[test]
fn a_class_run_whole_is_named_alone_beside_the_properties() {
    let dir = tree(&[("pom.xml", FAILSAFE_POM), ("mvnw", "")]);
    let maven = Maven::at(&dir, None, None).unwrap();
    let module = maven.module(&dir);
    let reverses = property("com.example.ListsProperties", "reversesTwice");
    let whole = |class: &str, task: Option<&str>| Whole {
        module: module.clone(),
        class: class.into(),
        task: task.map(str::to_string),
    };
    let run = maven.only(
        &[(&module, &reverses)],
        &[
            whole("com.example.ListsProperties", Some("test")),
            whole("com.example.NewProperties", None),
            whole("com.example.NewIT", None),
        ],
        &[],
    );
    assert_eq!(
        run.args,
        vec![
            "verify",
            "-Dtest=com.example.ListsProperties,com.example.NewProperties",
            "-Dsurefire.failIfNoSpecifiedTests=false",
            "-Dit.test=com.example.NewIT",
            "-Dit.failIfNoSpecifiedTests=false"
        ]
    );
    std::fs::remove_dir_all(dir).ok();
}

/// The tests that start a process or wait on the clock: the end-to-end tier.
mod e2e;
