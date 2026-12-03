use super::*;
use crate::line::{self, Asked as Read};

fn line(words: &str) -> Line {
    let args: Vec<String> = words.split_whitespace().map(str::to_string).collect();
    match line::read(&args).unwrap() {
        Read::Command(line) => line,
        _ => panic!("not a command: {words}"),
    }
}

#[test]
fn the_json_is_the_default_and_none_writes_nothing() {
    assert_eq!(
        asked(&line("run")).unwrap(),
        vec![Asked {
            kind: "json",
            path: None
        }]
    );
    assert_eq!(
        asked(&line("run --report=json:out/r.json")).unwrap(),
        vec![Asked {
            kind: "json",
            path: Some(PathBuf::from("out/r.json"))
        }]
    );
    assert!(
        asked(&line("run --report=json --report=none"))
            .unwrap()
            .is_empty()
    );
    let html = asked(&line("run --report=html")).unwrap_err();
    assert!(html.message.starts_with("--report=html isn't built yet"));
}

#[test]
fn a_report_says_what_changed_since_the_one_it_replaces() {
    let now = vec![
        json!({"id": "a", "verdict": "failed"}),
        json!({"id": "b", "verdict": "passed"}),
        json!({"id": "c", "verdict": "failed"}),
        json!({"id": "d", "verdict": "failed"}),
        json!({"id": "e", "verdict": "didntRun"}),
    ];
    let before = json!({"properties": [
        {"id": "a", "verdict": "passed"},
        {"id": "b", "verdict": "failed"},
        {"id": "c", "verdict": "failed"},
        {"id": "e", "verdict": "failed"},
    ]});
    assert_eq!(
        changes(&now, &before),
        json!({"newlyFailing": ["a", "d"], "fixed": ["b"]})
    );
}

#[test]
fn a_file_is_shown_from_where_the_cli_runs() {
    let here = std::env::temp_dir();
    assert_eq!(shown(&here, &here), ".");
    assert_eq!(shown(&here.join("x/report.json"), &here), "x/report.json");
    assert_eq!(
        shown(Path::new("/elsewhere/r.json"), &here),
        "/elsewhere/r.json"
    );
}
