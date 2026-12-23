//! The tests here that start a process or wait on the clock: the end-to-end tier, which the
//! unit tier skips (`cargo xtask tiers`).

use super::*;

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
    // Down for a moment, as Central is now and then: asked again.
    let (url, server) = served(&["504 Gateway Timeout", "200 OK"]);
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
    let (url, server) = served(&["404 Not Found"]);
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
