use super::*;
use proptastic_files::manifest::{At, Profile, Property, Seeded};
use std::path::{Path, PathBuf};

fn property(class: &str, method: &str, at: Option<(&str, u32)>) -> Named {
    Named::from(Property {
        id: format!("{class}#{method}()"),
        class: class.into(),
        method: method.into(),
        signature: format!("{method}()"),
        key: format!("{class}#{method}()"),
        domains: String::new(),
        seed: "0x1".into(),
        seeded: Seeded::Random,
        tries: 100,
        budget: None,
        profile: Profile::Local,
        at: at.map(|(path, line)| At {
            path: path.into(),
            line,
        }),
        task: None,
    })
}

fn module(path: &str) -> Module {
    Module {
        dir: PathBuf::from("/work"),
        files: PathBuf::from("/work/build/proptastic"),
        path: path.into(),
    }
}

fn known() -> Vec<Known> {
    let sort = "com/example/SortTest.java";
    vec![
        (
            module(":"),
            property("com.example.SortTest", "sortKeepsSize", Some((sort, 31))),
        ),
        (
            module(":"),
            property("com.example.SortTest", "sortIsOrdered", Some((sort, 44))),
        ),
        (
            module(":core"),
            property("com.example.BankTest", "sortKeepsSize", None),
        ),
        (
            module(":core"),
            property(
                "com.example.Outer$Inner",
                "balances",
                Some(("com/example/Outer.java", 9)),
            ),
        ),
    ]
}

fn args(line: &str) -> Vec<String> {
    line.split(' ').map(str::to_string).collect()
}

fn ids(chosen: &[&Known]) -> Vec<String> {
    chosen.iter().map(|(_, p)| p.id.clone()).collect()
}

#[test]
fn nothing_named_is_every_property() {
    let known = known();
    assert_eq!(chosen(&known, &[], &[], &[]).unwrap().len(), 4);
}

#[test]
fn a_property_is_named_by_its_id_its_header_or_its_method_when_one_has_it() {
    let known = known();
    let by = |name: &str| ids(&chosen(&known, &[name], &[], &args("run")).unwrap());
    assert_eq!(
        by("com.example.SortTest#sortIsOrdered()"),
        ["com.example.SortTest#sortIsOrdered()"]
    );
    assert_eq!(
        by("SortTest#sortKeepsSize"),
        ["com.example.SortTest#sortKeepsSize()"]
    );
    assert_eq!(by("Inner#balances"), ["com.example.Outer$Inner#balances()"]);
    assert_eq!(
        by("sortIsOrdered"),
        ["com.example.SortTest#sortIsOrdered()"]
    );
    let twice = chosen(
        &known,
        &["sortIsOrdered", "SortTest#sortIsOrdered"],
        &[],
        &[],
    )
    .unwrap();
    assert_eq!(twice.len(), 1);
}

/// A Rust property of the manifest's: its binary id, its test's path, and its function's name.
fn rust(binary: &str, path: &str) -> Known {
    let (parent, name) = path.rsplit_once("::").unwrap_or(("", path));
    let class = if parent.is_empty() {
        binary.to_string()
    } else {
        format!("{binary} {parent}")
    };
    let mut property = property(&class, name, None);
    property.id = format!("{binary} {path}");
    (module(""), property)
}

#[test]
fn a_rust_property_is_named_by_its_id_its_header_its_path_or_its_function() {
    let known = vec![
        rust("bank", "account::tests::sort_keeps_size"),
        rust("bank::transfers", "a_transfer_keeps_the_total"),
        rust("teller::bin/teller", "tests::prints"),
    ];
    let by = |name: &str| ids(&chosen(&known, &[name], &[], &args("run")).unwrap());
    let sort = ["bank account::tests::sort_keeps_size"];
    assert_eq!(by("bank account::tests::sort_keeps_size"), sort);
    assert_eq!(by("tests::sort_keeps_size"), sort);
    assert_eq!(by("account::tests::sort_keeps_size"), sort);
    assert_eq!(by("sort_keeps_size"), sort);
    assert_eq!(
        by("a_transfer_keeps_the_total"),
        ["bank::transfers a_transfer_keeps_the_total"]
    );
    assert_eq!(header(&known[1].1), "a_transfer_keeps_the_total");
    assert_eq!(header(&known[2].1), "tests::prints");
    let line = args("run --only=tests::sort_keeps_sise");
    let close = chosen(&known, &["tests::sort_keeps_sise"], &[], &line).unwrap_err();
    assert!(
        close
            .message
            .contains("There's one called tests::sort_keeps_size."),
        "{}",
        close.message
    );
    let line = args("run --only=account::tests::sort_keeps_sise");
    let path = chosen(&known, &["account::tests::sort_keeps_sise"], &[], &line).unwrap_err();
    assert!(
        path.message
            .contains("There's one called account::tests::sort_keeps_size."),
        "{}",
        path.message
    );
}

#[test]
fn a_name_two_properties_have_asks_for_an_id() {
    let known = known();
    let line = args("run --only=sortKeepsSize");
    let error = chosen(&known, &["sortKeepsSize"], &[], &line).unwrap_err();
    assert_eq!(error.code, Code::UnknownProperty);
    assert_eq!(
        error.message,
        "sortKeepsSize is the name of 2 properties: com.example.SortTest#sortKeepsSize() and \
         com.example.BankTest#sortKeepsSize(). Name one by its id:\n  proptastic run \
         --only='com.example.SortTest#sortKeepsSize()'"
    );
    let unwritten = chosen(&known, &["sortKeepsSize"], &[], &[]).unwrap_err();
    assert!(unwritten.message.ends_with("Name one by its id."));
}

#[test]
fn a_name_no_property_has_offers_the_close_one_or_lists_them() {
    let known = known();
    let line = args("run . --only sortIsOrderd");
    let error = chosen(&known, &["sortIsOrderd"], &[], &line).unwrap_err();
    assert_eq!(
        error.message,
        "there's no property sortIsOrderd. There's one called sortIsOrdered.\n  proptastic run . \
         --only sortIsOrdered"
    );
    let far = chosen(&known, &["frobnicate"], &[], &line).unwrap_err();
    assert_eq!(
        far.message,
        "there's no property frobnicate. The properties proptastic knows here: \
         com.example.SortTest#sortKeepsSize(), com.example.SortTest#sortIsOrdered(), \
         com.example.BankTest#sortKeepsSize() and com.example.Outer$Inner#balances()."
    );
}

#[test]
fn a_line_is_the_forall_on_it_by_a_path_ending_in_the_manifests() {
    let known = known();
    let at = |line: &str| ids(&chosen(&known, &[], &[line], &[]).unwrap());
    assert_eq!(
        at("src/test/java/com/example/SortTest.java:44"),
        ["com.example.SortTest#sortIsOrdered()"]
    );
    assert_eq!(
        at("com/example/SortTest.java:31"),
        ["com.example.SortTest#sortKeepsSize()"]
    );
    assert_eq!(
        at(r"src\test\java\com\example\Outer.java:9"),
        ["com.example.Outer$Inner#balances()"]
    );
    let both = chosen(&known, &["sortIsOrdered"], &["Outer.java:9"], &[]).unwrap();
    assert_eq!(both.len(), 2);
    // A property named and on a line given too, or on a line given twice, is chosen once.
    let once = chosen(&known, &["sortIsOrdered"], &["SortTest.java:44"], &[]).unwrap();
    assert_eq!(ids(&once), ["com.example.SortTest#sortIsOrdered()"]);
    let twice = chosen(&known, &[], &["SortTest.java:44", "SortTest.java:44"], &[]).unwrap();
    assert_eq!(ids(&twice), ["com.example.SortTest#sortIsOrdered()"]);
}

#[test]
fn a_line_without_a_forall_in_c_sharp_says_its_word() {
    let mut property = known()[0].clone();
    if let Some(at) = property.1.at.as_mut() {
        at.path = "Sorting/SortTests.cs".to_string();
        at.line = 20;
    }
    let error = chosen(&[property], &[], &["SortTests.cs:22"], &[]).unwrap_err();
    assert_eq!(
        error.message,
        "no property's ForAll is on line 22 of SortTests.cs. There's one on line 20."
    );
}

#[test]
fn a_line_without_a_forall_names_the_lines_or_files_with_one() {
    let known = known();
    let typed = "src/test/java/com/example/SortTest.java:40";
    let line = args(&format!("run --at={typed}"));
    let error = chosen(&known, &[], &[typed], &line).unwrap_err();
    assert_eq!(error.code, Code::NoPropertyAt);
    assert_eq!(
        error.message,
        "no property's forAll is on line 40 of src/test/java/com/example/SortTest.java. There are \
         forAll calls on lines 31 and 44:\n  proptastic run \
         --at=src/test/java/com/example/SortTest.java:44"
    );
    let one = chosen(&known, &[], &["com/example/Outer.java:3"], &[]).unwrap_err();
    assert!(chosen(&known, &[], &["example/Outer.java:9"], &[]).is_ok());
    assert!(chosen(&known, &[], &["xample/Outer.java:9"], &[]).is_err());
    assert_eq!(
        one.message,
        "no property's forAll is on line 3 of com/example/Outer.java. There's one on line 9."
    );
    let elsewhere = chosen(&known, &[], &["Cart.java:3"], &[]).unwrap_err();
    assert_eq!(
        elsewhere.message,
        "no property's forAll is in Cart.java. The files with one: com/example/Outer.java and \
         com/example/SortTest.java."
    );
    let nowhere = vec![known[2].clone()];
    let error = chosen(&nowhere, &[], &["Cart.java:3"], &[]).unwrap_err();
    assert!(
        error
            .message
            .ends_with("No property here says where its forAll is.")
    );
}

#[test]
fn before_a_first_run_a_name_waits_for_it() {
    let line = args("run shop --only sortKeepsSize --seed=0x1");
    let error = chosen(&[], &["sortKeepsSize"], &[], &line).unwrap_err();
    assert_eq!(error.code, Code::UnknownProperty);
    assert_eq!(
        error.message,
        "there's no property sortKeepsSize yet: proptastic learns which tests are properties on a \
         first run, which runs every test. To run them all, and register them:\n  proptastic run \
         shop --seed=0x1"
    );
}

#[test]
fn a_list_past_ten_says_how_many_more() {
    let names: Vec<String> = (1..=12).map(|n| format!("p{n}")).collect();
    assert_eq!(
        listed(names.iter().map(String::as_str)),
        "p1, p2, p3, p4, p5, p6, p7, p8, p9, p10, and 2 more"
    );
    assert_eq!(listed(["a"].into_iter()), "a");
}

#[test]
fn a_command_names_a_property_by_its_header_when_that_is_its_alone() {
    let java = known();
    assert_eq!(name_in(&java, &java[1].1), "SortTest#sortIsOrdered");
    assert_eq!(name_in(&java, &java[0].1), "SortTest#sortKeepsSize");
    let rust = vec![
        rust("bank", "tests::keeps"),
        rust("teller", "tests::keeps"),
        rust("bank::transfers", "sums"),
        rust("teller::sums", "sums_up"),
    ];
    assert_eq!(name_in(&rust, &rust[0].1), "bank tests::keeps");
    assert_eq!(name_in(&rust, &rust[1].1), "teller tests::keeps");
    assert_eq!(name_in(&rust, &rust[2].1), "sums");
    let nested = self::rust("teller::sums", "tests::sums");
    let shadowed = vec![rust[2].clone(), nested];
    assert_eq!(name_in(&shadowed, &shadowed[0].1), "bank::transfers sums");
    assert_eq!(name_in(&shadowed, &shadowed[1].1), "tests::sums");
    let mut by_id = rust[2].clone();
    by_id.1.id = "sums".into();
    let mut called_sums = rust[3].clone();
    called_sums.1.method = "sums".into();
    called_sums.1.id = "teller::sums sums".into();
    let id_is_its_header = vec![by_id, called_sums];
    assert_eq!(
        name_in(&id_is_its_header, &id_is_its_header[1].1),
        "teller::sums sums"
    );
}

/// A Rust workspace on disk, `bank` and `teller` each with a `src/lib.rs`, and a property in each
/// on line 3.
fn workspace_on_disk() -> (PathBuf, Vec<Known>) {
    let root = std::env::temp_dir().join(format!("proptastic-select-{}", std::process::id()));
    let mut known = Vec::new();
    for package in ["bank", "teller"] {
        std::fs::create_dir_all(root.join(package).join("src")).unwrap();
        std::fs::write(root.join(package).join("src/lib.rs"), "").unwrap();
        let mut property = rust(package, "tests::keeps");
        property.1.at = Some(At {
            path: format!("{package}/src/lib.rs"),
            line: 3,
        });
        known.push(property);
    }
    (std::fs::canonicalize(root).unwrap(), known)
}

#[test]
fn a_rust_line_is_read_from_where_it_was_typed() {
    let (root, known) = workspace_on_disk();
    let bank = root.join("bank");
    let at = |cwd: &Path, typed: &str| {
        let rooted = Rooted { root: &root, cwd };
        chosen_in(&known, &[], &[typed], &args("explain"), Some(rooted)).map(|c| ids(&c))
    };
    assert_eq!(at(&bank, "src/lib.rs:3").unwrap(), ["bank tests::keeps"]);
    assert_eq!(
        at(&root, "teller/src/lib.rs:3").unwrap(),
        ["teller tests::keeps"]
    );
    let whole = root.join("teller/src/lib.rs").display().to_string();
    assert_eq!(
        at(&bank, &format!("{whole}:3")).unwrap(),
        ["teller tests::keeps"]
    );
    assert_eq!(at(&root, "src/lib.rs:3").unwrap().len(), 2);
    assert_eq!(at(&root.join("nowhere"), "src/lib.rs:3").unwrap().len(), 2);
    let gone = root.join("gone");
    let unrooted = Rooted {
        root: &gone,
        cwd: &bank,
    };
    let read = chosen_in(&known, &[], &["src/lib.rs:3"], &[], Some(unrooted)).unwrap();
    assert_eq!(read.len(), 2);
    assert_eq!(at(&root, "bank/src").unwrap_err().code, Code::NoPropertyAt);
    let typed = "src/lib.rs:4";
    let line = args(&format!("explain --at={typed}"));
    let rooted = Rooted {
        root: &root,
        cwd: &bank,
    };
    let error = chosen_in(&known, &[], &[typed], &line, Some(rooted)).unwrap_err();
    assert_eq!(
        error.message,
        "no property's for_all is on line 4 of src/lib.rs. There's one on line 3:\n  proptastic \
         explain --at=src/lib.rs:3"
    );
    let outside = Rooted {
        root: &bank,
        cwd: &root,
    };
    let error = chosen_in(&known, &[], &["Cart.rs:1"], &[], Some(outside)).unwrap_err();
    assert_eq!(
        error.message,
        "no property's for_all is in Cart.rs. The files with one: bank/src/lib.rs and \
         teller/src/lib.rs."
    );
    let error = chosen_in(&known, &[], &["teller/src/lib.rs:3"], &[], Some(outside));
    assert!(error.is_ok());
    std::fs::remove_dir_all(root).ok();
}

#[test]
fn a_nested_or_named_property_is_named_from_its_outermost_class_its_innermost_or_its_display_name()
{
    let mut named = property("com.example.SortTest$WhenSorting", "keepsSizeNamed", None);
    named.display_name = Some("sorting keeps every element".into());
    let mut twin = property("com.example.CartTest$WhenSorting", "keepsSizeNamed", None);
    twin.display_name = Some("carts keep every line".into());
    let known = vec![
        (module(":"), named),
        (module(":"), twin),
        rust("bank", "tests::inner::keeps_size_deep"),
    ];
    let by = |name: &str| ids(&chosen(&known, &[name], &[], &args("run")).unwrap());
    let sorting = ["com.example.SortTest$WhenSorting#keepsSizeNamed()"];
    assert_eq!(by("SortTest$WhenSorting#keepsSizeNamed"), sorting);
    assert_eq!(by("sorting keeps every element"), sorting);
    assert_eq!(
        by("carts keep every line"),
        ["com.example.CartTest$WhenSorting#keepsSizeNamed()"]
    );
    let deep = ["bank tests::inner::keeps_size_deep"];
    assert_eq!(by("tests::inner::keeps_size_deep"), deep);
    assert_eq!(by("inner::keeps_size_deep"), deep);
    assert_eq!(by("keeps_size_deep"), deep);
    for shared in ["WhenSorting#keepsSizeNamed", "keepsSizeNamed"] {
        let several = chosen(&known, &[shared], &[], &args("run")).unwrap_err();
        assert!(
            several
                .message
                .starts_with(&format!("{shared} is the name of 2 properties")),
            "{}",
            several.message
        );
    }
    assert_eq!(
        name_in(&known, &known[0].1),
        "SortTest$WhenSorting#keepsSizeNamed"
    );
}

/// A property of each edition, its name in its own shape: Java's with a parameter and a nested
/// class, Rust's with a space and `::`, Swift's ending `()`.
fn every_edition() -> Vec<Known> {
    let mut nested = property("codec.TextTest$WhenLong", "decodesRoundTrip", None);
    nested.id = "codec.TextTest$WhenLong#decodesRoundTrip(java.util.List)".into();
    nested.display_name = Some("a * survives a round trip".into());
    let mut swift = property("CodecTests.TextTests", "roundTrip()", None);
    swift.id = "CodecTests.TextTests/roundTrip()".into();
    vec![
        (
            module(":"),
            property("codec.HeaderTest", "readsRoundTrip", None),
        ),
        (module(":"), nested),
        rust("codec", "text::tests::round_trip"),
        rust("codec::slow", "round_trip_slowly"),
        (module(""), swift),
    ]
}

/// The ids `line` chooses among `known`, or what it says.
fn selects(known: &[Known], line: &str) -> Result<Vec<String>, String> {
    let args: Vec<String> = line.split('|').map(str::to_string).collect();
    let Ok(crate::line::Asked::Command(read)) = crate::line::read(&args) else {
        panic!("{line} isn't a command");
    };
    selected(known, &read, &args)
        .map(|chosen| ids(&chosen))
        .map_err(|failure| failure.message)
}

#[test]
fn a_star_is_any_run_of_characters_and_nothing_else_is_special() {
    for (pattern, name) in [
        ("*", ""),
        ("*", "a b"),
        ("a*", "a"),
        ("*a", "a"),
        ("a*c", "ac"),
        ("a*c", "abcbc"),
        ("*b*b*", "abcb"),
        ("**", "x"),
        ("*.Text$*(*)", "codec.Text$Inner#a(int)"),
        ("é*", "é::à"),
        ("keeps", "keeps"),
    ] {
        assert!(matches(pattern, name), "{pattern} {name}");
    }
    for (pattern, name) in [
        ("a*", "ba"),
        ("*a", "ab"),
        ("ab*b", "ab"),
        ("a*b*c", "acb"),
        ("*b*b*", "abc"),
        ("a.c*", "abc"),
        ("a?*", "ab"),
        ("[ab]*", "a"),
        ("A*", "ab"),
        ("keeps", "keeps it"),
    ] {
        assert!(!matches(pattern, name), "{pattern} {name}");
    }
}

#[test]
fn a_pattern_chooses_every_property_it_matches_in_each_editions_names() {
    let known = every_edition();
    let by = |pattern: &str| selects(&known, &format!("run|--only={pattern}")).unwrap();
    let header = "codec.HeaderTest#readsRoundTrip()";
    let nested = "codec.TextTest$WhenLong#decodesRoundTrip(java.util.List)";
    let text = "codec text::tests::round_trip";
    let slow = "codec::slow round_trip_slowly";
    let swift = "CodecTests.TextTests/roundTrip()";
    assert_eq!(by("*RoundTrip*"), [header, nested]);
    assert_eq!(by("codec.*"), [header, nested]);
    assert_eq!(by("*(java.util.List)"), [nested]);
    assert_eq!(by("TextTest$*"), [nested]);
    assert_eq!(by("a * survives*"), [nested]);
    assert_eq!(by("codec *"), [text]);
    assert_eq!(by("text::*"), [text]);
    assert_eq!(by("codec::*"), [slow]);
    assert_eq!(by("round_trip*"), [text, slow]);
    assert_eq!(by("CodecTests.*"), [swift]);
    assert_eq!(by("*roundTrip()"), [swift]);
    assert_eq!(by("*").len(), 5);
    // Named and matched too, it's chosen once, in the order asked.
    let both = selects(
        &known,
        "run|--only=roundTrip()|--only=*Trip*|--only=codec.*",
    );
    assert_eq!(both.unwrap(), [swift, header, nested]);
}

/// A Swift property, from 1.2.0 named by its suites as its events' `property` is (decision 180),
/// is still chosen by the names it had: its test's alone, as the manifest's `method` has it, the
/// parentheses Swift Testing's carries included, and its innermost suite's.
#[test]
fn a_swift_property_is_chosen_by_its_suites_its_innermost_one_or_its_test_alone() {
    let swift = |class: &str, method: &str| {
        let mut property = property(class, method, None);
        property.id = format!("{class}/{method}");
        (module(""), property)
    };
    let known = vec![
        swift("LedgerTests.Outer.Inner", "keepsSize()"),
        swift("LedgerTests.LedgerCase", "testTotalOfOne"),
    ];
    let by = |name: &str| selects(&known, &format!("run|--only={name}"));
    let nested = "LedgerTests.Outer.Inner/keepsSize()";
    let xctest = "LedgerTests.LedgerCase/testTotalOfOne";
    for name in [
        nested,
        "Outer.Inner/keepsSize()",
        "Inner/keepsSize()",
        "keepsSize()",
    ] {
        assert_eq!(by(name).unwrap(), [nested], "{name}");
    }
    for name in [xctest, "LedgerCase/testTotalOfOne", "testTotalOfOne"] {
        assert_eq!(by(name).unwrap(), [xctest], "{name}");
    }
    let said = by("keepsSize").unwrap_err();
    assert!(said.contains("There's one called keepsSize()."), "{said}");
}

#[test]
fn a_name_that_is_exactly_one_wins_over_the_pattern_it_would_be() {
    let mut starred = property("codec.StarTest", "stars", None);
    starred.display_name = Some("a * b".into());
    let known = vec![
        (module(":"), property("codec.StarTest", "a and b", None)),
        (module(":"), starred.clone()),
        (module(":"), property("codec.StarTest", "sums", None)),
    ];
    let by = |name: &str| selects(&known, &format!("run|--only={name}"));
    assert_eq!(by("a * b").unwrap(), ["codec.StarTest#stars()"]);
    assert_eq!(by("a *").unwrap().len(), 2);
    // Two are called just that, so it's their name, which several have, and no pattern.
    let mut twin = starred;
    twin.property.id = "codec.OtherTest#stars()".into();
    let known = [known, vec![(module(":"), twin)]].concat();
    let several = selects(&known, "run|--only=a * b").unwrap_err();
    assert!(
        several.starts_with("a * b is the name of 2 properties: "),
        "{several}"
    );
}

#[test]
fn an_id_with_a_star_of_its_own_is_that_property_and_no_pattern() {
    // A Kotlin test's name may hold a `*`.
    let known = vec![
        (module(":"), property("codec.StarTest", "a * b", None)),
        (module(":"), property("codec.StarTest", "a and b", None)),
    ];
    let by = |id: &str| selects(&known, &format!("run|--only={id}")).unwrap();
    assert_eq!(by("codec.StarTest#a * b()"), ["codec.StarTest#a * b()"]);
    assert_eq!(by("codec.StarTest#a *").len(), 2);
}

#[test]
fn a_pattern_that_matches_nothing_is_an_error_with_a_wider_one_or_the_properties() {
    let known = known();
    assert_eq!(
        selects(&known, "fuzz|--for=30m|--only=Keeps*").unwrap_err(),
        "no property matches Keeps*, which has to match a whole name. *Keeps* matches 2:\n  \
         proptastic fuzz --for=30m --only='*Keeps*'"
    );
    let listed = "The properties proptastic knows here: com.example.SortTest#sortKeepsSize(), \
                  com.example.SortTest#sortIsOrdered(), com.example.BankTest#sortKeepsSize() and \
                  com.example.Outer$Inner#balances().";
    for option in ["only", "skip"] {
        assert_eq!(
            selects(&known, &format!("run|--{option}=*Parser*")).unwrap_err(),
            format!("no property matches *Parser*. {listed}")
        );
    }
}

#[test]
fn skip_takes_the_same_forms_and_wins_over_only_and_at() {
    let known = known();
    let ids = |line: &str| selects(&known, line).unwrap();
    let ordered = "com.example.SortTest#sortIsOrdered()";
    let bank = "com.example.BankTest#sortKeepsSize()";
    let inner = "com.example.Outer$Inner#balances()";
    assert_eq!(ids("run|--skip=*SortTest*"), [bank, inner]);
    assert_eq!(ids("run|--skip=balances|--skip=*Keeps*"), [ordered]);
    assert_eq!(ids("run|--only=*sort*|--skip=*Keeps*"), [ordered]);
    assert_eq!(
        ids("run|--at=SortTest.java:44|--only=balances|--skip=Inner#balances"),
        [ordered]
    );
    // One that's a property, though none of those chosen, changes nothing.
    assert_eq!(ids("run|--only=balances|--skip=*Keeps*"), [inner]);
    let several = selects(&known, "run|--skip=sortKeepsSize").unwrap_err();
    assert!(
        several.ends_with(
            "Name one by its id:\n  proptastic run --skip='com.example.SortTest#sortKeepsSize()'"
        ),
        "{several}"
    );
    let close = selects(&known, "run|--skip=sortIsOrderd").unwrap_err();
    assert!(
        close.ends_with("\n  proptastic run --skip=sortIsOrdered"),
        "{close}"
    );
}

#[test]
fn a_skip_that_leaves_nothing_says_so_and_the_line_without_it() {
    let known = known();
    let said = |line: &str| selects(&known, line).unwrap_err();
    assert_eq!(
        said("fuzz|--for=30m|--only=*Keeps*|--skip=*sort*"),
        "--skip leaves out every property --only chose, so there's none left: \
         com.example.SortTest#sortKeepsSize() and com.example.BankTest#sortKeepsSize(). Without \
         it:\n  proptastic fuzz --for=30m --only='*Keeps*'"
    );
    let at = said("run|--at|SortTest.java:44|--skip|*|--only=balances");
    assert!(
        at.starts_with("--skip leaves out every property --only and --at chose, "),
        "{at}"
    );
    assert!(
        at.ends_with("\n  proptastic run --at SortTest.java:44 --only=balances"),
        "{at}"
    );
    let every = said("run|--skip=*");
    assert!(
        every.starts_with("--skip leaves out every property here, "),
        "{every}"
    );
    assert!(
        every.ends_with(". Without it:\n  proptastic run"),
        "{every}"
    );
}

#[test]
fn before_a_first_run_a_pattern_or_a_skip_waits_for_it() {
    let said = selects(&[], "run|--skip=*Slow*|--only|*Trip*|--seed=0x1").unwrap_err();
    assert!(
        said.starts_with("there's no property *Trip* yet: "),
        "{said}"
    );
    assert!(said.ends_with("\n  proptastic run --seed=0x1"), "{said}");
    let skip = selects(&[], "run|--skip=*Slow*").unwrap_err();
    assert!(
        skip.starts_with("there's no property *Slow* yet: "),
        "{skip}"
    );
}

#[test]
fn explain_takes_a_name_and_never_a_pattern() {
    let error = chosen_in(&known(), &["*Keeps*"], &[], &args("explain"), None).unwrap_err();
    assert!(
        error.message.starts_with("there's no property *Keeps*. "),
        "{}",
        error.message
    );
}

/// A C# manifest's property of `class`, its test written `method`, its id spelling each space,
/// comma or parenthesis in it a `_`, as an F# test's is.
fn csharp(class: &str, method: &str) -> Known {
    let mut written = property(class, method, None);
    written.id = format!("{class}#{}", method.replace([' ', ',', '(', ')'], "_"));
    (module(""), written)
}

#[test]
fn an_fsharp_property_is_named_with_its_spaces_or_with_its_ids_underscores() {
    let known = vec![
        csharp(
            "Codec.Tests.HeaderTests",
            "any bytes read as a header or none",
        ),
        csharp("Codec.Tests.HeaderTests", "AnyBytesSizeABlock"),
    ];
    let by = |name: &str| ids(&chosen(&known, &[name], &[], &args("run")).unwrap());
    let header = ["Codec.Tests.HeaderTests#any_bytes_read_as_a_header_or_none"];
    for name in [
        "Codec.Tests.HeaderTests#any_bytes_read_as_a_header_or_none",
        "Codec.Tests.HeaderTests#any bytes read as a header or none",
        "HeaderTests#any bytes read as a header or none",
        "HeaderTests#any_bytes_read_as_a_header_or_none",
        "any bytes read as a header or none",
        "any_bytes_read_as_a_header_or_none",
    ] {
        assert_eq!(by(name), header, "{name}");
    }
    let skipped = selects(
        &known,
        "run|--skip=Codec.Tests.HeaderTests#any bytes read as a header or none",
    );
    assert_eq!(
        skipped.unwrap(),
        ["Codec.Tests.HeaderTests#AnyBytesSizeABlock"]
    );
}

#[test]
fn a_name_as_written_wins_over_another_spelled_as_its_id_and_two_so_spelled_ask_for_an_id() {
    let known = vec![
        csharp("Bank.SpacedTests", "keeps the total"),
        csharp("Bank.PlainTests", "keeps_the_total"),
    ];
    let by = |name: &str| chosen(&known, &[name], &[], &args("run")).map(|chosen| ids(&chosen));
    assert_eq!(
        by("keeps the total").unwrap(),
        ["Bank.SpacedTests#keeps_the_total"]
    );
    assert_eq!(
        by("keeps_the_total").unwrap(),
        ["Bank.PlainTests#keeps_the_total"]
    );
    let several = by("keeps the,total").unwrap_err();
    assert!(
        several.message.starts_with(
            "keeps the,total is the name of 2 properties: Bank.SpacedTests#keeps_the_total and \
             Bank.PlainTests#keeps_the_total"
        ),
        "{}",
        several.message
    );
}

#[test]
fn only_a_csharp_id_spells_its_spaces_and_parentheses_as_underscores() {
    let java = property("com.example.SortTest", "keeps(int)", None);
    let known = vec![(module(":"), java), rust("bank", "tests::keeps_size")];
    for name in [
        "com.example.SortTest#keeps_int__",
        "SortTest#keeps_int_",
        "bank_tests::keeps_size",
    ] {
        let unknown = chosen(&known, &[name], &[], &args("run")).unwrap_err();
        assert!(
            unknown
                .message
                .starts_with(&format!("there's no property {name}.")),
            "{}",
            unknown.message
        );
    }
}
