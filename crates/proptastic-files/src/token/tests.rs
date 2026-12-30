use super::*;

const PROPERTY: &str = "sort::sort_keeps_size";

fn choices(text: &str) -> Choices {
    Choices::parse(text).unwrap()
}

fn token(text: &str) -> Token {
    Token::of(PROPERTY, &choices(text), None).unwrap()
}

#[test]
fn its_check_is_a_new_id_s_and_its_choices_have_no_bounds() {
    let text = "1/1 124/255 0/1 0/9 0/9 0/1 7/7";
    let id = id::compute(PROPERTY, text);
    let check = &id[1..];
    let token = token(text);
    assert_eq!(token.to_string(), format!("pt1_{check}_1_124_z4_7"));
    assert_eq!(token.shown(), format!("pt1_{check}_…"));
    assert_eq!((token.len(), token.is_empty()), (7, false));
}

#[test]
fn one_zero_is_written_as_it_is_and_no_choices_as_nothing() {
    assert!(token("0/1 1/1 0/1").to_string().ends_with("_0_1_0"));
    let none = token("");
    assert_eq!(none.to_string().len(), "pt1_50f2b393".len());
    assert_eq!(none.shown(), none.to_string());
    assert!(none.is_empty());
}

#[test]
fn a_token_read_is_the_one_written() {
    for text in [
        "",
        "0/1",
        "0/1 0/1",
        "3/9 0/1 0/1 0/1 18446744073709551615/18446744073709551615",
    ] {
        let written = token(text);
        let read = Token::parse(&written.to_string()).unwrap();
        assert_eq!(read, written);
        assert_eq!(read.choices().len(), choices(text).len());
        assert!(
            read.choices()
                .choices()
                .iter()
                .all(|one| one.bound == u64::MAX)
        );
        assert!(read.fits(PROPERTY, choices(text).choices()));
    }
}

#[test]
fn a_zone_s_token_ends_in_its_tzdb() {
    let made = Token::of(PROPERTY, &choices("3/9"), Some("2026e")).unwrap();
    assert!(made.to_string().ends_with("_3_tz2026e"));
    let read = Token::parse(&made.to_string()).unwrap();
    assert_eq!((read.tzdb(), read.len()), (Some("2026e"), 1));
    assert_eq!(token("3/9").tzdb(), None);
}

#[test]
fn a_tzdb_a_token_can_t_hold_is_left_out() {
    let under = |version| Token::of(PROPERTY, &choices("3/9"), Some(version)).unwrap();
    for version in ["2026-E", "", "2026e2026e2026e2026e1"] {
        assert_eq!(under(version), token("3/9"), "{version}");
    }
    let longest = "2026e2026e2026e2026e";
    assert_eq!(under(longest).tzdb(), Some(longest));
}

#[test]
fn a_token_holds_a_million_choices_at_most() {
    let zeros = |count| Choices::from(vec![Choice { value: 0, bound: 1 }; count]);
    assert!(Token::of(PROPERTY, &zeros(1_000_000), None).is_some());
    assert!(Token::of(PROPERTY, &zeros(1_000_001), None).is_none());
    let read = |said: &str| Token::parse(said).map(|token| token.len());
    assert_eq!(read("pt1_50f2b393_z1000000"), Some(1_000_000));
    assert_eq!(read("pt1_50f2b393_1_z999999"), Some(1_000_000));
    assert_eq!(read("pt1_50f2b393_z1000001"), None);
    assert_eq!(read("pt1_50f2b393_z1000000_1"), None);
    assert_eq!(read("pt1_50f2b393_z99999999999999999999"), None);
}

#[test]
fn a_token_not_written_as_it_would_be_is_refused() {
    for said in [
        "",
        "50f2b393",
        "pt2_50f2b393_1",
        "pt1_50f2b39_1",
        "pt1_50f2b3933_1",
        "pt1_50f2b39g_1",
        "pt1_50F2B393_1",
        "pt1_50f2b393_",
        "pt1_50f2b393_01",
        "pt1_50f2b393_x",
        "pt1_50f2b393_z",
        "pt1_50f2b393_z1",
        "pt1_50f2b393_0_0",
        "pt1_50f2b393_1_tz",
        "pt1_50f2b393_1_tz2026E",
        "pt1_50f2b393_tz2026e_1",
        "pt1_50f2b393_tz2026e_tz2026f",
    ] {
        assert_eq!(Token::parse(said), None, "{said}");
    }
}

#[test]
fn only_pt_digits_and_an_underscore_mean_a_token() {
    for said in ["pt1_", "pt1_50f2b39", "pt2_x", "pt12_"] {
        assert!(Token::looks_like(said), "{said}");
    }
    for said in ["", "pt1", "pt_1", "pt1x_", "xpt1_", "false", "true"] {
        assert!(!Token::looks_like(said), "{said}");
    }
}

#[test]
fn it_fits_a_try_that_starts_with_its_choices_under_their_bounds() {
    let token = token("1/1 124/255");
    let fits = |property: &str, text| token.fits(property, choices(text).choices());
    assert!(fits(PROPERTY, "1/1 124/255"));
    assert!(fits(PROPERTY, "1/1 124/255 0/1"));
    assert!(!fits("another", "1/1 124/255"));
    assert!(!fits(PROPERTY, "1/1 124/254"));
    assert!(!fits(PROPERTY, "1/1 123/255"));
    assert!(!fits(PROPERTY, "1/1"));
    let starts = |text| token.starts_as(choices(text).choices());
    assert!(starts("1/1"));
    assert!(starts("1/1 124/255 3/3"));
    assert!(!starts("0/1"));
}
