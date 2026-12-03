use super::*;
use crate::Host;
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
    }
}

const MANIFEST: &str = "build/proptastic/properties.json";

#[cfg(unix)]
fn make_executable(file: &Path) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
#[cfg(unix)]
fn a_build_runs_with_its_wrapper_or_sh_when_the_bit_is_lost() {
    let dir = tree(&[("settings.gradle.kts", ""), ("gradlew", "")]);
    let gradle = Gradle::at(&dir, None, None).unwrap();
    let wrapper = dir.join("gradlew").display().to_string();
    assert_eq!(gradle.program, vec!["sh".to_string(), wrapper.clone()]);
    assert!(!gradle.modules);
    make_executable(&dir.join("gradlew"));
    let gradle = Gradle::at(&dir, None, None).unwrap();
    assert_eq!(gradle.program, vec![wrapper]);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
#[cfg(unix)]
fn without_a_wrapper_its_gradle_on_the_path_or_none() {
    let dir = tree(&[("build.gradle.kts", ""), ("bin/gradle", "")]);
    make_executable(&dir.join("bin/gradle"));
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
fn chosen_properties_run_by_their_tests_filters_each_under_its_modules_task() {
    let single = tree(&[("settings.gradle.kts", ""), ("gradlew", "")]);
    let gradle = Gradle::at(&single, None, None).unwrap();
    let root = gradle.module(&single);
    let sort = property("com.example.SortTest", "sortKeepsSize");
    let bank = property("BankTest", "balanceNeverNegative");
    let run = gradle.only(&[(&root, &sort), (&root, &bank)], &[]);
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
