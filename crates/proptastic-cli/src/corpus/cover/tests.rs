use std::collections::BTreeMap;

use super::*;

fn caught(rows: &[(&str, &[&str])]) -> Caught {
    rows.iter()
        .map(|(hash, mutants)| {
            (
                (*hash).to_string(),
                mutants.iter().map(|m| (*m).to_string()).collect(),
            )
        })
        .collect()
}

fn names(set: &BTreeSet<String>) -> Vec<&str> {
    set.iter().map(String::as_str).collect()
}

/// Entries `e00`, `e01`, …, each catching only its own mutant, `m00`, `m01`, ….
fn apart(count: usize) -> Caught {
    (0..count)
        .map(|at| (format!("e{at:02}"), BTreeSet::from([format!("m{at:02}")])))
        .collect()
}

/// The decision's own case: the entry that catches the most isn't in the fewest.
fn widest_first() -> Caught {
    caught(&[
        ("a", &["1", "2", "3", "4"]),
        ("b", &["1", "2", "5"]),
        ("c", &["3", "4", "6"]),
    ])
}

#[test]
fn the_cover_is_the_fewest_entries_not_the_widest_first() {
    let cover = cover(&widest_first());
    assert_eq!(names(&cover.kept), ["b", "c"]);
    assert!(cover.missed.is_empty());
    assert!(cover.searched);
    assert_eq!(cover.steps, 9);
}

#[test]
fn of_the_fewest_the_first_in_order_is_kept() {
    let measured = caught(&[
        ("a", &["m1"]),
        ("b", &["m1", "m2"]),
        ("c", &["m2", "m3"]),
        ("d", &[]),
    ]);
    let kept = cover(&measured);
    assert_eq!(names(&kept.kept), ["a", "c"]);
    assert_eq!(kept.steps, 8);
    let tie = caught(&[("b", &["m1"]), ("a", &["m1"])]);
    assert_eq!(names(&cover(&tie).kept), ["a"]);
    let twins = caught(&[("d", &["m1", "m2"]), ("c", &["m2", "m1"]), ("e", &["m1"])]);
    assert_eq!(names(&cover(&twins).kept), ["c"]);
}

#[test]
fn nothing_caught_keeps_nothing() {
    let none = cover(&Caught::new());
    assert!(none.kept.is_empty() && none.missed.is_empty() && none.searched);
    assert_eq!(none.steps, 1);
    let blank = cover(&caught(&[("a", &[]), ("b", &[])]));
    assert!(blank.kept.is_empty() && blank.searched);
}

#[test]
fn a_cover_of_the_cap_is_kept_whole() {
    let cover = cover(&apart(CAP));
    assert_eq!(cover.kept.len(), CAP);
    assert!(cover.missed.is_empty() && cover.searched);
    assert_eq!(cover.steps, 153);
}

#[test]
fn past_the_cap_it_keeps_the_greedy_first_and_names_what_they_miss() {
    let mut measured = apart(CAP + 1);
    measured.insert("e99".to_string(), BTreeSet::from(["m00".to_string()]));
    let cover = cover(&measured);
    assert_eq!(cover.kept.len(), CAP);
    assert!(cover.kept.contains("e00") && !cover.kept.contains("e16"));
    assert_eq!(names(&cover.missed), ["m16"]);
    assert!(cover.searched);
    assert_eq!(cover.steps, 289);
}

#[test]
fn a_search_that_stops_keeps_a_cover_with_no_entry_it_does_not_need() {
    let stopped = within(&widest_first(), 3);
    assert_eq!(names(&stopped.kept), ["b", "c"]);
    assert!(stopped.missed.is_empty());
    assert!(!stopped.searched);
    assert_eq!(stopped.steps, 3);
    let wider = caught(&[("a", &["1", "2"]), ("b", &["2", "3"]), ("c", &["3"])]);
    let stopped = within(&wider, 0);
    assert_eq!(names(&stopped.kept), ["a", "b"]);
    assert!(!stopped.searched && stopped.steps == 0);
    assert!(within(&widest_first(), 9).searched);
    assert!(!within(&widest_first(), 8).searched);
}

#[test]
fn an_entry_that_catches_nothing_new_is_passed_over() {
    let measured = caught(&[("a", &["1"]), ("b", &["1"]), ("c", &["2"])]);
    let cover = cover(&measured);
    assert_eq!(names(&cover.kept), ["a", "c"]);
    assert_eq!(cover.steps, 7);
}

#[test]
fn a_greedy_pick_of_the_cap_still_drops_what_it_does_not_need() {
    let mut measured = widest_first();
    measured.extend(apart(13));
    let stopped = within(&measured, 0);
    assert_eq!(stopped.kept.len(), CAP - 1, "{stopped:?}");
    assert!(!stopped.kept.contains("a") && stopped.missed.is_empty());
}

#[test]
fn a_search_that_stops_past_the_cap_says_what_it_misses() {
    let stopped = within(&apart(CAP + 1), 10);
    assert_eq!(stopped.kept.len(), CAP);
    assert_eq!(names(&stopped.missed), ["m16"]);
    assert!(!stopped.searched);
}

#[test]
fn mutants_past_sixty_four_are_counted_alike() {
    let wide: BTreeSet<String> = (0..130).map(|at| format!("m{at:03}")).collect();
    let mut measured: Caught = BTreeMap::from([("a".to_string(), wide.clone())]);
    measured.insert("b".to_string(), BTreeSet::from(["m129".to_string()]));
    let cover = cover(&measured);
    assert_eq!(names(&cover.kept), ["a"]);
    let mut short = wide;
    short.remove("m100");
    measured.insert("a".to_string(), short);
    measured.insert("c".to_string(), BTreeSet::from(["m100".to_string()]));
    assert_eq!(names(&within(&measured, 0).kept), ["a", "c"]);
}

/// Every set of entries, fewest first and then in order: the first that catches every mutant.
fn brute_force(measured: &Caught) -> BTreeSet<String> {
    let entries: Vec<(&String, &BTreeSet<String>)> = measured.iter().collect();
    let every: BTreeSet<&String> = measured.values().flatten().collect();
    let mut subsets: Vec<Vec<usize>> = (0..1_u32 << entries.len())
        .map(|bits| {
            (0..entries.len())
                .filter(|at| bits & (1 << at) != 0)
                .collect()
        })
        .collect();
    subsets.sort_by(|a: &Vec<usize>, b| a.len().cmp(&b.len()).then(a.cmp(b)));
    let covers = |subset: &&Vec<usize>| {
        let caught: BTreeSet<&String> = subset.iter().flat_map(|&at| entries[at].1).collect();
        caught == every
    };
    subsets
        .iter()
        .find(covers)
        .map(|subset| subset.iter().map(|&at| entries[at].0.clone()).collect())
        .unwrap_or_default()
}

/// A corpus of entries `e0`, `e1`, …, each catching the mutants `m0` to `m5` its bits name.
fn of_bits(rows: &[u8]) -> Caught {
    rows.iter()
        .enumerate()
        .map(|(at, bits)| {
            let mutants = (0..6).filter(|m| bits & (1 << m) != 0);
            (format!("e{at}"), mutants.map(|m| format!("m{m}")).collect())
        })
        .collect()
}

fn agrees(rows: &[u8]) {
    let measured = of_bits(rows);
    let cover = cover(&measured);
    assert_eq!(cover.kept, brute_force(&measured), "{measured:?}");
    assert!(cover.missed.is_empty() && cover.searched, "{measured:?}");
}

// proptastic can't check its own CLI here: linking the library links its coverage callbacks into
// this test binary, which the fuzz tests rely on it not having. So every corpus of up to 4
// entries over 4 mutants is tried, then random ones of up to 8 over 6.
#[test]
fn the_cover_is_what_trying_every_set_of_entries_finds() {
    for count in 0..=4_u32 {
        for code in 0..16_u32.pow(count) {
            let rows: Vec<u8> = (0..count).map(|at| (code >> (4 * at) & 15) as u8).collect();
            agrees(&rows);
        }
    }
    let mut state = 0x5eed_u64;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    for _ in 0..2_000 {
        let count = next() % 9;
        let rows: Vec<u8> = (0..count).map(|_| (next() % 64) as u8).collect();
        agrees(&rows);
    }
}
