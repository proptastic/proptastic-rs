//! The HTML report, `index.html`: one page, built from the JSON report alone, in mutastic's
//! palette and type, light and dark, that works offline with no script. A run's facts first, then
//! what changed and what the build overrode, then a card for each property: a counterexample's
//! input, message, pin and rerun lines, or a pass's tries, how sure, model and classify's counts,
//! with the library's own report behind a toggle.

use serde_json::Value;

/// The family's typefaces, embedded so the page works offline.
const FONTS: &str = include_str!("fonts.css");

/// mutastic's palette and the page's layout.
const STYLE: &str = r#"
:root{--bg:#f3f6f0;--surface:#fff;--border:#d9e2d4;--text:#16201a;--muted:#5a675d;--link:#2e7d32;
--failInk:#a12b2a;--failPill:#fbe1e0;--failTint:#fff7f6;--failBorder:#f0b9b6;
--passInk:#1f5a23;--passPill:#e2efdc;--skipInk:#7a5200;--skipPill:#fdf0d2;--code:#f3f6f0;
--display:'Bricolage Grotesque','Helvetica Neue',Arial,sans-serif;
--mono:'JetBrains Mono',ui-monospace,Menlo,monospace}
@media (prefers-color-scheme: dark){:root{--bg:#0f1411;--surface:#161d18;--border:#2a352e;
--text:#e6ece5;--muted:#9aa99f;--link:#7cc48e;--failInk:#ff9aa1;--failPill:#4a1f22;
--failTint:#241514;--failBorder:#6b2b2a;--passInk:#a3d97a;--passPill:#1e3320;--skipInk:#ffc93c;
--skipPill:#3a2e12;--code:#0f1411}}
*,*::before,*::after{box-sizing:border-box}
body{margin:0;background:var(--bg);color:var(--text);font:15px/1.5 var(--display)}
code,pre{font-family:var(--mono);font-variant-ligatures:none}
a{color:var(--link)}
.wrap{max-width:1100px;margin:0 auto;padding:0 24px}
header{background:var(--surface);border-bottom:1px solid var(--border)}
header .wrap{display:flex;flex-wrap:wrap;gap:8px 20px;align-items:baseline;padding:14px 24px}
.brand{font-weight:700;font-size:20px}
.muted{color:var(--muted);font-size:13px}
h2{font-size:17px;margin:28px 0 10px}
.facts{display:grid;grid-template-columns:max-content 1fr;gap:4px 16px;background:var(--surface);
border:1px solid var(--border);border-radius:12px;padding:14px 18px;margin-top:20px}
.facts dt{color:var(--muted);text-align:right}
.facts dd{margin:0;overflow-wrap:anywhere}
.pill{display:inline-block;border-radius:999px;padding:1px 10px;font:600 12px var(--mono)}
.passed{background:var(--passPill);color:var(--passInk)}
.failed{background:var(--failPill);color:var(--failInk)}
.didntRun{background:var(--skipPill);color:var(--skipInk)}
.card{background:var(--surface);border:1px solid var(--border);border-radius:12px;
padding:14px 18px;margin:12px 0}
.card.failing{background:var(--failTint);border-color:var(--failBorder)}
.card h3{margin:0 0 6px;font-size:16px;display:flex;gap:10px;align-items:center;flex-wrap:wrap}
.card dl{display:grid;grid-template-columns:max-content 1fr;gap:2px 14px;margin:8px 0 0}
.card dt{color:var(--muted)}
.card dd{margin:0;overflow-wrap:anywhere}
pre{background:var(--code);border:1px solid var(--border);border-radius:8px;padding:10px 12px;
overflow-x:auto;font-size:13px;margin:6px 0}
table{border-collapse:collapse;margin:6px 0;font-size:13px}
td,th{border-bottom:1px solid var(--border);padding:3px 12px 3px 0;text-align:left}
td.n{text-align:right;font-family:var(--mono)}
ul{margin:6px 0;padding-left:20px}
summary{cursor:pointer;color:var(--link);margin-top:8px}
footer{padding:32px 0;color:var(--muted);font-size:13px}
"#;

/// The page for `report`, a `proptastic.report/v1` document.
pub fn page(report: &Value) -> String {
    let properties = report["properties"].as_array().cloned().unwrap_or_default();
    let mut body = String::new();
    body.push_str(&facts(report));
    body.push_str(&notes(report));
    let failing: Vec<&Value> = by_verdict(&properties, "failed");
    let others: Vec<&Value> = properties
        .iter()
        .filter(|p| p["verdict"] != "failed")
        .collect();
    if !failing.is_empty() {
        body.push_str("<h2>Failed</h2>\n");
        for property in failing {
            body.push_str(&card(property));
        }
    }
    if !others.is_empty() {
        body.push_str("<h2>The rest</h2>\n");
        for property in others {
            body.push_str(&card(property));
        }
    }
    format!(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <meta name=\"color-scheme\" content=\"light dark\">\n<title>proptastic report</title>\n\
         <style>\n{FONTS}{STYLE}</style>\n</head>\n<body>\n<header><div class=\"wrap\">\
         <span class=\"brand\">proptastic</span><span class=\"muted\">{}</span>\
         <span class=\"muted\">{}</span></div></header>\n<main class=\"wrap\">\n{body}</main>\n\
         <footer class=\"wrap\">Written by proptastic {} from the files the run left: \
         report.json beside this page has all of it.</footer>\n</body>\n</html>\n",
        escaped(text(&report["project"])),
        escaped(text(&report["started"])),
        escaped(text(&report["tool"]["version"])),
    )
}

/// The properties whose verdict is `verdict`.
fn by_verdict<'a>(properties: &'a [Value], verdict: &str) -> Vec<&'a Value> {
    properties
        .iter()
        .filter(|p| p["verdict"] == verdict)
        .collect()
}

/// The run's facts: the counts, the command, its exit, how long, and what changed.
fn facts(report: &Value) -> String {
    let totals = &report["totals"];
    let mut counts = vec![
        format!("{} passed", totals["passed"]),
        format!("{} failed", totals["failed"]),
    ];
    if totals["didntRun"].as_u64().unwrap_or(0) > 0 {
        counts.push(format!("{} didn't run", totals["didntRun"]));
    }
    if totals["added"].as_u64().unwrap_or(0) > 0 {
        counts.push(format!("{} newly registered", totals["added"]));
    }
    let mut rows = vec![
        ("Properties", escaped(&counts.join(" · "))),
        ("Ran", code(text(&report["ran"]))),
        ("Exit", report["exitCode"].to_string()),
        (
            "Duration",
            format!(
                "{:.1}s",
                report["durationMs"].as_f64().unwrap_or(0.0) / 1000.0
            ),
        ),
    ];
    if let Some(changes) = report["changes"].as_object() {
        let listed = |key: &str| -> String {
            let ids: Vec<String> = changes[key]
                .as_array()
                .into_iter()
                .flatten()
                .map(|id| code(text(id)))
                .collect();
            if ids.is_empty() {
                "none".to_string()
            } else {
                ids.join(", ")
            }
        };
        rows.push(("Newly failing", listed("newlyFailing")));
        rows.push(("Fixed", listed("fixed")));
    }
    let rows: String = rows
        .into_iter()
        .map(|(name, value)| format!("<dt>{name}</dt><dd>{value}</dd>"))
        .collect();
    format!("<dl class=\"facts\">{rows}</dl>\n")
}

/// What the build overrode, and the warnings.
fn notes(report: &Value) -> String {
    let mut items: Vec<String> = Vec::new();
    for overridden in report["overridden"].as_array().into_iter().flatten() {
        let by = if overridden["by"] == "chain" {
            "the property's chain fixes"
        } else {
            "the build sets"
        };
        items.push(format!(
            "{by} {}={}, which wins over {}",
            code(&format!("proptastic.{}", text(&overridden["setting"]))),
            code(text(&overridden["ran"])),
            code(text(&overridden["option"])),
        ));
    }
    for warning in report["warnings"].as_array().into_iter().flatten() {
        items.push(escaped(text(warning)));
    }
    if items.is_empty() {
        return String::new();
    }
    let items: String = items
        .iter()
        .map(|item| format!("<li>{item}</li>"))
        .collect();
    format!("<h2>Worth knowing</h2>\n<ul>{items}</ul>\n")
}

/// One property's card.
fn card(property: &Value) -> String {
    let verdict = text(&property["verdict"]);
    let event = &property["event"];
    let shown = match verdict {
        "didntRun" => "didn't run",
        other => other,
    };
    let mut rows: Vec<(&str, String)> = vec![("id", code(text(&property["id"])))];
    if let Some(at) = property["at"].as_object() {
        rows.push((
            "forAll",
            code(&format!("{}:{}", text(&at["path"]), at["line"])),
        ));
    }
    rows.push(("module", code(text(&property["module"]))));
    if let Some(task) = property["task"].as_str() {
        rows.push(("task", code(task)));
    }
    let mut extra = String::new();
    match verdict {
        "failed" if super::inconclusive(event) => inconclusive(event, &mut rows, &mut extra),
        "failed" => failed(event, property, &mut rows, &mut extra),
        "passed" => passed(event, &mut rows, &mut extra),
        _ => rows.push((
            "why",
            "it wrote no result: the build ran no test by its name, or its test ended before its \
             tries were done"
                .to_string(),
        )),
    }
    rows.push(("corpus", format!("{} inputs kept", property["corpus"])));
    let rows: String = rows
        .into_iter()
        .map(|(name, value)| format!("<dt>{name}</dt><dd>{value}</dd>"))
        .collect();
    let class = if verdict == "failed" {
        "card failing"
    } else {
        "card"
    };
    format!(
        "<section class=\"{class}\"><h3><span class=\"pill {verdict}\">{shown}</span>{}</h3>\
         <dl>{rows}</dl>{extra}</section>\n",
        escaped(&super::named(property))
    )
}

/// A failure's facts: what failed, the input, the message, the pin and rerun lines, and the
/// library's report behind a toggle.
fn failed(event: &Value, property: &Value, rows: &mut Vec<(&str, String)>, extra: &mut String) {
    if let Some(example) = event["example"].as_u64() {
        rows.push(("failed on", format!("its example {example}")));
    } else if let Some(id) = event["id"].as_str() {
        rows.push(("counterexample", code(id)));
    }
    if let Some(found) = found(event) {
        rows.push(("found", found));
    }
    let mut flags = Vec::new();
    if event["flaky"] == true {
        flags.push("flaky: it passed when run again");
    }
    if event["fromCorpus"] == true {
        flags.push("from the corpus");
    }
    if !flags.is_empty() {
        rows.push(("note", flags.join(" · ")));
    }
    extra.push_str(&format!(
        "<pre>{}</pre>",
        escaped(text(&event["counterexample"]["text"]))
    ));
    if let Some(message) = event["assertion"].as_str().filter(|m| !m.is_empty()) {
        rows.push(("message", code(message)));
    }
    let any: Vec<String> = event["failsForAny"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|name| code(text(name)))
        .collect();
    if !any.is_empty() {
        rows.push(("fails for any", any.join(", ")));
    }
    if let Some(pin) = event["pin"].as_str() {
        rows.push(("pin it", code(pin)));
    }
    if let Some(rerun) = event["rerun"].as_str() {
        rows.push(("rerun", code(rerun)));
    }
    if let Some(saved) = property["counterexample"]["file"].as_str() {
        rows.push(("saved in", code(saved)));
    }
    if let Some(rendered) = event["rendered"].as_str().filter(|r| !r.is_empty()) {
        extra.push_str(&format!(
            "<details><summary>proptastic's report, as the test printed it</summary>\
             <pre>{}</pre></details>",
            escaped(rendered)
        ));
    }
}

/// A failure with no counterexample: the tries before it, its message and how to rerun it.
fn inconclusive(event: &Value, rows: &mut Vec<(&str, String)>, extra: &mut String) {
    let tries = event["tries"].as_u64().unwrap_or_default();
    let noun = if tries == 1 { "try" } else { "tries" };
    let seed = code(text(&event["seed"]));
    rows.push(("failed", "with no counterexample".to_string()));
    rows.push((
        "after",
        format!("{} {noun}, seed {seed}", crate::summary::thousands(tries)),
    ));
    if let Some(rerun) = event["rerun"].as_str() {
        rows.push(("rerun", code(rerun)));
    }
    extra.push_str(&format!("<pre>{}</pre>", escaped(text(&event["rendered"]))));
}

/// How a counterexample was found: after how many tries, or its saved one failing again.
fn found(event: &Value) -> Option<String> {
    let seed = code(text(&event["seed"]));
    Some(match event["tries"].as_u64()? {
        0 => format!("its saved counterexample failed again, seed {seed}"),
        1 => format!("after 1 try, seed {seed}"),
        tries => format!(
            "after {} tries, seed {seed}",
            crate::summary::thousands(tries)
        ),
    })
}

/// A pass's facts: the tries, the seed, how sure, the model and what classify counted.
fn passed(event: &Value, rows: &mut Vec<(&str, String)>, extra: &mut String) {
    rows.push((
        "passed",
        format!(
            "{} tries, seed {}",
            crate::summary::thousands(event["tries"].as_u64().unwrap_or(0)),
            code(text(&event["seed"]))
        ),
    ));
    if let Some(sure) = event["howSure"].as_object() {
        rows.push(("how sure", how_sure(sure)));
    }
    if let Some(model) = event["model"].as_object() {
        let version = model["version"].as_str().unwrap_or("no version");
        rows.push((
            "followed",
            format!(
                "{} {} ({})",
                escaped(text(&model["kind"])),
                code(text(&model["name"])),
                escaped(version)
            ),
        ));
    }
    if let Some(outcomes) = event["outcomes"].as_array().filter(|o| !o.is_empty()) {
        let rows: String = outcomes
            .iter()
            .map(|o| {
                format!(
                    "<tr><td>{}</td><td class=\"n\">{}</td><td>{}</td></tr>",
                    escaped(text(&o["name"])),
                    o["count"],
                    escaped(o["about"].as_str().unwrap_or(""))
                )
            })
            .collect();
        extra.push_str(&format!(
            "<table><tr><th>outcome</th><th>tries</th><th>about</th></tr>{rows}</table>"
        ));
    }
    if let Some(counted) = event["statistics"].as_object().filter(|s| !s.is_empty()) {
        let rows: String = counted
            .iter()
            .map(|(label, n)| {
                format!(
                    "<tr><td>{}</td><td class=\"n\">{n}</td></tr>",
                    escaped(label)
                )
            })
            .collect();
        extra.push_str(&format!(
            "<table><tr><th>classify</th><th>tries</th></tr>{rows}</table>"
        ));
    }
}

/// The library's `how sure:` line, from the numbers its event keeps (decision 41): `0 of 100
/// tries failed, so under 3% of inputs drawn this way fail it (95% confidence)`.
fn how_sure(sure: &serde_json::Map<String, Value>) -> String {
    let passed = sure["passed"].as_u64().unwrap_or(0);
    let (one, many, drawn) = match sure["unit"].as_str() {
        Some("tries") => ("try", "tries", "inputs"),
        _ => ("run", "runs", "runs"),
    };
    let noun = if passed == 1 { one } else { many };
    format!(
        "0 of {} {noun} failed, so under {}% of {drawn} drawn this way fail it (95% confidence)",
        crate::summary::thousands(passed),
        percent(sure["bound"].as_f64().unwrap_or(1.0))
    )
}

/// A share as a percentage, rounded up to two significant figures so "under" stays true, as the
/// library's `HowSure.percent` rounds it: 0.0295 is 3, 0.000299 is 0.03.
pub fn percent(share: f64) -> String {
    let value = share * 100.0;
    if value <= 0.0 {
        return "0".to_string();
    }
    let magnitude = value.log10().floor();
    let scale = 10f64.powf(1.0 - magnitude);
    let rounded = (value * scale - 1e-9).ceil() / scale;
    let decimals = usize::try_from((1.0 - magnitude).max(0.0) as i64).unwrap_or(0);
    let text = format!("{rounded:.decimals$}");
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        text
    }
}

/// A value's text, or nothing.
fn text(value: &Value) -> &str {
    value.as_str().unwrap_or("")
}

/// `text` as code.
fn code(text: &str) -> String {
    format!("<code>{}</code>", escaped(text))
}

/// `text` with what HTML reads as markup escaped: from the code and the run, so data, never page.
pub fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
