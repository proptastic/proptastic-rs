//! The tests here that start a process or wait on the clock: the end-to-end tier, which the
//! unit tier skips (`cargo xtask tiers`).

use super::*;

#[test]
fn tlc_dumps_the_graph_the_java_edition_committed() {
    let Some(tlc) = tlc::for_tests() else {
        return;
    };
    let models = copied(&["Counter"]);
    let place = place(&models.path, Some(tlc.clone()));
    let work = Work::new().unwrap();
    let [followed, graph] = counter_modules();
    let dot = dump(&place, &tlc, "Counter", [&followed, &graph], &work.path)
        .unwrap()
        .unwrap();
    assert!(same(&dot, &fixture().join("tla/Counter.dot")));
}

#[cfg(unix)]
#[test]
fn building_writes_each_graph_and_checking_finds_one_that_drifted() {
    let models = copied(&["Counter"]);
    let tla = models.path.join("tla");
    let committed = tla.join("Counter.dot");
    std::fs::write(&committed, "stale").unwrap();
    let (_bin, java) = dumping(&fixture().join("tla/Counter.dot"));
    let place = Place {
        java,
        ..place(&models.path, Some("tla2tools.jar".into()))
    };
    assert_eq!(
        checked(&place).unwrap_err(),
        format!(
            "proptastic: {} isn't the graph TLC dumps from the spec: proptastic::models::build() \
             writes it again, to commit",
            committed.display()
        )
    );
    let said = built(&place, &no_lake()).unwrap();
    assert_eq!(said, [format!("proptastic: wrote {}", committed.display())]);
    assert!(same(&committed, &fixture().join("tla/Counter.dot")));
    assert_eq!(checked(&place), Ok(()));
    // A second spec that drifted, and both are named.
    std::fs::copy(fixture().join("tla/Counter.tla"), tla.join("Other.tla")).unwrap();
    std::fs::copy(fixture().join("tla/Counter.cfg"), tla.join("Other.cfg")).unwrap();
    std::fs::write(&committed, "stale").unwrap();
    let both = checked(&place).unwrap_err();
    assert!(
        both.ends_with(
            "Other.dot aren't the graphs TLC dumps from the spec: proptastic::models::build() \
             writes them again, to commit"
        ),
        "{both}"
    );
    assert!(both.contains("Counter.dot, "), "{both}");
}

#[cfg(unix)]
#[test]
fn a_spec_too_big_for_a_graph_has_none() {
    let models = copied(&["BigCounter"]);
    let tla = models.path.join("tla");
    let committed = tla.join("BigCounter.dot");
    std::fs::write(&committed, "old").unwrap();
    let (_bin, java) = java("echo 'Error: Invariant FollowedStates is violated.'; exit 12");
    let place = Place {
        java,
        ..place(&models.path, Some("tla2tools.jar".into()))
    };
    assert!(checked(&place).is_err());
    let said = built(&place, &no_lake()).unwrap();
    assert_eq!(
        said,
        [
            format!("proptastic: deleted {}", committed.display()),
            format!(
                "proptastic: {} has more than 10,000 states, too many for a graph worth \
                 committing, so none is written: a test follows it by TLC traces",
                tla.join("BigCounter.tla").display()
            ),
        ]
    );
    assert!(!committed.exists());
    assert_eq!(checked(&place), Ok(()));
    assert_eq!(built(&place, &no_lake()).unwrap().len(), 1);
}

#[cfg(unix)]
#[test]
fn what_tlc_is_given_is_the_module_followed_writes_and_the_spec_s_directory() {
    let models = copied(&["Counter"]);
    let (_bin, java) = java("echo \"$@\"; cat CounterGraph.cfg; exit 3");
    let place = Place {
        java,
        ..place(&models.path, Some("tla2tools.jar".into()))
    };
    let work = Work::new().unwrap();
    let refused = dumped(&place, "Counter", &work.path).unwrap_err();
    let tla = absolute(&models.path.join("tla"));
    let jar = absolute(Path::new("tla2tools.jar"));
    let given = format!(
        "-Djava.io.tmpdir={} -DTLA-Library={} -cp {} tlc2.TLC -deadlock -workers 1 -fp 1 -metadir \
         {} -config CounterGraph.cfg -dump dot,actionlabels {} CounterGraph",
        absolute(&work.path).display(),
        tla.display(),
        jar.display(),
        work.path.join("states").display(),
        work.path.join("Counter").display()
    );
    assert!(
        refused.ends_with(&format!(
            "(exit 3), so its graph wasn't dumped:\n{given}\nCONSTANT Max = 8\nINIT \
             FollowedInit\nNEXT FollowedNext\nINVARIANT FollowedStates"
        )),
        "{refused}"
    );
}

#[test]
fn a_spec_that_can_t_be_followed_or_read_or_checked_without_tlc_is_refused() {
    let models = copied(&[]);
    let tla = models.path.join("tla");
    std::fs::write(tla.join("Odd.tla"), "VARIABLE x\n").unwrap();
    std::fs::write(tla.join("Odd.cfg"), "INIT Init\nNEXT Next\n").unwrap();
    let work = Work::new().unwrap();
    let with_tlc = place(&models.path, Some("tla2tools.jar".into()));
    assert_eq!(
        dumped(&with_tlc, "Odd", &work.path).unwrap_err(),
        format!(
            "proptastic: {}.tla can't be followed: the spec has no MODULE line",
            tla.join("Odd").display()
        )
    );
    let missing = dumped(&with_tlc, "Gone", &work.path).unwrap_err();
    assert!(
        missing.starts_with(&format!(
            "proptastic: couldn't read {}: ",
            tla.join("Gone.tla").display()
        )),
        "{missing}"
    );
    let without = place(&models.path, None);
    let refused = format!(
        "proptastic: set PROPTASTIC_TLC to TLC's tla2tools.jar, to check {}",
        tla.join("Odd.tla").display()
    );
    assert_eq!(built(&without, &no_lake()).unwrap_err(), refused);
    assert_eq!(checked(&without).unwrap_err(), refused);
    // With no specs, there's nothing to check, nor any TLC needed.
    let none = place(&copied(&[]).path, None);
    assert_eq!(built(&none, &no_lake()), Ok(Vec::new()));
    assert_eq!(checked(&none), Ok(()));
}

#[test]
fn without_lake_the_lean_models_aren_t_built_and_it_says_how_to_install_it() {
    let work = Work::new().unwrap();
    assert_eq!(no_lake().built(&work.path), Ok(Vec::new()));
    work.write("lakefile.toml", "name = \"models\"").unwrap();
    assert_eq!(
        no_lake().built(&work.path).unwrap(),
        [format!(
            "proptastic: Lean's lake isn't installed, so the Lean models in {} weren't built: \
             install elan (https://lean-lang.org/install), which installs the Lean its \
             lean-toolchain names. A property that follows one fails until it's built.",
            work.path.display()
        )]
    );
    let lean = Work::new().unwrap();
    lean.write("lakefile.lean", "").unwrap();
    assert_eq!(no_lake().built(&lean.path).unwrap().len(), 1);
}

#[cfg(unix)]
#[test]
fn lake_builds_the_lean_models_and_a_failure_says_what_it_printed() {
    let body = "[ \"$1\" = build ] || exit 9\n[ -f fails ] && { echo broken; exit 1; }\necho built";
    let (bin, lake) = tlc::tests::fake_program("lake", body);
    let lakes = Lake {
        places: vec![PathBuf::from("/nowhere"), bin.path.clone()],
    };
    assert_eq!(lakes.found(), Some(lake));
    let project = Work::new().unwrap();
    project.write("lakefile.toml", "").unwrap();
    assert_eq!(lakes.built(&project.path).unwrap(), ["built"]);
    project.write("fails", "").unwrap();
    assert_eq!(
        lakes.built(&project.path).unwrap_err(),
        format!(
            "proptastic: lake build failed in {} (exit 1):\nbroken",
            project.path.display()
        )
    );
    let models = copied(&[]);
    std::fs::create_dir_all(models.path.join("lean")).unwrap();
    std::fs::write(models.path.join("lean/lakefile.toml"), "").unwrap();
    assert_eq!(
        built(&place(&models.path, None), &lakes).unwrap(),
        ["built"]
    );
}

#[cfg(unix)]
#[test]
fn what_tlc_did_decides_whether_there_s_a_graph() {
    let models = copied(&["Counter"]);
    let with = |java: PathBuf| Place {
        java,
        ..place(&models.path, Some("tla2tools.jar".into()))
    };
    let work = Work::new().unwrap();
    // TLC said it passed, but dumped no graph.
    let (_bin, quiet) = java("echo checked");
    let refused = dumped(&with(quiet), "Counter", &work.path.join("a")).unwrap_err();
    assert_eq!(
        refused,
        "proptastic: TLC couldn't check Counter.tla (exit 0), so its graph wasn't dumped:\nchecked"
    );
    // TLC stopped at the most states a graph is dumped with.
    let (_bin, stopped) = java("echo 'Error: Invariant FollowedStates is violated.'; exit 12");
    assert_eq!(
        dumped(&with(stopped), "Counter", &work.path.join("b")),
        Ok(None)
    );
    // TLC failed: building says so.
    let (_bin, failed) = java("echo broken; exit 1");
    let refused = built(&with(failed), &no_lake()).unwrap_err();
    assert!(
        refused.contains("(exit 1), so its graph wasn't dumped:\nbroken"),
        "{refused}"
    );
    let missing = with(PathBuf::from("/nowhere/java"));
    let refused = built(&missing, &no_lake()).unwrap_err();
    assert!(
        refused.starts_with("couldn't start /nowhere/java: "),
        "{refused}"
    );
    assert!(checked(&missing).is_err());
    // A work directory that can't be made.
    let (_bin, quiet) = java("echo checked");
    std::fs::write(work.path.join("file"), "").unwrap();
    let refused = dumped(&with(quiet), "Counter", &work.path.join("file")).unwrap_err();
    assert!(
        refused.starts_with("proptastic: couldn't write "),
        "{refused}"
    );
    // A spec with no config can't be dumped.
    std::fs::remove_file(models.path.join("tla/Counter.cfg")).unwrap();
    let (_bin, quiet) = java("echo checked");
    let refused = dumped(&with(quiet), "Counter", &work.path.join("c")).unwrap_err();
    assert!(refused.contains("Counter.cfg: "), "{refused}");
}

#[cfg(unix)]
#[test]
fn a_lake_that_fails_or_can_t_run_fails_the_build() {
    let (bin, _) = java("exit 0");
    let lake = bin.path.join("lake");
    std::fs::write(&lake, "not a program").unwrap();
    let lakes = Lake {
        places: vec![bin.path.clone()],
    };
    let project = Work::new().unwrap();
    project.write("lakefile.toml", "").unwrap();
    assert!(lakes.built(&project.path).is_err());
    let models = copied(&[]);
    std::fs::create_dir_all(models.path.join("lean")).unwrap();
    std::fs::write(models.path.join("lean/lakefile.toml"), "").unwrap();
    assert!(built(&place(&models.path, None), &lakes).is_err());
}

#[cfg(unix)]
#[test]
fn a_graph_that_can_t_be_written_beside_its_spec_fails_the_build() {
    // A `java` that dumps an empty graph where TLC is told to.
    let dumps = "while [ \"$1\" != dot,actionlabels ]; do shift; done; : > \"$2.dot\"";
    let (_bin, java) = java(dumps);
    let models = copied(&["Counter"]);
    std::fs::remove_file(models.path.join("tla/Counter.dot")).unwrap();
    std::fs::create_dir(models.path.join("tla/Counter.dot")).unwrap();
    let place = Place {
        java,
        ..place(&models.path, Some("tla2tools.jar".into()))
    };
    let refused = built(&place, &no_lake()).unwrap_err();
    let committed = models.path.join("tla/Counter.dot");
    assert!(
        refused.starts_with(&format!(
            "proptastic: couldn't write {}: ",
            committed.display()
        )),
        "{refused}"
    );
}

#[cfg(unix)]
#[test]
fn tlc_that_fails_after_dumping_a_graph_fails_the_build() {
    let models = copied(&["Counter"]);
    let dumps_then_fails = "while [ \"$1\" != dot,actionlabels ]; do shift; done; : > \"$2.dot\"; \
                            echo broken; exit 1";
    let (_bin, java) = java(dumps_then_fails);
    let place = Place {
        java,
        ..place(&models.path, Some("tla2tools.jar".into()))
    };
    let work = Work::new().unwrap();
    let refused = dumped(&place, "Counter", &work.path).unwrap_err();
    assert!(
        refused.ends_with("(exit 1), so its graph wasn't dumped:\nbroken"),
        "{refused}"
    );
}
