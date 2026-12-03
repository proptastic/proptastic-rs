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

#[test]
fn the_cover_is_the_fewest_entries_that_catch_every_mutant_caught() {
    let measured = caught(&[
        ("a", &["m1"]),
        ("b", &["m1", "m2"]),
        ("c", &["m2", "m3"]),
        ("d", &[]),
    ]);
    let chosen: Vec<String> = cover(&measured).into_iter().collect();
    assert_eq!(chosen, ["b", "c"]);
    let tie = caught(&[("b", &["m1"]), ("a", &["m1"])]);
    assert_eq!(cover(&tie).into_iter().collect::<Vec<_>>(), ["a"]);
    assert!(cover(&Caught::new()).is_empty());
}

#[test]
fn mutastics_record_is_read_by_key_and_entry() {
    let read = matrix(
        "k\ta\tm1\tcaught\tfresh\nk\ta\tm2\tpassed\tstale\nk\tb\tm1\tdiscarded\tfresh\nj\tc\tm9\tcaught\tfresh\nbad\n",
    );
    assert_eq!(read.len(), 2);
    assert_eq!(read["k"]["a"].iter().collect::<Vec<_>>(), ["m1"]);
    assert!(read["k"]["b"].is_empty());
    assert_eq!(read["j"]["c"].len(), 1);
}

#[test]
fn an_orphans_cause_is_read_from_its_key() {
    let orphan = |name: &str, key: Option<&str>| Kept {
        dir: PathBuf::from("/corpus").join(name),
        property: key.map(|key| corpus::Description {
            key: key.to_string(),
            domain: String::new(),
            shape: String::new(),
        }),
        entries: Vec::new(),
    };
    assert_eq!(
        cause(&orphan("id.years", None)),
        "an .id(…) changed, or its property is gone"
    );
    assert_eq!(
        cause(&orphan("x", Some("Sort#sorts()"))),
        "renamed tests? give them .id(…)"
    );
    assert_eq!(key_of(&orphan("dir", Some(""))), "dir");
    assert_eq!(inputs(1), "1 input");
    assert_eq!(inputs(1_000), "1,000 inputs");
}
