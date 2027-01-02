use proptastic_files::manifest;
use serde_json::json;

use super::*;

fn calls(text: &str, language: Language) -> bool {
    makes_one(&code(text, language), language)
}

fn ends(text: &str, language: Language) -> bool {
    ends_one(&code(text, language), language)
}

#[test]
fn a_call_is_one_in_each_languages_words() {
    for (language, text) in [
        (Language::Jvm, "forAll(integers())"),
        (Language::Jvm, "forAll <Int> (integers())"),
        (Language::Rust, "proptastic::for_all(integers())"),
        (Language::Rust, "for_all::<u8>(x)"),
        (Language::Swift, "try forAll(.int())"),
        (Language::Csharp, "Prop.ForAll(Any.Int())"),
        (Language::Csharp, "ForAll<int>(x)"),
        (Language::Fsharp, "forAll (Any.int ())"),
        (Language::Fsharp, "forAll ints |> check"),
        (Language::Fsharp, "forAll<int> ints"),
    ] {
        assert!(calls(text, language), "{language:?}: {text}");
    }
}

#[test]
fn a_word_thats_no_call_isnt_one() {
    for (language, text) in [
        (
            Language::Jvm,
            "import static io.proptastic.Proptastic.forAll;",
        ),
        (Language::Jvm, "fun forAll(x: Int) = 1"),
        (Language::Rust, "use proptastic::{for_all, integers};"),
        (Language::Rust, "pub fn for_all(x: u8) {}"),
        (Language::Rust, "for_all_of(x); wait_for_all(x)"),
        (Language::Swift, "func forAll(_ x: Int) {}"),
        (Language::Fsharp, "let inline forAll x = x"),
        (Language::Fsharp, "let y = x.forAll"),
        (Language::Fsharp, "forAll |> ignore"),
    ] {
        assert!(!calls(text, language), "{language:?}: {text}");
    }
}

#[test]
fn whats_in_a_comment_or_a_string_is_no_code() {
    for (language, text) in [
        (
            Language::Jvm,
            "// forAll(x)\n/* /* forAll(x) */ 'a' \"forAll(x)\"",
        ),
        (
            Language::Jvm,
            "char q = '\"'; var s = \"\"\"\n \" forAll(x) \\\n\"\"\";",
        ),
        (Language::Jvm, "\"a \\\" forAll(x)\""),
        (
            Language::Rust,
            "/* /* */ for_all(x) */ '\"' b'\\'' '\\u{22}' // for_all(x)",
        ),
        (
            Language::Rust,
            "r#\"a \" for_all(x)\"# br\"\\\" r\"for_all(x)\"",
        ),
        (
            Language::Swift,
            "/* /* */ forAll(x) */ #\"a \" forAll(x)\"#",
        ),
        (
            Language::Csharp,
            "@\"\\\" + $@\"a \"\" ForAll(x)\" + \"ForAll(x)\"",
        ),
        (
            Language::Fsharp,
            "(* (* *) forAll (x) *) \"forAll (x)\" // forAll (x)",
        ),
        (Language::Rust, "/* never closed for_all(x)"),
        (Language::Rust, "\"never closed for_all(x)"),
    ] {
        assert!(!calls(text, language), "{language:?}: {text}");
    }
}

#[test]
fn code_goes_on_after_whats_left_out() {
    for (language, text) in [
        (Language::Jvm, "/* a */ \"b\" '\\\\' forAll(x)"),
        (Language::Rust, "fn a<'a>(x: &'a str) { for_all(x) } // '"),
        (Language::Rust, "'a' '\\n' r\"\\\" br#\"\"\"# for_all(x)"),
        (Language::Rust, "let r#type = 1; for_all(x)"),
        (Language::Swift, "#if DEBUG\nforAll(x)"),
        (Language::Csharp, "@\"a \"\"b\"\"\" ; ForAll(x)"),
        (
            Language::Fsharp,
            "let times = (*) in let x' = 'a' in forAll x'",
        ),
        (Language::Fsharp, "let f (x: 'a) = forAll x"),
    ] {
        assert!(calls(text, language), "{language:?}: {text}");
    }
}

/// Each comment, string and character is a space, and the rest is as it was.
#[test]
fn only_code_is_left() {
    for (language, text, left) in [
        (Language::Jvm, "a/* b */c//d\ne", "a c \ne"),
        (Language::Jvm, "a/* /* */b", "a b"),
        (Language::Jvm, "a/*/b*/c", "a c"),
        (Language::Jvm, "a\"\"\" \" \"\"\"b", "a b"),
        (Language::Jvm, "a\"b\\\"c\"d", "a d"),
        (Language::Jvm, "a'\"'b'\\''c'\\u0022'd'é'e", "a b c d e"),
        (Language::Rust, "a/* /* é */ */b", "a b"),
        (Language::Rust, "f(*x)", "f(*x)"),
        (Language::Rust, "&'a b, 'c", "&'a b, 'c"),
        (Language::Rust, "(r#\"a\"b\"#c", "( c"),
        (Language::Rust, "(r\"\\\"c", "( c"),
        (Language::Rust, "(br\"\\\"c", "( c"),
        (Language::Rust, "r#type", "r#type"),
        (Language::Swift, "(\"a\\\"b\"c", "( c"),
        (Language::Swift, "(#\"a\"b\"#c", "( c"),
        (Language::Csharp, "(@\"a\"\"b\"c\"", "( c "),
        (Language::Csharp, "(@\"a\"b\"c\"", "( b "),
        (Language::Csharp, "(@\"a", "( "),
        (Language::Fsharp, "(*)(*(* a *)*)b", "(*) b"),
        (Language::Fsharp, "x' y", "x' y"),
    ] {
        assert_eq!(code(text, language), left, "{language:?}: {text}");
    }
    assert_eq!(character("'a str"), 0);
    assert_eq!(character("'"), 0);
}

#[test]
fn a_chain_ends_in_check_or_follows() {
    for (language, text, ended) in [
        (Language::Jvm, "forAll(x)\n  . checkOrdering(y)", true),
        (Language::Jvm, "forAll(x).follows(model)", true),
        (Language::Jvm, "forAll(x); check(y)", false),
        (Language::Rust, "for_all(x).check_equals(y)", true),
        (Language::Rust, "for_all(x); // .check(y)", false),
        (Language::Csharp, "ForAll(x).Check(y)", true),
        (Language::Csharp, "ForAll(x).check(y)", false),
        (Language::Fsharp, "forAll x |> check (fun y -> y)", true),
        (Language::Fsharp, "forAll x |> recheck", false),
    ] {
        assert_eq!(ends(text, language), ended, "{language:?}: {text}");
    }
}

fn file(path: &str) -> Calls {
    Calls {
        kept_out: None,
        path: path.to_string(),
        language: Language::of(path).unwrap(),
        ends: true,
    }
}

fn property(class: &str, at: Option<&str>) -> Property {
    let property = json!({
        "id": "i", "class": class, "method": "m", "signature": "s", "key": "k", "domains": "d",
        "seed": "0x1", "seeded": "random", "tries": 1, "budget": null, "profile": "local",
        "at": at.map(|path| json!({"path": path, "line": 1})),
    });
    let manifest = json!({
        "schema": "proptastic.manifest/v1", "edition": "rust", "properties": [property],
    });
    let read = manifest::parse(&manifest.to_string()).unwrap();
    read.properties.into_iter().next().unwrap()
}

#[test]
fn a_property_is_in_the_file_its_manifest_places_it_in() {
    for (path, class, at, held) in [
        (
            "core/src/test/java/a/STest.java",
            "x",
            Some("a/STest.java"),
            true,
        ),
        (
            "core/src/test/java/a/STest.java",
            "x",
            Some("b/STest.java"),
            false,
        ),
        ("core/src/test/java/a/STest.java", "a.STest$In", None, true),
        ("core/src/test/java/a/STest.java", "a.STests", None, false),
        ("src/tests.rs", "x", Some("crates/shop/src/tests.rs"), true),
        ("crates/shop/src/tests.rs", "x", Some("src/tests.rs"), true),
        (
            "crates/shop/src/tests.rs",
            "x",
            Some("crates/till/src/tests.rs"),
            false,
        ),
        ("crates/shop/src/mytests.rs", "x", Some("tests.rs"), false),
        (
            "Tests/ShopTests/Deep/Sorts.swift",
            "x",
            Some("ShopTests/Sorts.swift"),
            true,
        ),
        (
            "Shop.Tests/Sorts.cs",
            "x",
            Some("C:\\w\\Shop.Tests\\Sorts.cs"),
            true,
        ),
        ("Shop.Tests/Sorts.cs", "x", None, false),
        (
            "Tests/Sorts.swift",
            "x",
            Some("ShopTests/Other.swift"),
            false,
        ),
    ] {
        let found = file(path).has(&property(class, at));
        assert_eq!(found, held, "{path} {class} {at:?}");
    }
}

#[test]
fn a_file_is_named_as_its_readers_know_it() {
    assert_eq!(file("src/test/java/a/STest.java").name(), "STest.java");
    assert_eq!(
        file("crates/shop/src/tests.rs").name(),
        "crates/shop/src/tests.rs"
    );
    assert_eq!(
        file("core/src/docsTest/kotlin/src/a/STest.kt")
            .class()
            .as_deref(),
        Some("src.a.STest")
    );
    for path in [
        "src/main/java/a/STest.java",
        "src/STest.java",
        "src/test/STest.java",
        "STest.java",
    ] {
        assert_eq!(file(path).class(), None, "{path}");
    }
    assert_eq!(file("src/test/resources/STest.java").class(), None);
    let unended = Calls {
        path: "src/test/java/STest".to_string(),
        ..file("STest.java")
    };
    assert_eq!(unended.class(), None);
}

#[test]
fn the_walk_leaves_out_what_builds_write_and_builds_of_their_own() {
    let dir = std::env::temp_dir().join(format!("proptastic-calls-{}", std::process::id()));
    let call = "forAll(x).check()";
    for path in [
        "app/src/test/java/build/ATest.java",
        "app/src/main/java/Main.java",
        "app/src/test/resources/Other.java",
        "app/build/src/test/java/BTest.java",
        ".git/src/test/java/CTest.java",
        "nested/src/test/java/DTest.java",
        "src/test/kotlin/ETest.kt",
        "src/test/java/Sorts.swift",
    ] {
        let file = dir.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, call).unwrap();
    }
    std::fs::write(dir.join("nested/settings.gradle"), "").unwrap();
    // what isn't text isn't read, and a link isn't followed
    std::fs::write(dir.join("src/test/java/FTest.java"), b"\xff forAll(x)").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(dir.join("app"), dir.join("linked")).unwrap();
    let names = |languages| -> Vec<String> {
        let found = under(&dir, languages);
        found.iter().map(|calls| calls.name().to_string()).collect()
    };
    assert_eq!(names(&[Language::Jvm]), ["ATest.java", "ETest.kt"]);
    assert_eq!(names(&[Language::Swift]), ["Sorts.swift"]);
    std::fs::remove_dir_all(dir).unwrap();
}

/// A project's own directory in the system's temporary one, with `files` in it.
fn written(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("proptastic-{name}-{}", std::process::id()));
    for (path, text) in files {
        let file = dir.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }
    dir
}

#[test]
fn rusts_sources_are_those_of_the_members_within_the_directory() {
    let call = "fn a() { for_all(x).check(y) }";
    let shop =
        format!("#[path = \"more.inc\"]\nmod more;\n#[path = \"../../shared.rs\"]\nmod b;\n{call}");
    let dir = written(
        "crates",
        &[
            ("shop/src/lib.rs", &shop),
            ("shop/src/more.inc", call),
            ("shared.rs", call),
            ("eu/till/src/lib.rs", call),
            ("tools/readme.txt", ""),
        ],
    );
    let package = |name: &str| Package {
        defaults: Default::default(),
        name: name.to_string(),
        dir: dir.join(name),
        targets: vec![proptastic_hosts::cargo::Target {
            kind: "lib".to_string(),
            name: name.to_string(),
            root: dir.join(name).join("src/lib.rs"),
        }],
    };
    let workspace = Workspace {
        root: dir.clone(),
        target: dir.join("target"),
        proptastic: true,
        packages: vec![package("shop"), package("eu/till")],
    };
    let names = |within: &str| -> Vec<String> {
        let found = in_crates(&workspace, &dir.join(within));
        found.iter().map(|calls| calls.name().to_string()).collect()
    };
    let shared = dir.join("shared.rs").display().to_string();
    // a file from outside the directory is named whole
    assert_eq!(names("shop"), [shared.as_str(), "src/lib.rs"]);
    assert_eq!(names("eu/till"), ["src/lib.rs"]);
    assert_eq!(names("eu"), ["till/src/lib.rs"]);
    // where no member is within it, they're all the workspace's
    let all = ["eu/till/src/lib.rs", "shared.rs", "shop/src/lib.rs"];
    assert_eq!(names("tools"), all);
    std::fs::remove_dir_all(dir).unwrap();
}
