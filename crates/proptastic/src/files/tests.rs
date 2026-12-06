use std::collections::HashMap;
use std::time::{Duration, UNIX_EPOCH};

use proptastic_files::choices::Choices;
use proptastic_files::corpus;

use super::*;

fn files(variables: &[(&str, &str)]) -> Files {
    let map: HashMap<&str, &str> = variables.iter().copied().collect();
    let settings = Settings::read(&|name| map.get(name).map(|value| (*value).to_string())).unwrap();
    let at = std::panic::Location::caller();
    let identity = Identity::of(Some("cart::total"), None, Some("shop"), at).unwrap();
    Files::of(&settings, &identity, "u64")
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("proptastic-files-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

#[test]
fn the_files_go_to_proptastic_dir_else_the_target_directory() {
    assert_eq!(
        files(&[("PROPTASTIC_DIR", "/out")]).dir,
        PathBuf::from("/out")
    );
    assert_eq!(files(&[]).dir.file_name().unwrap(), "proptastic");
}

#[test]
fn with_no_corpus_there_are_no_entries_and_nothing_is_kept() {
    let dir = scratch("no-corpus");
    let off = files(&[
        ("PROPTASTIC_CORPUS", "off"),
        ("PROPTASTIC_CORPUS_REKEY", "true"),
    ]);
    assert_eq!(off.entries(), []);
    assert_eq!(off.stale(), []);
    assert!(!off.measures());
    let entry = corpus::entry("e", "choices=0/1\n").unwrap();
    off.rekey(&entry);
    off.add(&Choices::parse("0/1").unwrap(), "0");
    off.measured(&[(&entry, Against::Caught)]);
    assert!(!dir.exists());
}

#[test]
fn only_a_rekeying_run_finds_the_stale_entries() {
    let dir = scratch("stale");
    let root = dir.display().to_string();
    let kept = corpus::dir(&dir, "shop cart::total");
    corpus::add(&kept, &Choices::parse("1/1").unwrap(), "", "older").unwrap();
    corpus::add(
        &kept,
        &Choices::parse("0/1").unwrap(),
        "",
        &corpus::fingerprint("u64"),
    )
    .unwrap();
    let plain = files(&[("PROPTASTIC_CORPUS", &root)]);
    assert_eq!(plain.entries().len(), 2);
    assert_eq!(plain.stale(), []);
    let rekeying = files(&[
        ("PROPTASTIC_CORPUS", &root),
        ("PROPTASTIC_CORPUS_REKEY", "true"),
    ]);
    let stale = rekeying.stale();
    assert_eq!(stale.len(), 1);
    assert_eq!(stale[0].choices.text(), "1/1");
    rekeying.rekey(&stale[0]);
    assert_eq!(rekeying.stale(), []);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_run_s_stamp_is_drawn_once() {
    assert_eq!(run_stamp(), run_stamp());
    assert_eq!(run_stamp().len(), 16);
    assert!(run_stamp().bytes().all(|b| b.is_ascii_hexdigit()));
}

#[test]
fn a_start_is_written_in_utc_to_the_millisecond() {
    let started = UNIX_EPOCH + Duration::from_millis(1_796_270_175_007);
    assert_eq!(written(started), "2026-12-03T03:56:15.007Z");
    assert_eq!(written(UNIX_EPOCH - Duration::from_secs(1)), "");
}
