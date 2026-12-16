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
        display_name: None,
    }
}

const MANIFEST: &str = "build/proptastic/properties.json";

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
fn a_version_is_read_as_gradle_writes_it() {
    assert_eq!(version("7.6"), Some((7, 6)));
    assert_eq!(version("8.10.2-bin.zip"), Some((8, 10)));
    assert_eq!(version("9.1.0-rc-1-bin.zip"), Some((9, 1)));
    assert_eq!(version("9-bin.zip"), Some((9, 0)));
    assert_eq!(version("x"), None);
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

/// The tests that start a process or wait on the clock: the end-to-end tier.
mod e2e;
