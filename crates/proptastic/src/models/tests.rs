use super::*;
use crate::tla::followed::Written;

/// The specs the tests follow, `tests/models`.
fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/models")
}

/// A copy of the fixture's specs named `specs`, and the module they extend, in a directory of
/// its own.
fn copied(specs: &[&str]) -> Work {
    let work = Work::new().unwrap();
    let tla = work.path.join("tla");
    std::fs::create_dir_all(&tla).unwrap();
    for entry in std::fs::read_dir(fixture().join("tla")).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        if specs.contains(&name.as_str()) || name == "Desk" {
            std::fs::copy(&path, tla.join(path.file_name().unwrap())).unwrap();
        }
    }
    work
}

fn place(models: &Path, tlc: Option<PathBuf>) -> Place {
    Place {
        models: models.to_path_buf(),
        tlc,
        java: tlc::java(std::env::var("JAVA_HOME").ok().as_deref()),
    }
}

/// No Lake anywhere.
fn no_lake() -> Lake {
    Lake { places: Vec::new() }
}

/// The modules Java's `Followed` writes for spec Counter, as it wrote them: TLC is given these,
/// so a change to the port is caught by its own tests, not by starting TLC again.
fn counter_modules() -> [Written; 2] {
    let followed = Written {
        name: "CounterFollowed".into(),
        module: "---- MODULE CounterFollowed ----\n\\* Written by proptastic: spec Counter, as \
                 checked for a stateful test.\nEXTENDS Counter\n\nVARIABLE last\n\nFollowedInit \
                 == Init /\\ last = <<\"Init\">>\n\nFollowedNext == ((Increment /\\ last' = \
                 <<\"Increment\">>) \\/ (Reset /\\ last' = <<\"Reset\">>))\n====\n"
            .into(),
        config: "CONSTANT Max = 8\nINIT FollowedInit\nNEXT FollowedNext\n".into(),
        added: true,
        actions: vec!["Increment".into(), "Reset".into()],
    };
    let graph = Written {
        name: "CounterGraph".into(),
        module: "---- MODULE CounterGraph ----\nEXTENDS CounterFollowed\n\nFollowedTLC == \
                 INSTANCE TLC\n\nFollowedStates == FollowedTLC!TLCGet(\"distinct\") <= 10000\n\
                 ====\n"
            .into(),
        config: followed.config.clone() + "INVARIANT FollowedStates\n",
        ..followed.clone()
    };
    [followed, graph]
}

#[test]
fn the_specs_are_those_with_a_config_of_their_own_name() {
    let models = copied(&["Counter", "Reserve", "BigCounter"]);
    let tla = models.path.join("tla");
    std::fs::write(tla.join("Lone.cfg"), "").unwrap();
    assert_eq!(specs(&tla), ["BigCounter", "Counter", "Reserve"]);
    assert!(specs(&tla.join("none")).is_empty());
}

#[test]
fn a_graph_is_the_same_with_its_lines_in_any_order() {
    let work = Work::new().unwrap();
    work.write("a", "1\n2\n").unwrap();
    work.write("b", "2\n1\n").unwrap();
    work.write("c", "1\n3\n").unwrap();
    let at = |name: &str| work.path.join(name);
    assert!(same(&at("a"), &at("b")));
    assert!(!same(&at("a"), &at("c")));
    assert!(!same(&at("a"), &at("none")));
    assert!(!same(&at("none"), &at("a")));
}

#[test]
fn the_place_is_from_the_settings() {
    let mut settings = Settings::from_env().unwrap();
    settings.models = "elsewhere".into();
    settings.tlc = Some("tlc.jar".into());
    let place = Place::of(&settings);
    assert!(
        place.models.ends_with("elsewhere"),
        "{}",
        place.models.display()
    );
    assert_eq!(place.tla(), place.models.join("tla"));
    assert_eq!(place.tlc, Some(PathBuf::from("tlc.jar")));
}

#[test]
fn lake_is_looked_for_on_the_path_then_where_elan_puts_it() {
    let path = std::env::join_paths(["/a", "", "/b"]).unwrap();
    let home = Some(OsString::from("/home/me"));
    let elan = Lake::of(&path, Some("/elan".into()), home.clone());
    let places = |lake: Lake| lake.places;
    assert_eq!(
        places(elan),
        [
            Path::new("/a"),
            Path::new("/b"),
            &Path::new("/elan").join("bin")
        ]
    );
    let homed = Lake::of(&path, Some(OsString::new()), home);
    assert_eq!(
        places(homed)[2],
        Path::new("/home/me").join(".elan").join("bin")
    );
    assert_eq!(
        places(Lake::of(OsStr::new(""), None, None)),
        Vec::<PathBuf>::new()
    );
    let here = Lake::from_env();
    assert!(!here.places.is_empty());
}

/// A `java` of the test's own, a script that runs `body` with the arguments TLC is given.
#[cfg(unix)]
fn java(body: &str) -> (Work, PathBuf) {
    tlc::tests::fake_java(body)
}

/// A `java` that dumps `graph` where TLC is told to dump one, as TLC would.
#[cfg(unix)]
fn dumping(graph: &Path) -> (Work, PathBuf) {
    java(&format!(
        "while [ \"$1\" != dot,actionlabels ]; do shift; done; cp '{}' \"$2.dot\"",
        graph.display()
    ))
}

/// The tests that start a process or wait on the clock: the end-to-end tier.
mod e2e;
