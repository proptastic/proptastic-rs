//! The installer, `scripts/install.sh`, as `curl -fsSL https://proptastic.io/install.sh | sh` runs
//! it: on releases laid out as the release workflow lays them out, one archive a system and
//! SHA256SUMS, from a folder (`file://`) or from a server that redirects `latest` as GitHub does.
//! install.ps1 runs on Windows, in the release workflow.
#![cfg(unix)]
#![expect(
    clippy::unwrap_used,
    reason = "a helper here asserts as the tests it serves do: a value that isn't there fails the test"
)]

use sha2::Digest;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// The systems install.sh installs on, as the archives name them.
const SYSTEMS: [&str; 4] = ["macos-arm64", "macos-x86_64", "linux-x86_64", "linux-arm64"];

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// A directory of its own for `name`, empty.
fn scratch(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("proptastic-install-{}-{name}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::canonicalize(dir).unwrap()
}

/// `releases/download/v<version>/`, with an archive for each system holding a `proptastic` that
/// prints its version, and SHA256SUMS listing them, each with `sum` in place of its own when given.
fn release(releases: &Path, version: &str, sum: Option<&str>) {
    let at = releases.join(format!("download/v{version}"));
    std::fs::create_dir_all(&at).unwrap();
    let mut sums = String::new();
    for system in SYSTEMS {
        let name = format!("proptastic-{version}-{system}");
        let stage = releases.join("stage");
        let command = stage.join(&name).join("proptastic");
        std::fs::create_dir_all(command.parent().unwrap()).unwrap();
        std::fs::write(&command, format!("#!/bin/sh\necho proptastic {version}\n")).unwrap();
        std::fs::set_permissions(&command, std::fs::Permissions::from_mode(0o755)).unwrap();
        let archive = at.join(format!("{name}.tar.gz"));
        let packed = Command::new("tar")
            .arg("-czf")
            .arg(&archive)
            .arg("-C")
            .arg(&stage)
            .arg(&name)
            .status()
            .unwrap();
        assert!(packed.success());
        std::fs::remove_dir_all(&stage).unwrap();
        let actual = format!(
            "{:x}",
            sha2::Sha256::digest(std::fs::read(&archive).unwrap())
        );
        sums.push_str(&format!("{}  {name}.tar.gz\n", sum.unwrap_or(&actual)));
    }
    std::fs::write(at.join("SHA256SUMS"), sums).unwrap();
}

/// install.sh with `root` as the home, the settings given, and nothing else of proptastic's.
fn install(root: &Path, settings: &[(&str, &str)]) -> Output {
    let installer = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/install.sh");
    let mut command = Command::new("sh");
    command.arg(installer);
    for (name, _) in std::env::vars().filter(|(name, _)| name.starts_with("PROPTASTIC_")) {
        command.env_remove(name);
    }
    command
        .env("HOME", root)
        .env("PROPTASTIC_HOME", root.join("home"))
        .env("PROPTASTIC_BIN_DIR", root.join("bin"))
        .envs(settings.iter().copied())
        .output()
        .unwrap()
}

/// What the installed `proptastic` prints.
fn installed(root: &Path) -> String {
    text(
        &Command::new(root.join("bin/proptastic"))
            .output()
            .unwrap()
            .stdout,
    )
}

/// A server for `root` as GitHub serves releases: `/releases/latest` redirects to `latest`, every
/// other path is the file there, a directory is an empty page, and anything else is not found. Its
/// address, `http://127.0.0.1:<port>`.
fn serve(root: PathBuf, latest: &'static str) -> String {
    serve_when_up(root, latest, &[])
}

/// [`serve`], but the first request for a path that ends as one of `down` does is answered with a
/// 504, as GitHub's downloads are now and then.
fn serve_when_up(root: PathBuf, latest: &'static str, down: &'static [&'static str]) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let base = address.clone();
    std::thread::spawn(move || {
        let mut down = down.to_vec();
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut request = String::new();
            let mut reader = BufReader::new(&stream);
            reader.read_line(&mut request).unwrap();
            while reader.read_line(&mut String::new()).unwrap() > 2 {}
            let mut words = request.split(' ');
            let (method, path) = (words.next().unwrap(), words.next().unwrap());
            let file = root.join(path.trim_start_matches('/'));
            let (status, body) = if let Some(at) = down.iter().position(|end| path.ends_with(end)) {
                down.remove(at);
                ("504 Gateway Timeout".to_owned(), Vec::new())
            } else if path == "/releases/latest" {
                (format!("302 Found\r\nLocation: {base}{latest}"), Vec::new())
            } else if file.is_dir() {
                ("200 OK".to_owned(), Vec::new())
            } else if let Ok(body) = std::fs::read(&file) {
                ("200 OK".to_owned(), body)
            } else {
                ("404 Not Found".to_owned(), Vec::new())
            };
            let head = format!(
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            stream.write_all(head.as_bytes()).unwrap();
            if method != "HEAD" {
                stream.write_all(&body).unwrap();
            }
        }
    });
    address
}

#[test]
fn the_installer_installs_the_latest_release_and_links_it() {
    let root = scratch("latest");
    release(&root.join("releases"), "9.9.9", None);
    // The release's own page, where GitHub redirects `latest`.
    std::fs::create_dir_all(root.join("releases/tag/v9.9.9")).unwrap();
    let server = serve(root.clone(), "/releases/tag/v9.9.9");
    let releases = format!("{server}/releases");
    let output = install(&root, &[("PROPTASTIC_NATIVE_RELEASES", &releases)]);
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    let said = text(&output.stdout);
    assert!(
        said.contains("proptastic: downloading 9.9.9 for "),
        "{said}"
    );
    assert!(said.contains("proptastic: installed 9.9.9: "), "{said}");
    assert_eq!(installed(&root), "proptastic 9.9.9\n");
    assert!(root.join("home/native-9.9.9/proptastic").is_file());
}

#[test]
fn a_server_that_is_down_for_a_moment_is_asked_again() {
    let root = scratch("down");
    release(&root.join("releases"), "9.9.9", None);
    std::fs::create_dir_all(root.join("releases/tag/v9.9.9")).unwrap();
    let down = &["/latest", ".tar.gz", "/SHA256SUMS"];
    let server = serve_when_up(root.clone(), "/releases/tag/v9.9.9", down);
    let releases = format!("{server}/releases");
    let output = install(&root, &[("PROPTASTIC_NATIVE_RELEASES", &releases)]);
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    assert_eq!(installed(&root), "proptastic 9.9.9\n");
}

#[test]
fn running_it_again_with_a_newer_release_updates_the_link() {
    let root = scratch("update");
    let releases = root.join("releases");
    let mirror = format!("file://{}", releases.display());
    for version in ["1.0.0", "1.1.0"] {
        release(&releases, version, None);
        let output = install(
            &root,
            &[
                ("PROPTASTIC_NATIVE_RELEASES", &mirror),
                ("PROPTASTIC_NATIVE_VERSION", version),
            ],
        );
        assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
        assert_eq!(installed(&root), format!("proptastic {version}\n"));
    }
}

#[test]
fn a_download_that_doesnt_match_its_checksum_installs_nothing() {
    let root = scratch("tampered");
    let releases = root.join("releases");
    release(&releases, "9.9.9", Some(&"0".repeat(64)));
    let mirror = format!("file://{}", releases.display());
    let output = install(
        &root,
        &[
            ("PROPTASTIC_NATIVE_RELEASES", &mirror),
            ("PROPTASTIC_NATIVE_VERSION", "9.9.9"),
        ],
    );
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        text(&output.stderr),
        "proptastic: the download doesn't match its checksum: not installed\n"
    );
    assert!(!root.join("bin").exists());
    assert!(!root.join("home").exists());
}

#[test]
fn before_the_first_release_it_says_to_build_from_a_clone_and_installs_nothing() {
    // GitHub redirects `latest` to the list of releases while there are none.
    let root = scratch("none");
    std::fs::create_dir_all(root.join("releases")).unwrap();
    let server = serve(root.clone(), "/releases");
    let releases = format!("{server}/releases");
    let output = install(&root, &[("PROPTASTIC_NATIVE_RELEASES", &releases)]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        text(&output.stderr),
        "proptastic: no release of proptastic's command yet; build from a clone with `just install` \
         (https://github.com/proptastic/proptastic-rs)\n"
    );
    assert_eq!(text(&output.stdout), "");
    assert!(!root.join("bin").exists());
    assert!(!root.join("home").exists());
}
