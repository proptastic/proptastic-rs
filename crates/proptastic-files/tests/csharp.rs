//! What the C# library left after one run, read through the crate as the CLI will: the manifest,
//! each property's event and counterexample, and the corpus. The files are the library's own, made
//! at proptastic-dotnet 39736ae by `tests/fixtures/csharp/SortTests.cs`, in a test project of its
//! own run by `dotnet test` with `PROPTASTIC_COMMANDS=proptastic`: one property passes, and one
//! finds a counterexample. The manifest is in `bin/proptastic` beside the project's `.csproj`, and
//! the corpus in `.proptastic`, as the C# edition keeps them.

use std::path::PathBuf;

use proptastic_files::corpus;
use proptastic_files::counterexamples;
use proptastic_files::events::{self, Event};
use proptastic_files::id;
use proptastic_files::manifest::{self, At, Edition, Profile, Seeded};

fn project() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/csharp")
}

fn dir() -> PathBuf {
    project().join("bin/proptastic")
}

const KEEPS: &str = "Sort.Tests.SortTests#KeepsSize";
const REVERSES: &str = "Sort.Tests.SortTests#Reverses";

#[test]
fn the_manifest_is_the_csharp_editions_and_names_each_property() {
    let manifest = manifest::read(&dir()).unwrap().unwrap();
    assert_eq!(manifest.edition, Edition::Csharp);
    let ids: Vec<&str> = manifest.properties.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, [KEEPS, REVERSES]);
    let reverses = manifest.property(REVERSES).unwrap();
    assert_eq!(reverses.class, "Sort.Tests.SortTests");
    assert_eq!(reverses.method, "Reverses");
    assert_eq!(reverses.key, REVERSES);
    assert_eq!(reverses.seeded, Seeded::Random);
    assert_eq!(reverses.profile, Profile::Local);
    assert_eq!(
        reverses.at,
        Some(At {
            path: "SortTests.cs".into(),
            line: 13
        })
    );
}

#[test]
fn the_found_counterexample_has_one_id_in_its_file_and_its_event() {
    let manifest = manifest::read(&dir()).unwrap().unwrap();
    let saved = counterexamples::read(&dir(), REVERSES).unwrap().unwrap();
    let Some(Event::Failed(failed)) = events::read(&dir(), REVERSES).unwrap() else {
        panic!("{REVERSES} failed");
    };
    let written = saved.id.clone().unwrap();
    assert_eq!(failed.id.as_deref(), Some(written.as_str()));
    assert_eq!(id::compute(REVERSES, saved.choices.text()), written);
    assert_eq!(failed.seed.as_deref(), Some(saved.seed_text().as_str()));
    assert_eq!(saved.seed_text(), manifest.property(REVERSES).unwrap().seed);
    assert_eq!(
        failed.rerun.as_deref(),
        Some("proptastic run --only='Sort.Tests.SortTests#Reverses' --seed=0x2ca310bf6277ed17")
    );
    assert_eq!(counterexamples::read(&dir(), KEEPS).unwrap(), None);
}

#[test]
fn the_passing_property_says_how_sure_it_is() {
    let Some(Event::Passed(passed)) = events::read(&dir(), KEEPS).unwrap() else {
        panic!("{KEEPS} passed");
    };
    assert_eq!(passed.tries, 100);
    assert_eq!(passed.how_sure.unwrap().unit, "tries");
}

#[test]
fn the_corpus_is_each_propertys_key_and_fingerprint() {
    let manifest = manifest::read(&dir()).unwrap().unwrap();
    let kept = corpus::read(&project().join(corpus::DIR)).unwrap();
    assert_eq!(kept.len(), 2);
    for property in &manifest.properties {
        let dir = corpus::dir(&project().join(corpus::DIR), &property.key);
        let found = kept.iter().find(|kept| kept.dir == dir).unwrap();
        let described = found.property.clone().unwrap();
        assert_eq!(described.key, property.key);
        assert_eq!(described.shape, property.domains);
        assert_eq!(described.domain, corpus::fingerprint(&property.domains));
    }
}
