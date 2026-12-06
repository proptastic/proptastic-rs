use super::*;
use crate::Host;
#[cfg(unix)]
use crate::script::script;
use proptastic_files::manifest::{Profile, Seeded};

static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// A directory with `files`, each with its text; a name ending `/` is a directory.
fn tree(files: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "proptastic-gradle-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    for (file, text) in files {
        let path = dir.join(file);
        if file.ends_with('/') {
            std::fs::create_dir_all(path).unwrap();
        } else {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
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

const MANIFEST: &str = "build/proptastic/properties.json";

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
            "-q"
        ]
    );
    std::fs::remove_dir_all(single).ok();
    std::fs::remove_dir_all(several).ok();
}

#[test]
fn the_projects_are_read_from_what_the_init_script_prints() {
    let stdout = "> Configure\nproptastic-project\t:\t/work\t\n\
                  proptastic-project\t:app\t/work/applications/app\ttest\n\
                  proptastic-project\t:core\t/work/core\tdocsTest,test\nBUILD SUCCESSFUL\n";
    let read = projects(stdout);
    assert_eq!(read.len(), 3);
    assert_eq!(read[0].tests, Vec::<String>::new());
    assert_eq!(read[1].dir, PathBuf::from("/work/applications/app"));
    assert_eq!(read[2].tests, vec!["docsTest", "test"]);
}

/// A stand-in wrapper that answers the projects' query as Gradle's init script would, for a build
/// whose `:app` is in `applications/app` and whose `:core` has `docsTest`.
#[cfg(unix)]
fn answering(dir: &Path) {
    let text = format!(
        "#!/bin/sh\ncase \"$*\" in *-I*) \
         printf 'proptastic-project\\t:\\t{0}\\t\\n'; \
         printf 'proptastic-project\\t:app\\t{0}/applications/app\\ttest\\n'; \
         printf 'proptastic-project\\t:core\\t{0}/core\\tdocsTest,test\\n';; esac\n",
        dir.display()
    );
    script(&dir.join("gradlew"), &text);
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
    assert_eq!(gradle.everything(&[]).args, vec!["test", "--rerun"]);
    gradle.ask();
    assert_eq!(gradle.projects.as_ref().map(Vec::len), Some(3));
    let paths: Vec<String> = gradle.registered().into_iter().map(|m| m.path).collect();
    assert_eq!(paths, vec![":app", ":core"]);
    assert_eq!(
        gradle.everything(&[]).args,
        vec!["test", "--rerun", "docsTest", "--rerun"]
    );
    let app = Gradle::at(&dir.join("applications/app"), None, None).map(|mut app| {
        app.ask();
        app.test_tasks()
    });
    assert_eq!(app, Some(vec!["test".to_string()]));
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
         :core:docsTest --rerun --tests core.DocsProperties.docsHold"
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
fn a_version_is_read_as_gradle_writes_it() {
    assert_eq!(version("7.6"), Some((7, 6)));
    assert_eq!(version("8.10.2-bin.zip"), Some((8, 10)));
    assert_eq!(version("9.1.0-rc-1-bin.zip"), Some((9, 1)));
    assert_eq!(version("9-bin.zip"), Some((9, 0)));
    assert_eq!(version("x"), None);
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
         DocsProperties"
    );
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn the_sources_changed_are_found_in_order_of_their_set_then_their_file() {
    // A directory is read in the file system's order, which is none: with eight sets of eight
    // sources each, that is the sorted order by chance one time in 8! for each.
    let sources: Vec<String> = (0..8)
        .flat_map(|set| (0..8).map(move |class| format!("src/set{set}/java/p/C{class}.java")))
        .collect();
    let files: Vec<(&str, &str)> = sources
        .iter()
        .map(|source| (source.as_str(), "forAll"))
        .collect();
    let dir = tree(&files);
    let before = std::time::SystemTime::now() - std::time::Duration::from_secs(60);
    let expected: Vec<(String, String)> = (0..8)
        .flat_map(|set| (0..8).map(move |class| (format!("p.C{class}"), format!("set{set}"))))
        .collect();
    assert_eq!(crate::changed(&dir, before), expected);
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
