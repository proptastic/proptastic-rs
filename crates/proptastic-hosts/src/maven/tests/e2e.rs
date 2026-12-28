//! The tests here that start a process or wait on the clock: the end-to-end tier, which the
//! unit tier skips (`cargo xtask tiers`).

use super::*;

#[test]
fn a_build_runs_with_its_wrapper_or_maven_on_the_path_or_none() {
    let dir = tree(&[("pom.xml", "<project/>"), ("mvnw", ""), ("bin/mvn", "")]);
    let maven = Maven::at(&dir, None, None).unwrap();
    assert_eq!(
        maven.program.last(),
        Some(&dir.join("mvnw").display().to_string())
    );
    assert!(!maven.failsafe);
    std::fs::remove_file(dir.join("mvnw")).unwrap();
    #[cfg(unix)]
    {
        let mvn = dir.join("bin/mvn");
        script(&mvn, "");
        let path = dir.join("bin").display().to_string();
        let maven = Maven::at(&dir, Some(&path), None).unwrap();
        assert_eq!(maven.program, vec![mvn.display().to_string()]);
    }
    assert_eq!(Maven::at(&dir, Some(""), None), None);
    assert_eq!(Maven::at(&dir, None, None), None);
    std::fs::remove_dir_all(dir).ok();
}

#[cfg(unix)]
#[test]
fn the_test_runtime_is_mavens_test_class_path_and_the_jvm_given() {
    let text = "#!/bin/sh\nfor arg in \"$@\"; do case $arg in -Dmdep.outputFile=*) \
                  out=${arg#-Dmdep.outputFile=};; esac; done\nprintf '/m2/proptastic-0.1.0.jar:/m2/junit.jar' > \"$out\"\n";
    let dir = tree(&[("pom.xml", "<project/>")]);
    script(&dir.join("mvnw"), text);
    let mut maven = Maven::at(&dir, None, None).unwrap();
    let module = Module {
        dir: dir.clone(),
        files: dir.join(FILES),
        path: ".".into(),
    };
    let tests = maven
        .test_runtime(&module, None, Path::new("/jdk/bin/java"))
        .unwrap();
    assert_eq!(tests.java, PathBuf::from("/jdk/bin/java"));
    assert_eq!(
        tests.classpath,
        [
            dir.join("target/test-classes"),
            dir.join("target/classes"),
            PathBuf::from("/m2/proptastic-0.1.0.jar"),
            PathBuf::from("/m2/junit.jar"),
        ]
    );
    assert_eq!(tests.proptastic().as_deref(), Some("0.1.0"));
    let there = std::mem::replace(&mut maven.temp, dir.join("nowhere"));
    let refused = maven.test_runtime(&module, None, Path::new("java"));
    assert!(
        refused
            .unwrap_err()
            .starts_with("couldn't make a temporary directory: ")
    );
    maven.temp = there;
    script(
        &dir.join("mvnw"),
        "#!/bin/sh\necho no dependency plugin\nexit 1\n",
    );
    let failed = maven.test_runtime(&module, None, Path::new("java"));
    assert_eq!(
        failed,
        Err("the build couldn't say its test class path:\nno dependency plugin".to_string())
    );
    script(&dir.join("mvnw"), "#!/bin/sh\nexit 0\n");
    assert!(
        maven
            .test_runtime(&module, None, Path::new("java"))
            .is_err()
    );
}
