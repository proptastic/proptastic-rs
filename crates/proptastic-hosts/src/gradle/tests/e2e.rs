//! The tests here that start a process or wait on the clock: the end-to-end tier, which the
//! unit tier skips (`cargo xtask tiers`).

use super::*;

#[test]
#[cfg(unix)]
fn a_build_runs_with_its_wrapper_or_sh_when_the_bit_is_lost() {
    let dir = tree(&[("settings.gradle.kts", ""), ("gradlew", "")]);
    let gradle = Gradle::at(&dir, None, None).unwrap();
    let wrapper = dir.join("gradlew").display().to_string();
    assert_eq!(gradle.program, vec!["sh".to_string(), wrapper.clone()]);
    assert!(!gradle.modules);
    script(&dir.join("gradlew"), "");
    let gradle = Gradle::at(&dir, None, None).unwrap();
    assert_eq!(gradle.program, vec![wrapper]);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
#[cfg(unix)]
fn without_a_wrapper_its_gradle_on_the_path_or_none() {
    let dir = tree(&[("build.gradle.kts", ""), ("bin/gradle", "")]);
    script(&dir.join("bin/gradle"), "");
    let path = std::env::join_paths([dir.join("nowhere"), dir.join("bin")]).unwrap();
    let gradle = Gradle::at(&dir, path.to_str(), None).unwrap();
    assert_eq!(
        gradle.program,
        vec![dir.join("bin/gradle").display().to_string()]
    );
    assert_eq!(gradle.root, dir);
    assert_eq!(Gradle::at(&dir, Some(""), None), None);
    assert_eq!(Gradle::at(&dir, None, None), None);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_module_finds_the_wrapper_and_settings_above_it() {
    let dir = tree(&[
        ("settings.gradle.kts", "include(\"core\", \"app:web\")"),
        ("gradlew", ""),
        ("core/build.gradle.kts", ""),
        ("app/web/build.gradle.kts", ""),
    ]);
    let gradle = Gradle::at(&dir.join("app/web"), None, None).unwrap();
    assert_eq!(gradle.root, dir);
    assert!(gradle.modules);
    assert_eq!(
        gradle.program.last(),
        Some(&dir.join("gradlew").display().to_string())
    );
    assert_eq!(gradle.module(&dir.join("app/web")).path, ":app:web");
    assert_eq!(gradle.module(&dir).path, ":");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_wrapper_outside_the_repository_isnt_the_builds() {
    let dir = tree(&[
        ("gradlew", ""),
        ("shop/.git/", ""),
        ("shop/build.gradle", ""),
    ]);
    assert_eq!(Gradle::at(&dir.join("shop"), Some(""), None), None);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn the_modules_registered_are_those_with_a_manifest() {
    let dir = tree(&[
        ("settings.gradle.kts", "include(\"core\", \"app\")"),
        ("gradlew", ""),
        (MANIFEST, "{}"),
        (&format!("core/{MANIFEST}"), "{}"),
        ("app/build.gradle.kts", ""),
        (&format!(".hidden/{MANIFEST}"), "{}"),
        (&format!("core/src/{MANIFEST}"), "{}"),
    ]);
    let gradle = Gradle::at(&dir, None, None).unwrap();
    let paths: Vec<String> = gradle.registered().into_iter().map(|m| m.path).collect();
    assert_eq!(paths, vec![":", ":core"]);
    let core = Gradle::at(&dir.join("core"), None, None).unwrap();
    let registered = core.registered();
    assert_eq!(registered.len(), 1);
    assert_eq!(registered[0].files, dir.join("core/build/proptastic"));
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn proptastic_dir_moves_the_files_relative_to_each_module_or_to_one_place() {
    let dir = tree(&[
        ("settings.gradle", ""),
        ("gradlew", ""),
        ("out-of-tree/properties.json", "{}"),
        ("proptastic-here/properties.json", "{}"),
    ]);
    let relative = Gradle::at(&dir, None, Some("proptastic-here")).unwrap();
    let registered = relative.registered();
    assert_eq!(registered[0].files, dir.join("proptastic-here"));
    let shared = dir.join("out-of-tree").display().to_string();
    let absolute = Gradle::at(&dir, None, Some(&shared)).unwrap();
    let registered = absolute.registered();
    assert_eq!(registered.len(), 1);
    assert_eq!(registered[0].files, dir.join("out-of-tree"));
    let nowhere = dir.join("nowhere").display().to_string();
    assert!(
        Gradle::at(&dir, None, Some(&nowhere))
            .unwrap()
            .registered()
            .is_empty()
    );
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn the_first_run_runs_every_test_forced() {
    let dir = tree(&[("settings.gradle.kts", ""), ("gradlew", "")]);
    let gradle = Gradle::at(&dir, None, None).unwrap();
    let run = gradle.everything(&["--offline".to_string()]);
    assert_eq!(run.args, vec!["test", "--rerun", "--offline"]);
    assert_eq!(run.dir, dir);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn gradle_builds_its_tests_as_it_runs_them_and_owns_every_property() {
    let dir = tree(&[("settings.gradle.kts", ""), ("gradlew", "")]);
    let gradle = Gradle::at(&dir, None, None).unwrap();
    let property = property("com.example.SortTest", "sortKeepsSize");
    assert!(gradle.owns(&property));
    assert_eq!(gradle.build(&[]), None);
    assert_eq!(gradle.built("{}"), Vec::<String>::new());
    assert!(gradle.runs(&property, &[]));
    assert_eq!(gradle.binary(&property), None);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn chosen_properties_run_by_their_tests_filters_each_under_its_modules_task() {
    let single = tree(&[("settings.gradle.kts", ""), ("gradlew", "")]);
    let gradle = Gradle::at(&single, None, None).unwrap();
    let root = gradle.module(&single);
    let sort = property("com.example.SortTest", "sortKeepsSize");
    let bank = property("BankTest", "balanceNeverNegative");
    let run = gradle.only(&[(&root, &sort), (&root, &bank)], &[], &[]);
    assert_eq!(
        run.args.join(" "),
        "test --rerun --tests com.example.SortTest.sortKeepsSize --tests \
         BankTest.balanceNeverNegative"
    );
    let several = tree(&[
        ("settings.gradle.kts", "include(\"core\")"),
        ("gradlew", ""),
    ]);
    let gradle = Gradle::at(&several, None, None).unwrap();
    let (top, core) = (
        gradle.module(&several),
        gradle.module(&several.join("core")),
    );
    let run = gradle.only(
        &[(&core, &sort), (&top, &bank), (&core, &bank)],
        &[],
        &["-q".into()],
    );
    assert_eq!(
        run.args,
        vec![
            ":core:test",
            "--rerun",
            "--tests",
            "com.example.SortTest.sortKeepsSize",
            "--tests",
            "BankTest.balanceNeverNegative",
            ":test",
            "--rerun",
            "--tests",
            "BankTest.balanceNeverNegative",
            "--continue",
            "-q"
        ]
    );
    std::fs::remove_dir_all(single).ok();
    std::fs::remove_dir_all(several).ok();
}

#[test]
#[cfg(unix)]
fn gradle_says_the_paths_and_a_first_run_runs_every_test_task() {
    let dir = tree(&[
        ("settings.gradle.kts", "include(\"core\", \"app\")"),
        ("applications/app/build/proptastic/properties.json", "{}"),
        ("core/build/proptastic/properties.json", "{}"),
    ]);
    answering(&dir);
    let mut gradle = Gradle::at(&dir, None, None).unwrap();
    assert_eq!(
        gradle.module(&dir.join("applications/app")).path,
        ":applications:app"
    );
    // A failure in one module leaves the others to run.
    assert_eq!(
        gradle.everything(&[]).args,
        vec!["test", "--rerun", "--continue"]
    );
    gradle.ask();
    assert_eq!(gradle.projects.as_ref().map(Vec::len), Some(3));
    let paths: Vec<String> = gradle.registered().into_iter().map(|m| m.path).collect();
    assert_eq!(paths, vec![":app", ":core"]);
    assert_eq!(
        gradle.everything(&[]).args,
        vec!["test", "--rerun", "docsTest", "--rerun", "--continue"]
    );
    let app = Gradle::at(&dir.join("applications/app"), None, None).map(|mut app| {
        app.ask();
        app.test_tasks()
    });
    assert_eq!(app, Some(vec!["test".to_string()]));
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_build_of_one_project_runs_on_past_a_task_only_where_it_has_another() {
    let dir = tree(&[("settings.gradle.kts", ""), ("gradlew", "")]);
    let mut gradle = Gradle::at(&dir, None, None).unwrap();
    assert_eq!(gradle.everything(&[]).args, vec!["test", "--rerun"]);
    gradle.projects = Some(vec![Project {
        path: ":".into(),
        dir: gradle.scope.clone(),
        tests: vec!["docsTest".into(), "test".into()],
    }]);
    assert_eq!(
        gradle.everything(&[]).args,
        vec!["test", "--rerun", "docsTest", "--rerun", "--continue"]
    );
    std::fs::remove_dir_all(dir).ok();
}

/// Gradle runs the init script it's given as this person, so no other account may get at it.
#[test]
#[cfg(unix)]
fn each_init_script_is_where_no_one_else_can_write_it() {
    let dir = tree(&[("settings.gradle.kts", ""), ("gradlew", "")]);
    let text = format!(
        "#!/bin/sh\nwhile [ \"$1\" != -I ]; do shift; done\n\
         ls -ld \"${{2%/*}}\" >> '{0}/seen'\n\
         echo \"$2\" >> '{0}/scripts'\n\
         printf 'proptastic-runtime\\ttest\\t/jdk/bin/java\\t/classes\\n'\n",
        dir.display()
    );
    script(&dir.join("gradlew"), &text);
    let mut gradle = Gradle::at(&dir, None, None).unwrap();
    gradle.ask();
    let module = gradle.module(&dir);
    let tests = gradle.test_runtime(&module, None, Path::new("java"));
    assert_eq!(tests.unwrap().java, PathBuf::from("/jdk/bin/java"));
    let seen = std::fs::read_to_string(dir.join("seen")).unwrap();
    assert_eq!(seen.lines().count(), 2);
    assert!(seen.lines().all(|line| line.starts_with("drwx------")));
    let scripts = std::fs::read_to_string(dir.join("scripts")).unwrap();
    assert!(scripts.lines().all(|script| !Path::new(script).exists()));
    gradle.temp = dir.join("nowhere");
    gradle.ask();
    assert_eq!(gradle.projects, None);
    let refused = gradle.test_runtime(&module, None, Path::new("java"));
    assert!(
        refused
            .unwrap_err()
            .starts_with("couldn't make a temporary directory: ")
    );
    std::fs::remove_dir_all(dir).ok();
}

#[test]
#[cfg(unix)]
fn a_build_that_cant_say_its_projects_keeps_its_directories_paths() {
    let dir = tree(&[
        ("settings.gradle.kts", "include(\"core\")"),
        ("gradlew", ""),
    ]);
    script(&dir.join("gradlew"), "#!/bin/sh\nexit 1\n");
    let mut gradle = Gradle::at(&dir, None, None).unwrap();
    gradle.ask();
    assert_eq!(gradle.projects, None);
    assert_eq!(gradle.module(&dir.join("core")).path, ":core");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn each_property_runs_under_the_task_that_ran_it() {
    let dir = tree(&[
        ("settings.gradle.kts", "include(\"core\")"),
        ("gradlew", ""),
    ]);
    let gradle = Gradle::at(&dir, None, None).unwrap();
    let core = gradle.module(&dir.join("core"));
    let unit = property("core.SortTest", "holds");
    let mut docs = property("core.DocsProperties", "docsHold");
    docs.task = Some("docsTest".into());
    let mut more = property("core.SortTest", "sorts");
    more.task = Some("test".into());
    let run = gradle.only(&[(&core, &unit), (&core, &docs), (&core, &more)], &[], &[]);
    assert_eq!(
        run.args.join(" "),
        ":core:test --rerun --tests core.SortTest.holds --tests core.SortTest.sorts \
         :core:docsTest --rerun --tests core.DocsProperties.docsHold --continue"
    );
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_gradle_older_than_7_6_reruns_every_task() {
    let dir = tree(&[
        ("settings.gradle", ""),
        ("gradlew", ""),
        (
            "gradle/wrapper/gradle-wrapper.properties",
            "distributionUrl=https\\://services.gradle.org/distributions/gradle-7.3-all.zip\n",
        ),
    ]);
    let gradle = Gradle::at(&dir, None, None).unwrap();
    assert_eq!(gradle.version, Some((7, 3)));
    assert!(!gradle.reruns());
    let root = gradle.module(&dir);
    let sort = property("SortTest", "holds");
    assert_eq!(
        gradle.only(&[(&root, &sort)], &[], &[]).args,
        vec!["test", "--tests", "SortTest.holds", "--rerun-tasks"]
    );
    assert_eq!(gradle.everything(&[]).args, vec!["test", "--rerun-tasks"]);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
#[cfg(unix)]
fn gradle_on_the_path_says_its_version() {
    let dir = tree(&[("build.gradle", ""), ("bin/gradle", "")]);
    script(
        &dir.join("bin/gradle"),
        "#!/bin/sh\necho\necho ------------\necho Gradle 7.5.1\n",
    );
    let path = dir.join("bin").display().to_string();
    let gradle = Gradle::at(&dir, Some(&path), None).unwrap();
    assert_eq!(gradle.version, Some((7, 5)));
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_class_run_whole_goes_under_its_task_beside_the_properties() {
    let dir = tree(&[("settings.gradle.kts", ""), ("gradlew", "")]);
    let gradle = Gradle::at(&dir, None, None).unwrap();
    let root = gradle.module(&dir);
    let sort = property("SortTest", "holds");
    let whole = crate::Whole {
        module: root.clone(),
        class: "DocsProperties".into(),
        task: Some("docsTest".into()),
    };
    let added = crate::Whole {
        module: root.clone(),
        class: "SortTest".into(),
        task: None,
    };
    assert_eq!(
        gradle
            .only(&[(&root, &sort)], &[whole, added], &[])
            .args
            .join(" "),
        "test --rerun --tests SortTest.holds --tests SortTest docsTest --rerun --tests \
         DocsProperties --continue"
    );
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn the_sources_changed_since_a_time_that_call_forall_are_found_by_class_and_set() {
    let dir = tree(&[
        ("src/main/java/a/Sort.java", "forAll"),
        ("src/test/java/a/SortTest.java", "forAll(x)"),
        ("src/test/java/a/Plain.java", "class Plain {}"),
        ("src/docsTest/kotlin/b/Docs.kt", "forAll(y)"),
    ]);
    let before = std::time::SystemTime::now() - std::time::Duration::from_secs(60);
    let found = crate::changed(&dir, before);
    assert_eq!(
        found,
        vec![
            ("b.Docs".to_string(), "docsTest".to_string()),
            ("a.SortTest".to_string(), "test".to_string())
        ]
    );
    let after = std::time::SystemTime::now() + std::time::Duration::from_secs(60);
    assert!(crate::changed(&dir, after).is_empty());
    assert!(crate::changed(&dir.join("nowhere"), before).is_empty());
    std::fs::write(dir.join("settings.gradle.kts"), "").unwrap();
    std::fs::write(dir.join("gradlew"), "").unwrap();
    let gradle = Gradle::at(&dir, None, None).unwrap();
    let module = crate::Module {
        dir: dir.clone(),
        files: dir.join("build/proptastic"),
        path: ":".to_string(),
    };
    assert_eq!(gradle.added(&module, before), found);
    std::fs::remove_dir_all(dir).ok();
}
