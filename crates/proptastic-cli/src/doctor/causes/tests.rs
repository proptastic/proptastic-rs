use super::super::calls;
use super::*;

/// What keeps `text`'s properties out, the build leaving the tag `slow` out.
fn kept(text: &str, language: Language) -> Option<Cause> {
    of(text, &calls::code(text, language), language, &|tag| {
        tag == "slow"
    })
}

fn unmarked(function: &str, fix: &str) -> Option<Cause> {
    Some(Cause::Unmarked {
        function: function.to_string(),
        fix: fix.to_string(),
    })
}

#[test]
fn a_mark_that_passes_every_test_over_is_the_cause() {
    for (language, mark, text) in [
        (
            Language::Rust,
            "#[ignore]",
            "#[test]\n#[ignore]\nfn a() { for_all(x) }",
        ),
        (
            Language::Rust,
            "#[ignore]",
            "#[test] #[ignore = \"slow\"] fn a() { for_all(x) }",
        ),
        (
            Language::Jvm,
            "@Disabled",
            "@Disabled(\"slow\")\nclass A { @Test void a() { forAll(x); } }",
        ),
        (
            Language::Jvm,
            "@Ignore",
            "class A { @Ignore @Test public void a() { forAll(x); } }",
        ),
        (
            Language::Swift,
            ".disabled(…)",
            "@Test(.disabled(\"slow\")) func a() { forAll(x) }",
        ),
        (
            Language::Csharp,
            "Skip",
            "class A { [Fact(Skip = \"slow\")] public void A() { ForAll(x); } }",
        ),
        (
            Language::Csharp,
            "[Ignore]",
            "class A { [Test, Order(1)] [Ignore(\"slow\")] public void B() { ForAll(x); } }",
        ),
        (
            Language::Jvm,
            "@Ignore",
            "class A { @Ignore @Test public void a() { forAll (x); } }",
        ),
    ] {
        assert_eq!(kept(text, language), Some(Cause::Ignored(mark)), "{text}");
    }
}

#[test]
fn one_test_that_runs_is_enough_for_no_cause() {
    for (language, text) in [
        (
            Language::Rust,
            "#[test] #[ignore] fn a() { for_all(x) } #[test] fn b() { for_all(x) }",
        ),
        (
            Language::Rust,
            "fn a() { for_all(x) } #[test] fn b() { for_all(x) }",
        ),
        (
            Language::Jvm,
            "class A { @Disabled @Test void a() { forAll(x); } @Test void b() { forAll(x); } }",
        ),
        (
            Language::Jvm,
            "class A { @Tag(\"slow\") @Test void a() { forAll(x); } @Test void b() { forAll(x); } }",
        ),
        (
            Language::Jvm,
            "class A { @DisabledOnOs(WINDOWS) @Test void a() { forAll(x); } }",
        ),
        // a mark of the statement before, and a name that's no mark
        (
            Language::Rust,
            "#[ignore] use a::b; #[test] fn b() { for_all(x) }",
        ),
        (
            Language::Csharp,
            "class A { [Fact] public void B() { if (Skip) { ForAll(x); } } }",
        ),
    ] {
        assert_eq!(kept(text, language), None, "{text}");
    }
}

#[test]
fn a_tag_is_a_cause_only_where_the_build_leaves_it_out() {
    let tagged = |tag: &str| {
        let text = format!("class A {{ @Test @Tag(\"{tag}\") void a() {{ forAll(x); }} }}");
        kept(&text, Language::Jvm)
    };
    assert_eq!(tagged("slow"), Some(Cause::Tagged("slow".to_string())));
    assert_eq!(tagged("quick"), None);
    for text in [
        "class A { @Test @Tag(SLOW) @Tag( \"slow\") void a() { forAll(x); } }",
        "class A { @Test @Tag(\"slow\") void a() { forAll(x); } } // @Tag(\"",
    ] {
        let found = Some(Cause::Tagged("slow".to_string()));
        assert_eq!(kept(text, Language::Jvm), found, "{text}");
    }
    let unclosed = "class A { @Test @Tag(\"slow) void a() { forAll(x); } }";
    assert_eq!(kept(unclosed, Language::Jvm), None);
}

#[test]
fn a_function_no_framework_runs_is_named_with_what_would_make_it_a_test() {
    for (language, text, name, fix) in [
        (
            Language::Rust,
            "#[allow(dead_code)]\nfn a() { for_all(x) }",
            "a",
            "put #[test] on a",
        ),
        (
            Language::Jvm,
            "import org.junit.jupiter.api.Test;\nclass A { void sorts() { if (b) { forAll(x); } } }",
            "sorts",
            "put @Test on sorts",
        ),
        (
            Language::Jvm,
            "import org.junit.jupiter.api.Test\nclass A { fun sorts() = forAll(x).check { } }",
            "sorts",
            "put @Test on sorts",
        ),
        (
            Language::Swift,
            "import Testing\nfunc sorts() { forAll(x) }",
            "sorts",
            "put @Test on sorts",
        ),
        (
            Language::Swift,
            "import XCTest\nclass A: XCTestCase { func sorts() { forAll(x) } }",
            "sorts",
            "start with test the name of sorts",
        ),
    ] {
        assert_eq!(kept(text, language), unmarked(name, fix), "{text}");
    }
}

/// What's in brackets ends no statement, and names no function.
#[test]
fn a_function_is_found_past_the_brackets_before_it() {
    for (language, text, name, fix) in [
        (
            Language::Rust,
            "fn a(b: [u8; 3]) { for_all(x) }",
            "a",
            "put #[test] on a",
        ),
        (
            Language::Rust,
            "#[ inline ] fn a() { for_all(x) }",
            "a",
            "put #[test] on a",
        ),
        (
            Language::Jvm,
            "import org.junit.jupiter.api.*;\nclass A { @DisplayName(of(1)) void sorts () { forAll(x); } }",
            "sorts",
            "put @Test on sorts",
        ),
        (
            Language::Jvm,
            "import org.junit.jupiter.api.*;\nclass A { @SuppressWarnings(a) Map<K, V> sorts() { forAll(x); } }",
            "sorts",
            "put @Test on sorts",
        ),
        (
            Language::Jvm,
            "import org.junit.jupiter.api.*;\nclass A { @DisplayName(of(1) + of(2)) void sorts() { forAll(x); } }",
            "sorts",
            "put @Test on sorts",
        ),
        (
            Language::Jvm,
            "class A { @org.junit.jupiter.api.Tag(\"a\") void sorts() { forAll(x); } }",
            "sorts",
            "put @Test on sorts",
        ),
        (
            Language::Csharp,
            "using Xunit;\nclass A { [Trait(a, b)] public List<(int, int)> Sorts() { ForAll(x); } }",
            "Sorts",
            "put [Fact] on Sorts",
        ),
        (
            Language::Csharp,
            "using Xunit;\nclass A { [Trait(\"a\", \"b\")] public void Sorts() { ForAll(x); } }",
            "Sorts",
            "put [Fact] on Sorts",
        ),
        (
            Language::Csharp,
            "using NUnit.Framework;\nclass A { public void Sorts() => ForAll(x).Check(y); }",
            "Sorts",
            "put [Test] on Sorts",
        ),
    ] {
        assert_eq!(kept(text, language), unmarked(name, fix), "{text}");
    }
}

#[test]
fn a_function_that_could_be_a_test_is_no_cause() {
    for (language, text) in [
        // its own mark, or the framework's rule for names
        (Language::Rust, "#[tokio::test] async fn a() { for_all(x) }"),
        (Language::Rust, "#[rstest] fn a() { for_all(x) }"),
        (
            Language::Swift,
            "import XCTest\nclass A: XCTestCase { func testA() { forAll(x) } }",
        ),
        (
            Language::Swift,
            "import Testing\n@Test(\"it sorts\") func a() { forAll(x) }",
        ),
        (
            Language::Csharp,
            "using Xunit; class A { [Trait(\"a\", \"b\"), Fact] void B() { ForAll(x); } }",
        ),
        (
            Language::Csharp,
            "using NUnit.Framework; [TestFixture] class A { void B() { ForAll(x); } }",
        ),
        (Language::Rust, "#[doc::test] fn a() { for_all(x) }"),
        (
            Language::Jvm,
            "import org.junit.jupiter.api.*;\nclass A { @CsvSource({b}) void a() { forAll(x); } }",
        ),
        // another calls it
        (
            Language::Rust,
            "fn a() { for_all(x) } #[test] fn b() { a() }",
        ),
        (
            Language::Swift,
            "import Testing\nclass A { init() { forAll(x) } }",
        ),
        // in no function, or a framework that isn't known here
        (
            Language::Jvm,
            "import org.junit.jupiter.api.*; class A { Object a = forAll(x); }",
        ),
        (
            Language::Jvm,
            "import org.junit.jupiter.api.*; class A { Runnable a = sorted(() -> { forAll(x); }); }",
        ),
        (Language::Csharp, "using Xunit; if (ready) { ForAll(x); }"),
        (
            Language::Jvm,
            "import org.testng.annotations.*; class A { void a() { forAll(x); } }",
        ),
        (Language::Fsharp, "let sorts () = forAll ints |> check"),
        (Language::Rust, "fn a() {}"),
    ] {
        assert_eq!(kept(text, language), None, "{text}");
    }
}

#[test]
fn a_feature_is_read_from_the_files_own_gate() {
    assert_eq!(
        feature("//! Laws.\n#![cfg(feature = \"props\")]\n"),
        Some("props")
    );
    for spaced in [
        "#![cfg(feature=\"props\")]",
        "#![cfg(feature = \"props\" )]",
    ] {
        assert_eq!(feature(spaced), Some("props"), "{spaced}");
    }
    for other in [
        "#![cfg(all(feature = \"props\", unix))]",
        "#[cfg(feature = \"props\")]",
        "#![cfg(feature = \"props\", x)]",
        "#![cfg(unix)]",
        "#![cfg(featured)]",
        "#![cfg(feature = props)]",
        "#![cfg(feature = \"props",
    ] {
        assert_eq!(feature(other), None, "{other}");
    }
}

fn builds(files: &[(&str, &str)]) -> Builds {
    let owned = |(name, text): &(&str, &str)| ((*name).to_string(), (*text).to_string());
    Builds {
        files: files.iter().map(owned).collect(),
        all: true,
    }
}

#[test]
fn a_build_leaves_out_the_tags_it_says() {
    for (name, text) in [
        (
            "build.gradle",
            "useJUnitPlatform { excludeTags 'slow', 'db' }",
        ),
        (
            "build.gradle.kts",
            "useJUnitPlatform { excludeTags(\"db\", \"slow\") }",
        ),
        ("pom.xml", "<excludedGroups>db, slow</excludedGroups>"),
    ] {
        let build = builds(&[(name, text)]);
        assert!(build.leave_out("slow"), "{text}");
        assert!(!build.leave_out("slo"), "{text}");
    }
    for (name, text) in [
        ("build.gradle", "includeTags 'slow'"),
        ("build.gradle", "def tag = 'slow'\nexcludeTags 'db'"),
        ("pom.xml", "slow<excludedGroups>db</excludedGroups>"),
    ] {
        assert!(!builds(&[(name, text)]).leave_out("slow"), "{text}");
    }
}

#[test]
fn gradle_finds_no_junit_5_test_where_no_build_file_names_a_framework() {
    let jupiter = "import org.junit.jupiter.api.Test;";
    let plain = ("build.gradle.kts", "plugins { java }");
    let found = Some(Cause::NoPlatform("build.gradle.kts".to_string()));
    assert_eq!(builds(&[plain]).no_platform(jupiter), found);
    assert_eq!(builds(&[plain]).no_platform("import org.junit.Test;"), None);
    let chosen = ("rules.gradle", "test { useJUnitPlatform() }");
    assert_eq!(builds(&[plain, chosen]).no_platform(jupiter), None);
    assert_eq!(builds(&[("pom.xml", "")]).no_platform(jupiter), None);
    let mut part = builds(&[plain]);
    part.all = false;
    assert_eq!(part.no_platform(jupiter), None);
}

/// Every build file is read, one that isn't UTF-8 too, and nothing is said of a framework where a
/// build above or beside this one could choose it.
#[test]
fn a_projects_build_files_are_read_and_whether_theyre_all_there_are() {
    let own = format!("proptastic-builds-{}", std::process::id());
    let above = std::env::temp_dir().join(own);
    let dir = above.join("shop");
    let files = |written: &[(&str, &[u8])]| -> Builds {
        std::fs::remove_dir_all(&above).ok();
        std::fs::create_dir_all(&dir).unwrap();
        let mut files = BTreeSet::new();
        for (name, text) in written {
            let file = dir.join(name);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(&file, text).unwrap();
            files.insert(file);
        }
        Builds::of(&dir, &files)
    };
    let plain: (&str, &[u8]) = ("build.gradle", b"plugins { id 'java' }");
    let names = |builds: &Builds| -> Vec<String> {
        builds.files.iter().map(|(name, _)| name.clone()).collect()
    };

    let build = files(&[
        plain,
        (
            "pom.xml",
            b"<!-- caf\xe9 --><excludedGroups>slow</excludedGroups>",
        ),
        ("A.java", b""),
    ]);
    assert_eq!(names(&build), ["build.gradle", "pom.xml"]);
    assert!(build.leave_out("slow"));
    assert!(build.all);
    assert!(!files(&[plain, ("settings.gradle", b"includeBuild 'rules'")]).all);
    assert!(!files(&[plain, ("buildSrc/build.gradle", b"")]).all);
    let both: [(&str, &[u8]); 3] = [
        plain,
        ("settings.gradle", b"includeBuild 'rules'"),
        ("buildSrc/build.gradle", b""),
    ];
    assert!(!files(&both).all);
    for settings in ["settings.gradle", "settings.gradle.kts"] {
        files(&[plain]);
        std::fs::write(above.join(settings), "").unwrap();
        assert!(!Builds::of(&dir, &BTreeSet::new()).all, "{settings}");
        std::fs::remove_file(above.join(settings)).unwrap();
        assert!(Builds::of(&dir, &BTreeSet::new()).all, "{settings}");
    }
    std::fs::remove_dir_all(&above).unwrap();
}
