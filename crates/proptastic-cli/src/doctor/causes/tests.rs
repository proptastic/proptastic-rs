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
        // another calls it
        (
            Language::Rust,
            "fn a() { for_all(x) } #[test] fn b() { a() }",
        ),
        // in no function, or a framework that isn't known here
        (
            Language::Jvm,
            "import org.junit.jupiter.api.*; class A { Object a = forAll(x); }",
        ),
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
    assert_eq!(feature("#![cfg(feature=\"props\")]"), Some("props"));
    for other in [
        "#![cfg(all(feature = \"props\", unix))]",
        "#[cfg(feature = \"props\")]",
        "#![cfg(feature = \"props\", x)]",
        "#![cfg(unix)]",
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
    assert!(!builds(&[("build.gradle", "includeTags 'slow'")]).leave_out("slow"));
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
