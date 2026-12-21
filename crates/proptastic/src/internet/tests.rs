use std::collections::HashMap;
use std::net::IpAddr;

use regex::Regex;
use serde_json::Value;

use super::*;
use crate::domains::sampled;
use crate::report::Shows;
use crate::settings::Settings;
use crate::{IntoDomain, for_all};

/// A host name as RFC 1123 has it: labels of letters, digits and hyphens.
fn host_pattern() -> String {
    format!(r"({LABEL}\.)+{LABEL}")
}

/// `pattern`, matched in full.
fn whole(pattern: &str) -> Regex {
    Regex::new(&format!("^(?:{pattern})$")).unwrap()
}

/// The contract's `internet` section.
fn contract() -> Value {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contract/v1.json");
    let contract: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    contract["internet"].clone()
}

/// The texts of the contract's `internet` list `name`.
fn listed(name: &str) -> Vec<String> {
    let list = contract()[name].as_array().unwrap().clone();
    list.iter()
        .map(|text| text.as_str().unwrap().to_string())
        .collect()
}

/// 2000 values `domain` draws at random.
fn drawn<T>(domain: impl IntoDomain<T>) -> Vec<T> {
    sampled(domain, 0x5eed, 2_000)
}

/// The counterexample line of a property over `domain` that fails on every value, and its pin
/// line, each without its label.
fn smallest<T: Shows>(domain: impl IntoDomain<T>, id: &str) -> (String, String) {
    let dir =
        std::env::temp_dir().join(format!("proptastic-internet-{}-{}", std::process::id(), id));
    let variables = HashMap::from([
        ("PROPTASTIC_DIR", dir.display().to_string()),
        ("PROPTASTIC_CORPUS", "off".to_string()),
        ("PROPTASTIC_REPLAY", "false".to_string()),
        ("PROPTASTIC_SEED", "0x5eed".to_string()),
    ]);
    let settings = Settings::read(&|name| variables.get(name).cloned());
    let ended = for_all(domain)
        .id(id)
        .run(settings, |_: T| Err::<(), _>("fails"));
    let _ = std::fs::remove_dir_all(dir);
    let message = ended.unwrap_err();
    let line = |label: &str| {
        let found = message.lines().find_map(|line| line.split_once(label));
        found.unwrap().1.trim().to_string()
    };
    (line("counterexample:"), line("pin it:"))
}

#[test]
fn the_top_level_domains_and_ip_edges_are_the_contracts() {
    assert_eq!(TOP_LEVEL.to_vec(), listed("topLevel"));
    let edges: Vec<IpAddr> = listed("ipEdges")
        .iter()
        .map(|text| text.parse().unwrap())
        .collect();
    assert_eq!(IP_EDGES.to_vec(), edges);
    assert!(IP_EDGES[14].is_ipv6(), "the mapped one stays version 6");
}

#[test]
fn ip_addresses_are_both_versions_and_shrink_to_zero() {
    let drawn = drawn(ip_addresses());
    assert!(drawn.iter().any(IpAddr::is_ipv4));
    assert!(drawn.iter().any(IpAddr::is_ipv6));
    assert!(drawn.iter().any(IpAddr::is_loopback));
    let plain = |address: &&IpAddr| !IP_EDGES.contains(address);
    assert!(drawn.iter().filter(plain).any(IpAddr::is_ipv4));
    assert!(drawn.iter().filter(plain).any(IpAddr::is_ipv6));
    let edges = drawn.iter().filter(|address| IP_EDGES.contains(address));
    assert!(edges.count() > 2_000 / 16, "one try in 8 is an edge");
    assert_eq!(
        smallest(ip_addresses(), "ip_addresses"),
        (
            "0.0.0.0".to_string(),
            ".example(\"0.0.0.0\".parse::<IpAddr>().unwrap())".to_string()
        )
    );
}

#[test]
fn domains_are_host_names_within_their_length() {
    let host = whole(&host_pattern());
    let drawn = drawn(domains());
    assert!(drawn.iter().all(|name| host.is_match(name)), "RFC 1123");
    assert!(drawn.iter().all(|name| name.len() <= MOST_HOST));
    let marked: Vec<&String> = drawn.iter().filter(|name| name.contains("xn--")).collect();
    assert!(!marked.is_empty());
    assert!(marked.iter().all(|name| *name == "xn--bcher-kva.example"));
    assert!(
        drawn
            .iter()
            .any(|name| name.contains('-') && !name.contains("xn--"))
    );
    assert!(drawn.iter().any(|name| name.matches('.').count() == 3));
    let tops = drawn.iter().map(|name| name.rsplit('.').next().unwrap());
    let tops: std::collections::BTreeSet<&str> = tops.collect();
    assert_eq!(tops.len(), TOP_LEVEL.len());
    assert_eq!(
        smallest(domains(), "domains"),
        (
            "\"a.com\"".to_string(),
            ".example(\"a.com\".to_string())".to_string()
        )
    );
}

#[test]
fn domains_take_the_top_level_domains_given() {
    let long = "a".repeat(63);
    let drawn = drawn(domains_under(elements(["test", long.as_str()])));
    assert!(
        drawn
            .iter()
            .all(|name| name.ends_with(".test") || name.ends_with(&long))
    );
    assert!(drawn.iter().all(|name| name.len() <= MOST_HOST));
    let mut before_top = drawn.iter().map(|name| name.rsplit('.').nth(1).unwrap());
    assert!(
        before_top.any(|label| label != "a"),
        "a drawn label, not the stand-in"
    );
}

#[test]
fn a_drawn_label_never_says_it_is_internationalized() {
    assert_eq!(plain("xn--bcher-kva".to_string()), "xa--bcher-kva");
    assert_eq!(plain("xn-a".to_string()), "xn-a");
    assert_eq!(plain("axn--b".to_string()), "axn--b");
}

#[test]
fn a_host_drops_its_leading_labels_to_fit() {
    let labels = |lengths: &[usize]| -> Vec<String> {
        lengths.iter().map(|length| "a".repeat(*length)).collect()
    };
    let fits = within_host(labels(&[63, 63, 63, 61]));
    assert_eq!(fits.len(), MOST_HOST, "253 fits");
    let over = within_host(labels(&[1, 63, 63, 63, 61]));
    assert_eq!(over, labels(&[63, 63, 63, 61]).join("."));
    let dropped = within_host(labels(&[63, 63, 63, 63]));
    assert_eq!(dropped, labels(&[63, 63, 63]).join("."));
    let top_too_long = within_host(labels(&[1, 1, 252]));
    assert_eq!(top_too_long, labels(&[1, 252]).join("."), "a label stays");
}

#[test]
fn emails_are_dot_atoms_that_html_accepts_too() {
    let atom = "[A-Za-z0-9!#$%&'*+/=?^_`{|}~-]+";
    let email = whole(&format!(r"{atom}(\.{atom})*@{}", host_pattern()));
    let html = whole(concat!(
        r"[a-zA-Z0-9.!#$%&'*+/=?^_`{|}~-]+@[a-zA-Z0-9](?:[a-zA-Z0-9-]{0,61}[a-zA-Z0-9])?",
        r"(?:\.[a-zA-Z0-9](?:[a-zA-Z0-9-]{0,61}[a-zA-Z0-9])?)*"
    ));
    let drawn = drawn(emails());
    assert!(
        drawn.iter().all(|address| email.is_match(address)),
        "dot-atom"
    );
    assert!(drawn.iter().all(|address| html.is_match(address)), "HTML");
    assert!(drawn.iter().all(|address| address.len() <= MOST_EMAIL));
    let locals = drawn
        .iter()
        .map(|address| address.split('@').next().unwrap());
    let locals: Vec<&str> = locals.collect();
    assert!(locals.iter().all(|local| local.len() <= 64));
    assert!(locals.iter().any(|local| local.contains('.')));
    assert!(drawn.iter().any(|address| address == "a+tag@example.com"));
    assert_eq!(smallest(emails(), "emails").0, "\"a@a.com\"".to_string());
}

#[test]
fn emails_take_the_hosts_given() {
    let drawn = drawn(emails_at(elements(["example.test"])));
    assert!(
        drawn
            .iter()
            .all(|address| address.ends_with("@example.test"))
    );
}

#[test]
fn a_local_part_leaves_room_for_its_host() {
    let local = "abcdefghij.klmno";
    assert_eq!(local_within(local, "a.com"), local);
    let host = "a".repeat(MOST_EMAIL - 1 - local.len());
    assert_eq!(local_within(local, &host), local, "254 fits");
    let host = "a".repeat(MOST_EMAIL - local.len());
    assert_eq!(local_within(local, &host), "abcdefghij.klmn");
    let host = "a".repeat(MOST_EMAIL - 1 - 11);
    assert_eq!(
        local_within(local, &host),
        "abcdefghij",
        "no dot at the end"
    );
    let host = "a".repeat(MOST_EMAIL);
    assert_eq!(local_within(local, &host), "a", "at least one character");
}

#[test]
fn an_email_drops_a_host_s_leading_labels_to_fit() {
    let fits = [
        "a".repeat(63),
        "b".repeat(63),
        "c".repeat(63),
        "d".repeat(60),
    ]
    .join(".");
    assert_eq!(fits.len(), MOST_EMAIL - 2);
    assert_eq!(host_within_email(&fits), fits, "252 leaves room for one");
    let host = [
        "a".repeat(63),
        "b".repeat(63),
        "c".repeat(63),
        "d".repeat(61),
    ]
    .join(".");
    assert_eq!(host.len(), MOST_HOST);
    assert_eq!(
        host_within_email(&host),
        host[64..],
        "the leading label goes"
    );
    let two = format!("{}.{}", "a".repeat(200), "b".repeat(60));
    assert_eq!(host_within_email(&two), two, "a label stays");
}

/// A host of `length` characters, from 193 to 253: three labels of 63, then a top-level domain of
/// what's left, so an email at it has room for 61 to 0 characters of local part.
fn host_of(length: usize) -> String {
    format!("{}.", "a".repeat(63)).repeat(3) + &"b".repeat(length - 192)
}

#[test]
fn an_email_at_a_long_host_is_a_dot_atom_within_its_length() {
    let atom = "[A-Za-z0-9!#$%&'*+/=?^_`{|}~-]+";
    let email = whole(&format!(r"{atom}(\.{atom})*@{}", host_pattern()));
    let hosts = integers::<usize>().at_least(193).at_most(253).map(host_of);
    let drawn = drawn(emails_at(hosts));
    assert!(
        drawn.iter().all(|address| email.is_match(address)),
        "dot-atom"
    );
    assert!(drawn.iter().all(|address| address.len() <= MOST_EMAIL));
    let locals: Vec<&str> = drawn
        .iter()
        .map(|address| address.split('@').next().unwrap())
        .collect();
    assert!(locals.iter().any(|local| local.contains('.')));
}

#[test]
fn urls_are_as_a_parser_leaves_them() {
    let url = whole(&format!(
        r"(?<scheme>https?)://(?<host>{})(:(?<port>[0-9]+))?/(?<path>[^?#]*)(\?(?<query>[^#]*))?(#(?<fragment>.*))?",
        host_pattern()
    ));
    let drawn = drawn(urls());
    let parts: Vec<regex::Captures> = drawn
        .iter()
        .map(|text| url.captures(text).unwrap())
        .collect();
    for part in &parts {
        let own = if &part["scheme"] == "https" { 443 } else { 80 };
        if let Some(port) = part.name("port") {
            let port: u16 = port.as_str().parse().unwrap();
            assert!(port != own && port >= 1);
        }
        let mut segments = part["path"].split('/');
        assert!(segments.all(|segment| segment != "." && segment != ".."));
        assert!(part["path"].split('/').count() <= 3);
        assert!(
            part.name("query")
                .is_none_or(|query| !query.as_str().contains('\''))
        );
    }
    assert!(parts.iter().any(|part| &part["scheme"] == "http"));
    assert!(parts.iter().any(|part| part.name("port").is_some()));
    let filled =
        |part: &&regex::Captures, name: &str| part.name(name).is_some_and(|text| !text.is_empty());
    assert!(parts.iter().any(|part| filled(&part, "query")));
    assert!(parts.iter().any(|part| filled(&part, "fragment")));
    assert!(parts.iter().any(|part| part["path"].contains('/')));
    assert_eq!(smallest(urls(), "urls").0, "\"https://a.com/\"".to_string());
}

#[test]
fn urls_take_the_hosts_given() {
    let drawn = drawn(urls_at(elements(["example.test".to_string()])));
    assert!(drawn.iter().all(|url| url.contains("://example.test")));
}

#[test]
fn a_port_is_never_the_scheme_s_own() {
    assert_eq!(other_than_own("https", 442), 442);
    assert_eq!(other_than_own("https", 443), 444);
    assert_eq!(other_than_own("https", 80), 80);
    assert_eq!(other_than_own("http", 79), 79);
    assert_eq!(other_than_own("http", 80), 81);
    assert_eq!(other_than_own("http", 65_534), 65_535);
}
