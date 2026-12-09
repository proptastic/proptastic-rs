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
fn a_prune_says_when_a_cover_is_not_the_fewest_or_misses_a_mutant() {
    let fewest = cover::cover(&caught(&[("a", &["m1"]), ("b", &["m1", "m2"])]));
    let mut said = Said::default();
    said.add("Sort#sorts()", &fewest);
    said.dropped = 1;
    assert_eq!(
        said.lines("matrix.tsv"),
        [
            "the minimal cover from matrix.tsv keeps 1 input that catches every mutant any entry \
          caught; 1 dropped"
        ]
    );
    let mut said = Said::default();
    said.add(
        "Sort#sorts()",
        &cover::within(&caught(&[("a", &["m1"]), ("b", &["m2"])]), 0),
    );
    let apart: Caught = (0..=CAP)
        .map(|at| (format!("e{at:02}"), BTreeSet::from([format!("m{at:02}")])))
        .collect();
    said.add("Merge#merges()", &cover::cover(&apart));
    said.add("Merge#again()", &cover::within(&apart, 1));
    said.dropped = 1_000;
    assert_eq!(
        said.lines("matrix.tsv"),
        [
            "the cover from matrix.tsv keeps 34 inputs; 1,000 dropped",
            "Sort#sorts(): the search for the fewest stopped after 1,000,000 steps, so its 2 \
             inputs catch every mutant any entry caught but may not be the fewest",
            "Merge#merges(): no 16 inputs catch every mutant any entry caught, so the 16 kept, \
             picked greedily, miss 1 mutant: m16",
            "Merge#again(): the search for a cover stopped after 1,000,000 steps, so the 16 \
             kept, picked greedily, miss 1 mutant: m16",
        ]
    );
    let mut said = Said::default();
    let wide: Caught = (0..CAP + 2)
        .map(|at| (format!("e{at:02}"), BTreeSet::from([format!("m{at:02}")])))
        .collect();
    said.add("Wide#wide()", &cover::cover(&wide));
    assert!(
        said.caveats[0].ends_with("miss 2 mutants: m16 and m17"),
        "{}",
        said.caveats[0]
    );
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
