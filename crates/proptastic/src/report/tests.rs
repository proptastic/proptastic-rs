use std::path::Path;

use proptastic_files::choices::Choices;

use super::*;
use crate::attempt::Failure;

fn fact(key: &'static str, value: &str) -> Fact {
    Fact::new(key, value.to_string())
}

fn found(tries: u64) -> Found {
    Found {
        choices: Choices::parse("0/1").unwrap(),
        seed: 0x5eed,
        tries,
        discarded: 0,
        from_corpus: false,
        corpus: true,
        saved: false,
        failure: Failure::said("no"),
        shrink_steps: 0,
        shrunk: false,
        flaky: false,
        searched: false,
        replayed: false,
        saved_under: None,
    }
}

fn place() -> Place {
    Place {
        file: "tests/sort.rs".into(),
        line: 19,
        column: 9,
    }
}

#[test]
fn keys_align_on_the_colon_and_the_counterexample_keeps_two_spaces() {
    let facts = [
        fact("shrunk counterexample", "[0, 0]"),
        fact("pin it", ".example(vec![0_i32, 0_i32])"),
        fact("failed at", "tests/sort.rs:19:9"),
    ];
    assert_eq!(
        block("sort failed after 2 tries (seed 0x5eed)", &facts, &[], 100),
        "sort failed after 2 tries (seed 0x5eed)\n  shrunk counterexample: [0, 0]\n                 \
         pin it: .example(vec![0_i32, 0_i32])\n              failed at: tests/sort.rs:19:9"
    );
    assert_eq!(block("header", &[], &[], 100), "header");
}

#[test]
fn a_note_follows_its_value_as_a_comment() {
    let facts = [Fact {
        note: "Point(i64, i64)".into(),
        ..fact("counterexample", "Point(0, 1)")
    }];
    assert_eq!(
        block("h", &facts, &[], 100),
        "h\n  counterexample: Point(0, 1)  // Point(i64, i64)"
    );
    assert_eq!(
        block("h", &facts, &[], 20),
        "h\n  counterexample:\n    Point(0, 1)\n    // Point(i64, i64)"
    );
}

#[test]
fn a_value_on_several_lines_or_too_wide_stacks_every_fact() {
    let facts = [
        fact("counterexample", "[\n    1,\n]"),
        fact("pin it", ".example(1)"),
    ];
    assert_eq!(
        block("h", &facts, &[], 100),
        "h\n  counterexample:\n    [\n        1,\n    ]\n  pin it:\n    .example(1)"
    );
    // Two spaces, the longest key, a colon and a space, then the value: 22 fits in 22.
    let facts = [fact("counterexample", "1234"), fact("pin it", "1")];
    assert!(!stacks(&facts, 22));
    assert!(stacks(&facts, 21));
    let facts = [
        fact("counterexample", "1"),
        fact("pin it", "123456789012345"),
    ];
    assert!(!stacks(&facts, 33));
    assert!(stacks(&facts, 32));
    let wide = [
        fact("counterexample", "1"),
        fact("pin it", "\u{e9}".repeat(15).as_str()),
    ];
    assert!(!stacks(&wide, 33));
}

#[test]
fn a_line_for_copying_never_stacks_the_block() {
    let long = "x".repeat(200);
    for key in ["failed at", "rerun", "saved"] {
        let facts = [fact("counterexample", "1"), fact(key, &long)];
        assert!(!stacks(&facts, 100), "{key}");
    }
}

#[test]
fn a_warning_takes_no_part_in_the_alignment() {
    let facts = [fact("counterexample", "1")];
    assert_eq!(
        block("h", &facts, &["one:\ntwo"], 100),
        "h\n  counterexample: 1\n  ! one:\n    two"
    );
}

#[test]
fn the_header_says_how_the_input_was_found() {
    assert_eq!(
        header("sort", &found(1)),
        "sort failed after 1 try (seed 0x5eed)"
    );
    assert_eq!(
        header("sort", &found(1_234)),
        "sort failed after 1,234 tries (seed 0x5eed)"
    );
    let saved = Found {
        saved: true,
        ..found(0)
    };
    assert_eq!(
        header("sort", &saved),
        "sort failed on its saved counterexample (seed 0x5eed)"
    );
    let flaky = Found {
        flaky: true,
        ..found(1_234)
    };
    assert_eq!(
        header("sort", &flaky),
        "sort failed on try 1,234, then passed when that input ran again (seed 0x5eed)"
    );
    assert_eq!(warnings(&flaky, None), [FLAKY]);
    let unnamed = Some("value 1 of 2 has no name".to_string());
    assert_eq!(
        warnings(&flaky, unnamed),
        [FLAKY, "value 1 of 2 has no name"]
    );
    assert_eq!(warnings(&found(1), None), Vec::<String>::new());
}

#[cfg(feature = "zones")]
#[test]
fn a_counterexample_saved_under_another_tzdb_says_so_and_one_under_this_doesnt() {
    let now = crate::zones::tzdb();
    let saved_under = |tzdb: &str| Found {
        saved: true,
        saved_under: Some(tzdb.to_string()),
        ..found(0)
    };
    assert_eq!(
        warnings(&saved_under("1999z"), None),
        [format!(
            "saved under tzdb 1999z, replayed under {now}: a zone's rules may have changed, and \
             with them the value its choices draw"
        )]
    );
    assert_eq!(warnings(&saved_under(now), None), Vec::<String>::new());
    let replayed = Found {
        replayed: true,
        ..saved_under("1999z")
    };
    assert_eq!(
        warnings(&replayed, None),
        [other_tzdb_of_token("1999z", now)]
    );
    let flaky = Found {
        flaky: true,
        ..saved_under("1999z")
    };
    let unnamed = Some("value 1 of 2 has no name".to_string());
    let said = warnings(&flaky, unnamed);
    assert_eq!(said[0], FLAKY);
    assert_eq!(said.len(), 3);
    assert_eq!(said[2], "value 1 of 2 has no name");
}

#[test]
fn a_region_zone_s_tzdb_comes_before_the_pin() {
    let shown = Shown::of(&7_i32, false);
    let said = Said {
        shown: &shown,
        shrunk: false,
        seed: Some(0x5eed),
        replayed: false,
        at: None,
        rerun: None,
        replay: None,
        tzdb: Some("2026f"),
    };
    assert_eq!(
        said.facts(None, 100),
        [
            fact("counterexample", "7"),
            fact("tzdb", "2026f"),
            fact("pin it", ".example(7_i32)"),
        ]
    );
}

#[test]
fn the_width_is_columns_at_least_forty_else_a_hundred() {
    assert_eq!(width(None), 100);
    assert_eq!(width(Some(" 120 ")), 120);
    assert_eq!(width(Some("40")), 40);
    assert_eq!(width(Some("39")), 40);
    assert_eq!(width(Some("wide")), 100);
}

#[test]
fn the_facts_say_the_input_its_pin_where_it_failed_and_the_event() {
    let shown = Shown::of(&vec![0_i32, i32::MIN], false);
    let at = place();
    let said = Said {
        shown: &shown,
        shrunk: true,
        seed: Some(0x5eed),
        replayed: false,
        at: Some(&at),
        rerun: Some("PROPTASTIC_SEED=0x5eed cargo test -p sort --lib -- --exact sort".into()),
        replay: None,
        tzdb: None,
    };
    let saved = Path::new("target/proptastic/events/sort.json");
    assert_eq!(
        said.facts(Some(saved), 100),
        [
            fact("shrunk counterexample", "[0, i32::MIN]"),
            fact("pin it", ".example(vec![0_i32, i32::MIN])"),
            fact("failed at", "tests/sort.rs:19:9"),
            fact(
                "rerun",
                "PROPTASTIC_SEED=0x5eed cargo test -p sort --lib -- --exact sort"
            ),
            fact("saved", "target/proptastic/events/sort.json"),
        ]
    );
    let example = Said {
        shrunk: false,
        seed: None,
        replayed: false,
        at: None,
        rerun: None,
        ..said
    };
    assert_eq!(
        example.facts(None, 100),
        [fact("counterexample", "[0, i32::MIN]")]
    );
}

#[test]
fn an_event_s_values_keep_each_number_as_it_is() {
    let drawn = Shown::of(&(vec![0_i32, i32::MIN], 1_u64 << 32), true);
    let texts: Vec<String> = drawn.values().into_iter().map(|value| value.text).collect();
    assert_eq!(texts, ["[0, -2147483648]", "4294967296"]);
    assert_eq!(drawn.text(100), "[0, i32::MIN], 0x1_0000_0000");
    let written = Shown::written(&crate::integers::<u32>(), &u32::MAX);
    assert_eq!(written.values()[0].text, "4294967295");
    assert_eq!(written.text(100), "u32::MAX");
    let step = Form::call("deposit(", vec![u64::MAX.shown()], ")");
    let steps = Shown::stepped(|| format!("1. {}", step.flat()), None, None);
    assert_eq!(steps.text(100), "1. deposit(u64::MAX)");
    assert_eq!(steps.values()[0].text, "1. deposit(18446744073709551615)");
    let undrawn = Shown::undrawn("3/9");
    assert_eq!(undrawn.values()[0].text, "choices 3/9");
}

#[derive(Debug)]
struct Opaque;

impl SourceForm for Opaque {}

#[test]
fn an_input_with_no_source_form_pins_the_seed() {
    let shown = Shown::of(&Opaque, false);
    let said = Said {
        shown: &shown,
        shrunk: false,
        seed: Some(0x5eed),
        replayed: false,
        at: None,
        rerun: None,
        replay: None,
        tzdb: None,
    };
    assert_eq!(
        said.facts(None, 100),
        [
            fact("counterexample", "Opaque"),
            fact("pin it", ".seed(0x5eed)  // no source form for this input"),
        ]
    );
    assert_eq!(shown.pin(100), None);
}

#[test]
fn too_wide_the_facts_stack_and_the_values_break_to_fit() {
    let numbers: Vec<i64> = (0..4).map(|n| 1_000_000_000_000 + n).collect();
    let shown = Shown::of(&(numbers, true), true);
    let said = Said {
        shown: &shown,
        shrunk: false,
        seed: Some(1),
        replayed: false,
        at: None,
        rerun: None,
        replay: None,
        tzdb: None,
    };
    let facts = said.facts(None, 60);
    assert_eq!(
        facts[0].value,
        "[\n    1000000000000,\n    1000000000001,\n    1000000000002,\n    1000000000003,\n],\ntrue"
    );
    assert_eq!(
        facts[1].value,
        ".example((\n    vec![\n        1000000000000_i64,\n        1000000000001_i64,\n        \
         1000000000002_i64,\n        1000000000003_i64,\n    ],\n    true,\n))"
    );
    let flat = said.facts(None, 200);
    assert_eq!(
        flat[0].value,
        "[1000000000000, 1000000000001, 1000000000002, 1000000000003], true"
    );
}

#[test]
fn several_draws_are_shown_apart_and_listed_apart() {
    let shown = Shown::of(&(1_u8, "a".to_string()), true);
    assert_eq!(shown.text(usize::MAX), "1, \"a\"");
    assert_eq!(shown.text(6), "1, \"a\"");
    assert_eq!(shown.text(5), "1,\n\"a\"");
    let names: Vec<(Option<String>, String)> = shown
        .values()
        .into_iter()
        .map(|drawn| (drawn.name, drawn.text))
        .collect();
    assert_eq!(names, [(None, "1".into()), (None, "\"a\"".into())]);
    assert_eq!(
        shown.pin(usize::MAX).unwrap(),
        ".example((1_u8, \"a\".to_string()))"
    );
    let whole = Shown::of(&(1_u8, "a".to_string()), false);
    assert_eq!(whole.text(usize::MAX), "(1, \"a\")");
}

/// A value whose own words, as it shows them, take two lines.
#[derive(Debug)]
struct Lines;

impl SourceForm for Lines {
    fn shown(&self) -> Form {
        Form::text("one\ntwo")
    }
}

#[test]
fn a_draw_on_several_lines_puts_each_draw_on_its_own() {
    let shown = Shown::of(&(Lines, 1_u8), true);
    assert_eq!(shown.text(100), "one\ntwo,\n1");
}

#[test]
fn an_input_that_won_t_draw_again_is_shown_as_its_choices() {
    let shown = Shown::undrawn("3/9 1/1");
    assert_eq!(shown.text(usize::MAX), "choices 3/9 1/1");
    assert_eq!(shown.pin(usize::MAX), None);
    assert_eq!(shown.note(), "");
}

#[test]
fn a_property_s_domain_seen_through_its_showing_draws_as_it_does() {
    let heavy = crate::weighted(3, crate::booleans());
    assert_eq!(Through::<_, ByValue>::new(&heavy).weight(), 3);
    let edged = crate::integers::<u8>().at_most(9).edges([7]);
    let through = Through::<_, ByValue>::new(&edged);
    assert_eq!(through.plain_choices(&7), edged.plain_choices(&7));
    assert!(through.plain_choices(&7).is_some());
    assert!(!through.several());
    assert_eq!(through.draws(), 1);
    let drawn = crate::domains::sampled(&through, 5, 10);
    assert_eq!(drawn, crate::domains::sampled(&edged, 5, 10));
    let pairs = crate::IntoDomain::into_domain((crate::booleans(), crate::booleans()));
    let both = Through::<_, ByDomain>::new(&pairs);
    assert!(both.several());
    assert_eq!(both.draws(), 2);
    assert_eq!(both.showing(&(true, false)).values().len(), 2);
    let kept = crate::Domain::filter(pairs, |_| true);
    assert_eq!(Shown::written(&kept, &(true, false)).values().len(), 1);
}

/// A tuple struct whose source doesn't name its fields.
#[derive(Debug, crate::SourceForm)]
struct Point(i64, i64);

#[test]
fn a_value_its_domain_writes_names_the_types_whose_source_doesn_t_name_their_fields() {
    let points = crate::domain(|source| Point(source.draw(crate::integers()), 0));
    let shown = Shown::written(&points, &Point(1, 0));
    assert_eq!(shown.note(), "Point(i64, i64)");
}

fn names(names: &[&str]) -> Vec<Option<String>> {
    names.iter().map(|name| Some((*name).to_string())).collect()
}

#[test]
fn named_draws_are_named_on_their_line_in_the_event_and_in_the_pin() {
    let shown = Shown::of(&(1_u8, "a".to_string()), true).named(&names(&["n", "s"]));
    assert_eq!(shown.text(100), "n = 1, s = \"a\"");
    assert_eq!(
        shown.pin(100).unwrap(),
        ".example((/* n */ 1_u8, /* s */ \"a\".to_string()))"
    );
    assert_eq!(shown.values()[1].name.as_deref(), Some("s"));
    let one = Shown::of(&7_u8, false).named(&names(&["n"]));
    assert_eq!(one.text(100), "n = 7");
    assert_eq!(one.pin(100).unwrap(), ".example(7_u8)");
}

#[test]
fn one_draw_of_a_tuple_is_named_whole_and_its_pin_has_no_comment() {
    let pair = Shown::of(&(1_u8, 2_u8), false).named(&names(&["pair"]));
    assert_eq!(pair.text(100), "pair = (1, 2)");
    assert_eq!(pair.pin(100).unwrap(), ".example((1_u8, 2_u8))");
}

#[test]
fn names_that_aren_t_one_for_each_draw_or_for_no_drawn_value_name_nothing() {
    let several = Shown::of(&(1_u8, 2_u8), true);
    let unnamed = several.named(&names(&["pair"]));
    assert_eq!(unnamed.text(100), "1, 2");
    assert_eq!(unnamed.values()[0].name, None);
    let undrawn = Shown::undrawn("3/9").named(&names(&["n"]));
    assert_eq!(undrawn.text(100), "choices 3/9");
    let steps = Shown::stepped(|| "1. open()".to_string(), None, None).named(&names(&["n"]));
    assert_eq!(steps.text(100), "1. open()");
    assert_eq!(steps.values()[0].name, None);
}
