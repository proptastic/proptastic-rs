use super::*;

const SECOND: Duration = Duration::from_secs(1);

#[test]
fn a_short_duration_is_a_whole_number_in_one_unit() {
    assert_eq!(read("500ms"), Some(Duration::from_millis(500)));
    assert_eq!(read("2s"), Some(2 * SECOND));
    assert_eq!(read("3m"), Some(180 * SECOND));
    assert_eq!(read("1h"), Some(3_600 * SECOND));
    assert_eq!(read("0s"), Some(Duration::ZERO));
    assert_eq!(
        read("18446744073709551615s"),
        Some(Duration::from_secs(u64::MAX))
    );
    for value in [
        "",
        "2",
        "s",
        "ms",
        "1.5s",
        "-1s",
        "+1s",
        "2 s",
        "1d",
        "2S",
        "2 seconds",
        "1hm",
        "99999999999999999999ms",
        "307445734561825861m",
        "18446744073709551615h",
    ] {
        assert_eq!(read(value), None, "{value}");
    }
}

#[test]
fn an_iso_8601_duration_is_read_as_java_reads_one() {
    let read = |value| read(value).unwrap();
    assert_eq!(read("PT2S"), 2 * SECOND);
    assert_eq!(read("pt2s"), 2 * SECOND);
    assert_eq!(read("Pt2S"), 2 * SECOND);
    assert_eq!(read("PT1M30S"), 90 * SECOND);
    assert_eq!(read("PT30M"), 1_800 * SECOND);
    assert_eq!(read("PT1H"), 3_600 * SECOND);
    assert_eq!(read("PT1H2M3S"), 3_723 * SECOND);
    assert_eq!(read("P1D"), 86_400 * SECOND);
    assert_eq!(read("P1DT2H"), 93_600 * SECOND);
    assert_eq!(read("PT0.5S"), Duration::from_millis(500));
    assert_eq!(read("PT1,5S"), Duration::from_millis(1_500));
    assert_eq!(read("PT1.S"), SECOND);
    assert_eq!(read("PT0.123456789S"), Duration::from_nanos(123_456_789));
    assert_eq!(read("PT00002S"), 2 * SECOND);
    assert_eq!(read("PT0S"), Duration::ZERO);
    assert_eq!(read("P0D"), Duration::ZERO);
    assert_eq!(read("+PT2S"), 2 * SECOND);
    assert_eq!(read("PT+2S"), 2 * SECOND);
    assert_eq!(read("-PT-2S"), 2 * SECOND);
    assert_eq!(read("PT2M-30S"), 90 * SECOND);
    assert_eq!(read("P-1DT25H"), 3_600 * SECOND);
    assert_eq!(read("PT1M-0.5S"), Duration::from_millis(59_500));
    assert_eq!(
        read("PT9223372036854775807S"),
        Duration::from_secs(i64::MAX as u64)
    );
}

#[test]
fn what_isnt_iso_8601_or_is_below_zero_is_no_duration() {
    for value in [
        "P",
        "PT",
        "P1DT",
        "P1Dt",
        "T2S",
        "2SPT",
        "PT.5S",
        "PTS",
        "PT0.1234567891S",
        "PT1.5M",
        "PT1H1H",
        "PT1M1H",
        "PT2S1M",
        "P1W",
        "P1Y",
        "P1M",
        "PT2H3D",
        "PT 2S",
        "PT2S2",
        "PT\u{ff11}S",
        "PT\u{0661}S",
        "PT+S",
        "PT-S",
        "PT+-2S",
        "PT1_0S",
        "PT2.\u{0665}S",
        "PT2.+5S",
        "PT9223372036854775808S",
        "PT2562047788015216H",
        "P106751991167301D",
        "PT9223372036854775807S1",
        "P1DT9223372036854775807S",
        "PT-1H1M9223372036854775807S",
        "PT-2S",
        "-PT2S",
        "PT-0.5S",
        "P-1D",
    ] {
        assert_eq!(read(value), None, "{value}");
    }
}
