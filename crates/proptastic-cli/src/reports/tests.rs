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
fn the_json_and_html_are_the_default_and_none_writes_nothing() {
    let kinds = |words: &str| -> Vec<&'static str> {
        asked(&line(words))
            .unwrap()
            .into_iter()
            .map(|asked| asked.kind)
            .collect()
    };
    assert_eq!(kinds("run"), ["json", "html"]);
    assert_eq!(kinds("run --report=sarif --report=json"), ["sarif", "json"]);
    assert_eq!(
        asked(&line("run --report=json:out/r.json")).unwrap(),
        vec![Asked {
            kind: "json",
            path: Some(PathBuf::from("out/r.json"))
        }]
    );
    assert!(kinds("run --report=json --report=none").is_empty());
}

#[test]
fn the_settings_asked_for_have_the_replay_token() {
    let asked = |words: &str| asked_settings(&line(words));
    let token = asked("run --only=sorts --replay=pt1_50f2b393_1_z3");
    assert_eq!(token["token"], "pt1_50f2b393_1_z3");
    assert_eq!(asked("run --replay").get("token"), None);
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
    let elsewhere = std::fs::canonicalize(&here).unwrap();
    let inside = elsewhere.join("x");
    assert_eq!(
        shown(&elsewhere, &inside),
        elsewhere.display().to_string(),
        "a file that's there ends in no separator"
    );
}

/// The JSON report the CLI wrote on proptastic's `sample-maven`, the files crate's golden one.
fn golden() -> Value {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../proptastic-files/tests/fixtures/report/report.json");
    serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap()
}

#[test]
fn the_page_says_each_failure_first_with_its_input_pin_and_rerun() {
    let page = html::page(&golden());
    assert!(page.starts_with("<!doctype html>\n"));
    assert!(page.contains("@font-face"), "the family's type, offline");
    let failed = page.find("<h2>Failed</h2>").unwrap();
    let rest = page.find("<h2>The rest</h2>").unwrap();
    assert!(failed < rest);
    for said in [
        "SurefireProperties#aFailurePrintsMavensRerunLine</h3>",
        "<pre>xs = [0, 0]</pre>",
        "<code>.example(List.of(0, 0))</code>",
        "<code>ca1714346</code>",
        "<dt>Newly failing</dt><dd>none</dd>",
        "0 of 100 tries failed, so under 3% of inputs drawn this way fail it (95% confidence)",
        "<dt>forAll</dt><dd><code>com/example/SurefireProperties.java:22</code></dd>",
    ] {
        assert!(page.contains(said), "{said}");
    }
    assert!(
        !page.contains("<script"),
        "no script: it works offline and runs nothing"
    );
}

#[test]
fn what_the_run_printed_is_escaped_as_text() {
    assert_eq!(
        html::escaped("<b>\"a\" & 'b'</b>"),
        "&lt;b&gt;&quot;a&quot; &amp; &#39;b&#39;&lt;/b&gt;"
    );
}

#[test]
fn a_share_is_rounded_up_to_two_figures_as_the_library_does() {
    assert_eq!(html::percent(0.029_513_049_607_039_93), "3");
    assert_eq!(html::percent(0.000_299_4), "0.03");
    assert_eq!(html::percent(0.1), "10");
    assert_eq!(html::percent(0.0951), "9.6");
    assert_eq!(html::percent(1.0), "100");
}

#[test]
fn sarif_puts_each_counterexample_at_its_forall() {
    let document = sarif::document(&golden());
    let run = &document["runs"][0];
    assert_eq!(document["version"], "2.1.0");
    assert_eq!(run["tool"]["driver"]["rules"][0]["id"], sarif::RULE);
    let results = run["results"].as_array().unwrap();
    assert_eq!(results.len(), 1);
    let result = &results[0];
    assert_eq!(result["level"], "error");
    assert_eq!(
        result["partialFingerprints"][sarif::FINGERPRINT],
        "ca1714346"
    );
    let location = &result["locations"][0]["physicalLocation"];
    assert_eq!(
        location["artifactLocation"]["uri"],
        "com/example/SurefireProperties.java"
    );
    assert_eq!(location["region"]["startLine"], 22);
    assert!(
        result["message"]["text"]
            .as_str()
            .unwrap()
            .starts_with("SurefireProperties#aFailurePrintsMavensRerunLine has a counterexample: xs = [0, 0]. expected: <2> but was: <1>. Pin it: .example(List.of(0, 0)). Rerun: proptastic run")
    );
    assert_eq!(
        run["originalUriBaseIds"]["%SRCROOT%"]["uri"],
        "file:///work/sample-maven/"
    );
}

/// A report with what the golden one lacks: a model followed, classify's counts, a pinned example
/// failing, flaky and from the corpus, a property that didn't run, what the build overrode, a
/// warning, and what changed.
fn fuller() -> Value {
    json!({
        "schema": "proptastic.report/v1",
        "tool": { "name": "proptastic", "version": "0.1.0" },
        "project": "/work/shop", "started": "2026-12-03T06:00:00.000Z",
        "ran": "./gradlew test --rerun", "exitCode": 1, "durationMs": 1500,
        "totals": { "passed": 1, "failed": 2, "didntRun": 1, "added": 1, "registered": null },
        "overridden": [
            { "setting": "tries", "option": "--tries=50", "ran": "1000", "by": "build" },
            { "setting": "seed", "option": "--seed=0x1", "ran": "0x77", "by": "chain" }
        ],
        "warnings": ["Surefire didn't run <Checks>"],
        "changes": { "newlyFailing": ["A#c()"], "fixed": ["A#a()"] },
        "properties": [
            { "id": "A#a()", "name": "A#a", "module": ".", "task": "test", "at": null,
              "verdict": "passed", "corpus": 3, "counterexample": null,
              "event": { "tries": 1200, "seed": "0x5",
                "howSure": { "passed": 1, "unit": "runs", "bound": 0.95 },
                "model": { "name": "Trading.reserve", "version": null, "kind": "Lean" },
                "outcomes": [{ "name": "reserved", "count": 7, "about": "it fits" },
                             { "name": "refused", "count": 0, "about": null }],
                "statistics": { "empty": 3 } } },
            { "id": "A#b()", "name": "A#b", "module": ".", "task": null,
              "at": { "path": "A.java", "line": 9 }, "verdict": "failed", "corpus": 0,
              "counterexample": null,
              "event": { "example": 2, "flaky": true, "fromCorpus": true,
                "counterexample": { "text": "steps:\n  1. add(3)" }, "assertion": "",
                "failsForAny": ["bobHas"], "rendered": "" } },
            { "id": "A#c()", "name": "A#c", "module": ".", "task": "test",
              "at": { "path": "A.java", "line": 20 }, "verdict": "failed", "corpus": 0,
              "counterexample": null,
              "event": { "id": "c0badc0de", "tries": 1, "seed": "0x9",
                "counterexample": { "text": "x = 1" }, "rendered": "a\nb" } },
            { "id": "A#d()", "name": "A#d", "module": ".", "task": null, "at": null,
              "verdict": "didntRun", "corpus": 0, "counterexample": null, "event": null }
        ]
    })
}

#[test]
fn the_page_says_what_the_build_overrode_what_changed_and_each_kind_of_property() {
    let page = html::page(&fuller());
    for said in [
        "the build sets <code>proptastic.tries</code>=<code>1000</code>, which wins over \
         <code>--tries=50</code>",
        "the property's chain fixes <code>proptastic.seed</code>",
        "Surefire didn&#39;t run &lt;Checks&gt;",
        "<dt>Newly failing</dt><dd><code>A#c()</code></dd>",
        "<dt>Fixed</dt><dd><code>A#a()</code></dd>",
        "1 didn&#39;t run · 1 newly registered",
        "0 of 1 run failed, so under 95% of runs drawn this way fail it",
        "Lean <code>Trading.reserve</code> (no version)",
        "<td>reserved</td><td class=\"n\">7</td><td>it fits</td>",
        "<td>empty</td><td class=\"n\">3</td>",
        "1,200 tries",
        "its example 2",
        "flaky: it passed when run again · from the corpus",
        "<dt>fails for any</dt><dd><code>bobHas</code></dd>",
        "after 1 try",
        "<summary>proptastic's report, as the test printed it</summary><pre>a\nb</pre>",
        "it wrote no result: the build ran no test by its name, or its test ended before",
        "3 inputs kept",
    ] {
        assert!(page.contains(said), "{said}");
    }
}

#[test]
fn sarif_says_a_pinned_example_and_finds_the_source_in_its_set() {
    let root = std::env::temp_dir().join(format!("proptastic-sarif-{}", std::process::id()));
    std::fs::remove_dir_all(&root).ok();
    std::fs::create_dir_all(root.join(".git")).unwrap();
    let source = root.join("shop/src/test/java/A.java");
    std::fs::create_dir_all(source.parent().unwrap()).unwrap();
    std::fs::write(&source, "class A {}").unwrap();
    let mut report = fuller();
    report["project"] = json!(root.join("shop").display().to_string());
    let document = sarif::document(&report);
    let results = document["runs"][0]["results"].as_array().unwrap();
    assert_eq!(results.len(), 2);
    assert_eq!(results[0]["message"]["text"], "A#b failed on its example 2");
    assert_eq!(
        results[0]["partialFingerprints"][sarif::FINGERPRINT],
        "A#b()"
    );
    assert_eq!(
        results[1]["locations"][0]["physicalLocation"]["artifactLocation"]["uri"],
        "shop/src/test/java/A.java"
    );
    assert_eq!(
        results[1]["partialFingerprints"][sarif::FINGERPRINT],
        "c0badc0de"
    );
    let base = document["runs"][0]["originalUriBaseIds"]["%SRCROOT%"]["uri"]
        .as_str()
        .unwrap();
    assert!(
        base.starts_with("file:///") && base.ends_with('/'),
        "{base}"
    );
    std::fs::remove_dir_all(root).ok();
}

#[test]
fn every_kind_asked_for_is_written_where_it_was_asked() {
    let root = std::env::temp_dir().join(format!("proptastic-written-{}", std::process::id()));
    std::fs::remove_dir_all(&root).ok();
    std::fs::create_dir_all(&root).unwrap();
    let asked = asked(&line(
        "run --report=json --report=html --report=sarif:out/r.sarif",
    ))
    .unwrap();
    let mut report = Report {
        project: root.display().to_string(),
        ..Report::default()
    };
    let read = line("run");
    let sources = Sources {
        line: &read,
        after: &[],
        files: &root.join("build/proptastic"),
        cwd: &root,
    };
    write(&asked, &mut report, &sources, 0);
    assert_eq!(
        report.reports,
        [
            "build/proptastic/report/report.json",
            "build/proptastic/report/index.html",
            "out/r.sarif"
        ]
    );
    assert!(root.join("out/r.sarif").is_file());
    std::fs::write(root.join("blocked"), "").unwrap();
    let blocked = Sources {
        files: &root.join("blocked"),
        ..sources
    };
    let mut again = Report::default();
    write(&asked[..1], &mut again, &blocked, 0);
    assert!(again.reports.is_empty());
    assert!(again.warnings[0].starts_with("couldn't write the report"));
    std::fs::remove_dir_all(root).ok();
}

#[test]
fn a_display_name_follows_the_name_and_shows_quoted_on_the_page_and_in_sarif() {
    let mut property = Named::from(proptastic_files::manifest::Property {
        id: "com.example.SortTest$WhenSorting#keepsSizeNamed()".into(),
        class: "com.example.SortTest$WhenSorting".into(),
        method: "keepsSizeNamed".into(),
        signature: "keepsSizeNamed()".into(),
        key: "com.example.SortTest$WhenSorting#keepsSizeNamed()".into(),
        domains: String::new(),
        seed: "0x5eed".into(),
        seeded: proptastic_files::manifest::Seeded::Random,
        tries: 100,
        budget: None,
        profile: proptastic_files::manifest::Profile::Local,
        at: None,
        task: None,
    });
    let plain: Vec<String> = identified(&property).keys().cloned().collect();
    assert_eq!(plain, ["id", "name"]);
    property.display_name = Some("sorting keeps \"every\" element".into());
    let fields = identified(&property);
    let keys: Vec<&str> = fields.keys().map(String::as_str).collect();
    assert_eq!(keys, ["id", "name", "displayName"]);
    assert_eq!(fields["name"], "SortTest$WhenSorting#keepsSizeNamed");
    let shown = "SortTest$WhenSorting#keepsSizeNamed (\"sorting keeps \\\"every\\\" element\")";
    assert_eq!(named(&Value::Object(fields.clone())), shown);
    let mut report = fuller();
    let failing = &mut report["properties"][2];
    for (key, value) in &fields {
        failing[key] = value.clone();
    }
    let page = html::page(&report);
    assert!(
        page.contains(
            "SortTest$WhenSorting#keepsSizeNamed (&quot;sorting keeps \\&quot;every\\&quot; \
             element&quot;)"
        ),
        "{page}"
    );
    let document = sarif::document(&report);
    let said = document["runs"][0]["results"][1]["message"]["text"]
        .as_str()
        .unwrap();
    assert!(
        said.starts_with(&format!("{shown} has a counterexample")),
        "{said}"
    );
}

/// The golden report with its failure one that has no counterexample.
fn ended() -> Value {
    let line =
        include_str!("../../../proptastic-files/tests/fixtures/events/failed-a-health-check.json");
    let mut report = golden();
    for property in report["properties"].as_array_mut().unwrap() {
        if property["verdict"] == "failed" {
            property["event"] = serde_json::from_str(line).unwrap();
            property["counterexample"] = Value::Null;
        }
    }
    report
}

#[test]
fn the_page_says_a_failure_with_no_counterexample_by_its_message() {
    let page = html::page(&ended());
    for said in [
        "<dt>failed</dt><dd>with no counterexample</dd>",
        "<dt>after</dt><dd>9 tries, seed <code>0x5eed</code></dd>",
        "<pre>evens failed a health check (seed 0x5eed)\n  filter: 91 of",
        "<dt>rerun</dt><dd><code>PROPTASTIC_SEED=0x5eed ./gradlew",
    ] {
        assert!(page.contains(said), "{said}");
    }
}

#[test]
fn sarif_puts_a_failure_with_no_counterexample_under_a_rule_of_its_own() {
    let rules = |document: &Value| -> Vec<Value> {
        let rules = &document["runs"][0]["tool"]["driver"]["rules"];
        let rules = rules.as_array().unwrap().iter();
        rules.map(|rule| rule["id"].clone()).collect()
    };
    assert_eq!(rules(&sarif::document(&golden())), [sarif::RULE]);
    let document = sarif::document(&ended());
    assert_eq!(rules(&document), [sarif::RULE, sarif::NO_COUNTEREXAMPLE]);
    let result = &document["runs"][0]["results"][0];
    assert_eq!(result["ruleId"], sarif::NO_COUNTEREXAMPLE);
    assert_eq!(result["ruleIndex"], 1);
    let said = result["message"]["text"].as_str().unwrap();
    assert!(
        said.contains(" failed with no counterexample: evens failed a health check"),
        "{said}"
    );
    assert!(result["locations"].is_array());
}

#[test]
fn sarif_has_each_failure_under_its_own_rule_when_a_run_has_both() {
    let mut report = golden();
    let mut both = report["properties"].as_array().unwrap().clone();
    both.extend(ended()["properties"].as_array().unwrap().iter().cloned());
    report["properties"] = both.into();
    let document = sarif::document(&report);
    let run = &document["runs"][0];
    assert_eq!(run["tool"]["driver"]["rules"].as_array().unwrap().len(), 2);
    let results = run["results"].as_array().unwrap().iter();
    let rules: Vec<&Value> = results.map(|result| &result["ruleId"]).collect();
    assert_eq!(rules, [sarif::RULE, sarif::NO_COUNTEREXAMPLE]);
}
