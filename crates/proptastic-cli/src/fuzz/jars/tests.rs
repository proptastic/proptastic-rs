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

/// A stand-in Maven repository over HTTP on a port of its own, answering one request with
/// `status` and `JAR`; its URL, and the request line it was sent, when it's been asked.
fn served(status: &'static str) -> (String, std::thread::JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/maven2", listener.local_addr().unwrap());
    let server = std::thread::spawn(move || {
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
        request.lines().next().unwrap_or("").to_string()
    });
    (url, server)
}

#[test]
fn the_local_repositorys_jar_is_used_as_it_is() {
    let dir = scratch("installed");
    let jars = Jars {
        remote: "http://127.0.0.1:1/unused".to_string(),
        ..jars(&dir, JAR)
    };
    let installed = dir.join("m2/io/proptastic/proptastic-agent/1.0.0/proptastic-agent-1.0.0.jar");
    std::fs::create_dir_all(installed.parent().unwrap()).unwrap();
    std::fs::write(&installed, "built here, not the pinned bytes").unwrap();
    assert_eq!(jars.find("proptastic-agent", "1.0.0"), Ok(installed));
    assert!(names(&dir.join("cache")).is_empty(), "nothing fetched");
}

#[test]
fn a_pinned_jar_is_fetched_into_the_cache_and_used_from_there() {
    let dir = scratch("fetched");
    let jars = jars(&dir, JAR);
    let cached = dir.join("cache/proptastic-agent-1.0.0.jar");
    assert_eq!(jars.find("proptastic-agent", "1.0.0"), Ok(cached.clone()));
    assert_eq!(std::fs::read(&cached).unwrap(), JAR);
    assert_eq!(names(&dir.join("cache")), ["proptastic-agent-1.0.0.jar"]);
    std::fs::remove_dir_all(dir.join("remote")).unwrap();
    assert_eq!(
        jars.find("proptastic-agent", "1.0.0"),
        Ok(cached),
        "the cache's, with the repository gone"
    );
}

#[test]
fn a_cached_jar_that_isnt_the_pinned_one_is_fetched_again() {
    let dir = scratch("tampered");
    let jars = jars(&dir, JAR);
    let cached = dir.join("cache/proptastic-agent-1.0.0.jar");
    std::fs::create_dir_all(cached.parent().unwrap()).unwrap();
    std::fs::write(&cached, "changed since").unwrap();
    assert_eq!(jars.find("proptastic-agent", "1.0.0"), Ok(cached.clone()));
    assert_eq!(std::fs::read(&cached).unwrap(), JAR);
}

#[test]
fn a_jar_whose_checksum_isnt_the_pinned_one_is_refused_and_not_kept() {
    let dir = scratch("mismatch");
    let jars = jars(&dir, b"someone else's jar\n");
    let url = format!(
        "{}/io/proptastic/proptastic-agent/1.0.0/proptastic-agent-1.0.0.jar",
        jars.remote
    );
    let sum =
        sha256(&dir.join("remote/io/proptastic/proptastic-agent/1.0.0/proptastic-agent-1.0.0.jar"))
            .unwrap();
    assert_ne!(sum, JAR_SHA256);
    assert_eq!(
        jars.find("proptastic-agent", "1.0.0"),
        Err(format!(
            "proptastic-agent 1.0.0 isn't in {}, and {url} isn't the jar this proptastic knows: \
             its SHA-256 is {sum}, not {JAR_SHA256}",
            dir.join("m2").display()
        ))
    );
    assert!(
        names(&dir.join("cache")).is_empty(),
        "neither kept nor left part-written"
    );
}

#[test]
fn a_version_with_no_pin_is_never_fetched() {
    let dir = scratch("unpinned");
    let jars = jars(&dir, JAR);
    let repository = dir.join("m2");
    assert_eq!(
        jars.find("proptastic-agent", "0.1.0"),
        Err(format!(
            "proptastic-agent 0.1.0 isn't in {}, and this proptastic fetches only 1.0.0 from Maven \
             Central",
            repository.display()
        ))
    );
    assert_eq!(
        jars.find("proptastic-fuzz", "1.0.0"),
        Err(format!(
            "proptastic-fuzz 1.0.0 isn't in {}, and this proptastic fetches only no version of it \
             from Maven Central",
            repository.display()
        ))
    );
    let two = Jars {
        pins: &[
            Pin {
                version: "1.0.0",
                ..PINNED[0]
            },
            Pin {
                version: "1.0.1",
                ..PINNED[0]
            },
        ],
        ..jars
    };
    assert!(
        two.find("proptastic-agent", "0.1.0")
            .unwrap_err()
            .ends_with("fetches only 1.0.0, 1.0.1 from Maven Central")
    );
    assert!(!dir.join("cache").exists(), "nothing fetched");
}

#[test]
fn a_jar_is_fetched_over_http_from_the_repositorys_path() {
    let dir = scratch("http");
    let (url, server) = served("200 OK");
    let jars = Jars {
        remote: url,
        ..jars(&dir, b"")
    };
    let cached = dir.join("cache/proptastic-agent-1.0.0.jar");
    assert_eq!(jars.find("proptastic-agent", "1.0.0"), Ok(cached.clone()));
    assert_eq!(
        server.join().unwrap(),
        "GET /maven2/io/proptastic/proptastic-agent/1.0.0/proptastic-agent-1.0.0.jar HTTP/1.1"
    );
    assert_eq!(std::fs::read(cached).unwrap(), JAR);
}

#[test]
fn a_repository_without_the_jar_is_said_in_curls_words() {
    let dir = scratch("missing");
    let (url, server) = served("404 Not Found");
    let jars = Jars {
        remote: url,
        ..jars(&dir, b"")
    };
    let why = jars.find("proptastic-agent", "1.0.0").unwrap_err();
    server.join().unwrap();
    assert!(
        why.starts_with(&format!(
            "proptastic-agent 1.0.0 isn't in {}, and fetching it from Maven Central failed: curl: \
             (22) ",
            dir.join("m2").display()
        )),
        "{why}"
    );
    assert!(why.contains("404"), "{why}");
    assert!(names(&dir.join("cache")).is_empty(), "nothing kept: {why}");
}

#[test]
fn no_network_is_said_in_curls_words() {
    let dir = scratch("offline");
    let closed = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = closed.local_addr().unwrap().port();
    drop(closed);
    let jars = Jars {
        remote: format!("http://127.0.0.1:{port}/maven2"),
        ..jars(&dir, b"")
    };
    let why = jars.find("proptastic-agent", "1.0.0").unwrap_err();
    assert!(
        why.contains(", and fetching it from Maven Central failed: curl: (7) "),
        "{why}"
    );
    assert!(names(&dir.join("cache")).is_empty(), "nothing kept: {why}");
}

#[test]
fn no_curl_is_said() {
    let dir = scratch("no-curl");
    let jars = Jars {
        curl: dir.join("no-such-curl"),
        ..jars(&dir, JAR)
    };
    let why = jars.find("proptastic-agent", "1.0.0").unwrap_err();
    assert!(
        why.contains(", and curl, which fetches it from Maven Central, can't run: "),
        "{why}"
    );
    assert!(names(&dir.join("cache")).is_empty(), "nothing kept: {why}");
}

#[test]
fn a_cache_that_cant_be_made_is_said() {
    let dir = scratch("no-cache");
    std::fs::write(dir.join("file"), "").unwrap();
    let jars = Jars {
        cache: dir.join("file/cache"),
        ..jars(&dir, JAR)
    };
    let why = jars.find("proptastic-agent", "1.0.0").unwrap_err();
    assert!(
        why.contains(&format!(
            ", and its cache {} can't be made: ",
            dir.join("file/cache").display()
        )),
        "{why}"
    );
}

#[test]
fn the_places_are_the_homes_and_maven_centrals() {
    let home = crate::Environment::with(&[("HOME", "/home/ada")]);
    let jars = Jars::of(&home);
    assert_eq!(jars.repository, Path::new("/home/ada/.m2/repository"));
    assert_eq!(jars.cache, Path::new("/home/ada/.cache/proptastic/jars"));
    assert_eq!(jars.remote, "https://repo1.maven.org/maven2");
    assert_eq!(jars.pins.len(), 2);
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
        [("proptastic-agent", "1.0.0"), ("proptastic-fuzz", "1.0.0")]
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
