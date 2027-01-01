use super::*;

use std::io::{Read as _, Write as _};
use std::net::TcpListener;

/// What the stand-in Maven repositories serve as each jar.
const JAR: &[u8] = b"a stand-in jar\n";

/// `JAR`'s SHA-256.
const JAR_SHA256: &str = "847b327a19c520c416b6e615d0ac80b4f2554a2cce12828736abfb0d89e6be48";

const PINNED: &[Pin] = &[Pin {
    artifact: "proptastic-agent",
    version: "1.0.0",
    sha256: JAR_SHA256,
}];

/// A directory of its own for the test `name`, empty.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("proptastic-jars-{}-{name}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A Maven repository in `dir/remote` with the agent's 1.0.0 jar as `bytes`, its jars looked for
/// in `dir/m2` and kept in `dir/cache`, fetched from `file://` URLs.
fn jars(dir: &Path, bytes: &[u8]) -> Jars<'static> {
    let remote = dir.join("remote");
    let jar = remote.join("io/proptastic/proptastic-agent/1.0.0/proptastic-agent-1.0.0.jar");
    std::fs::create_dir_all(jar.parent().unwrap()).unwrap();
    std::fs::write(jar, bytes).unwrap();
    Jars {
        repository: dir.join("m2"),
        cache: dir.join("cache"),
        remote: format!("file://{}", remote.display()),
        pins: PINNED,
        curl: PathBuf::from("curl"),
    }
}

/// The files `dir` holds, by name.
fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .map_while(Result::ok)
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

/// A stand-in Maven repository over HTTP on a port of its own, answering one request for each of
/// `statuses`, in turn, with that status and `JAR`; its URL, and the last request line it was sent,
/// when it's been asked that often.
fn served(statuses: &'static [&'static str]) -> (String, std::thread::JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/maven2", listener.local_addr().unwrap());
    let server = std::thread::spawn(move || {
        let mut asked = String::new();
        for status in statuses {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0_u8; 4096];
            let read = stream.read(&mut request).unwrap();
            let request = String::from_utf8_lossy(&request[..read]).into_owned();
            let head = format!(
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                JAR.len()
            );
            stream.write_all(head.as_bytes()).unwrap();
            stream.write_all(JAR).unwrap();
            asked = request.lines().next().unwrap_or("").to_string();
        }
        asked
    });
    (url, server)
}

#[test]
fn the_places_are_the_homes_and_maven_centrals() {
    let home = crate::Environment::with(&[("HOME", "/home/ada")]);
    let jars = Jars::of(&home);
    assert_eq!(jars.repository, Path::new("/home/ada/.m2/repository"));
    assert_eq!(jars.cache, Path::new("/home/ada/.cache/proptastic/jars"));
    assert_eq!(jars.remote, "https://repo1.maven.org/maven2");
    assert_eq!(jars.pins.len(), PINS.len());
    assert_eq!(jars.curl, Path::new("curl"));
    let xdg = crate::Environment::with(&[("HOME", "/home/ada"), ("XDG_CACHE_HOME", "/var/cache")]);
    assert_eq!(
        Jars::of(&xdg).cache,
        Path::new("/var/cache/proptastic/jars")
    );
    assert_eq!(
        Jars::of(&crate::Environment::with(&[])).repository,
        Path::new("./.m2/repository")
    );
}

#[test]
fn the_pins_are_the_released_workers() {
    let pinned: Vec<(&str, &str)> = PINS.iter().map(|pin| (pin.artifact, pin.version)).collect();
    assert_eq!(
        pinned,
        [
            ("proptastic-agent", "1.0.0"),
            ("proptastic-fuzz", "1.0.0"),
            ("proptastic-agent", "1.1.0"),
            ("proptastic-fuzz", "1.1.0"),
            ("proptastic-agent", "1.2.0"),
            ("proptastic-fuzz", "1.2.0"),
            ("proptastic-agent", "1.3.0"),
            ("proptastic-fuzz", "1.3.0"),
            ("proptastic-agent", "1.4.0"),
            ("proptastic-fuzz", "1.4.0"),
        ]
    );
    for pin in PINS {
        assert_eq!(pin.sha256.len(), 64, "{pin:?}");
        assert!(
            pin.sha256
                .chars()
                .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c)),
            "{pin:?}"
        );
    }
}

#[test]
fn a_checksum_is_lower_case_hex_of_the_files_bytes() {
    let dir = scratch("sum");
    let file = dir.join("jar");
    std::fs::write(&file, JAR).unwrap();
    assert_eq!(sha256(&file).as_deref(), Some(JAR_SHA256));
    assert_eq!(sha256(&dir.join("absent")), None);
}

/// The tests that start a process or wait on the clock: the end-to-end tier.
mod e2e;
