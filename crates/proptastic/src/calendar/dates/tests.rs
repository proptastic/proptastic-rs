use super::*;
use crate::attempt::{Outcome, caught};
use crate::calendar::month_length;
use crate::domains::{replayed, sampled};

const ALL: (Option<Day>, Option<Day>) = (None, None);

/// What a type that holds any day says: none past its own.
const LIMITS: (Day, Day) = (Day(i64::MIN / 2), Day(i64::MAX / 2));

fn weekdays() -> Leave {
    Rc::new(|day: Day| day.weekday() >= 5)
}

fn mondays_only() -> Leave {
    Rc::new(|day: Day| day.weekday() != 0)
}

fn days(bounds: (Option<Day>, Option<Day>), leaving: &[Leave]) -> Days {
    Days::new("dates()", bounds, leaving, LIMITS)
}

fn between(from: Day, to: Day) -> (Option<Day>, Option<Day>) {
    (Some(from), Some(to))
}

/// Each class as Java's `CalendarEdges` prints it: its size, the sum of each member's day number
/// times its place from 1, so the order counts, and its first six members.
fn classes(days: &AllowedDays) -> Vec<String> {
    edges::of(days, ANCHOR)
        .iter()
        .map(|members| {
            let sum: i64 = (1..).zip(members).map(|(place, day)| place * day.0).sum();
            let first: Vec<String> = members.iter().take(6).map(Day::to_string).collect();
            format!("{} {sum} {}", members.len(), first.join(" "))
        })
        .collect()
}

/// The edges Java's edition finds for the same days, printed by it: each class's size, its
/// members' weighted sum, and its first six.
#[test]
fn the_edge_classes_are_java_s_edition_s() {
    let window = AllowedDays::Every {
        first: EARLIEST,
        last: LATEST,
    };
    assert_eq!(
        classes(&window),
        [
            "2 -3288 2100-12-31 1900-01-01",
            "151 124082017 2000-02-29 2004-02-29 1996-02-29 2008-02-29 1992-02-29 2012-02-29",
            "49 13431150 2000-12-31 2004-12-31 1996-12-31 2008-12-31 1992-12-31 2012-12-31",
            "5878 190091766080 2000-02-29 2004-02-29 1996-02-29 2008-02-29 1992-02-29 2012-02-29",
            "288 504712092 1999-01-04 1999-01-03 1999-01-02 1999-01-01 1998-12-31 1998-12-30",
            "804 3567784146 2000-12-31 2001-03-31 2000-09-30 2001-06-30 2000-06-30 2001-09-30",
            "11 1308602 1970-01-01 1969-12-31 2038-01-19 2038-01-20 1999-08-22 1999-08-21",
        ]
    );
    let weekdays_only = AllowedDays::listed(EARLIEST, LATEST, |day| day.weekday() < 5);
    assert_eq!(
        classes(&weekdays_only),
        [
            "2 -3288 2100-12-31 1900-01-01",
            "108 62178340 2000-02-29 1996-02-29 2008-02-29 2012-02-29 1988-02-29 2016-02-29",
            "35 7996311 2004-12-31 1996-12-31 2008-12-31 1992-12-31 2012-12-31 1984-12-31",
            "4200 97025026117 2000-02-29 1996-02-29 2008-02-29 2012-02-29 1988-02-29 2016-02-29",
            "216 284200039 1999-01-04 1999-01-01 1998-12-31 1998-12-30 1998-12-29 1998-12-28",
            "575 1917514856 2000-06-30 2000-03-31 2001-12-31 1999-12-31 1999-09-30 1999-06-30",
            "5 294702 1970-01-01 1969-12-31 2038-01-19 2038-01-20 2036-02-07",
            "4824 127455918806 2000-02-29 1996-02-29 2008-02-29 2012-02-29 1988-02-29 2016-02-29",
            "20974 2410573351578 2008-02-29 1988-02-29 2016-02-29 1980-02-29 2036-02-29 1960-02-29",
            "23040 2907697900221 2000-02-29 1996-02-29 2008-02-29 2012-02-29 1988-02-29 2016-02-29",
        ]
    );
    let year = AllowedDays::listed(Day::of(2026, 1, 1), Day::of(2026, 12, 31), |day| {
        day.weekday() < 5
    });
    assert_eq!(
        classes(&year),
        [
            "2 62090 2026-01-01 2026-12-31",
            "21 4786650 2026-01-29 2026-01-30 2026-03-30 2026-03-31 2026-04-29 2026-04-30",
            "4 208170 2026-12-28 2026-12-29 2026-12-30 2026-12-31",
            "4 207261 2026-03-31 2026-06-30 2026-09-30 2026-12-31",
            "24 6208171 2026-01-01 2026-01-30 2026-02-02 2026-02-27 2026-03-02 2026-03-31",
            "104 112995142 2026-01-02 2026-01-05 2026-01-09 2026-01-12 2026-01-16 2026-01-19",
            "113 133288076 2026-01-01 2026-01-02 2026-01-08 2026-01-09 2026-01-15 2026-01-16",
        ]
    );
}

/// Decision 161: class 7's four days where 32-bit seconds turn keep their places, nearest the anchor
/// first, and the seven where counters rolled over come after them, nearest the anchor first too.
#[test]
fn class_7_keeps_its_four_days_first_then_the_rollovers() {
    let window = AllowedDays::Every {
        first: EARLIEST,
        last: LATEST,
    };
    let counters = &edges::of(&window, ANCHOR)[6];
    let days: Vec<String> = counters.iter().map(Day::to_string).collect();
    assert_eq!(
        days,
        [
            "1970-01-01",
            "1969-12-31",
            "2038-01-19",
            "2038-01-20",
            "1999-08-22",
            "1999-08-21",
            "2019-04-06",
            "2019-04-07",
            "2036-02-07",
            "2038-11-20",
            "2038-11-21",
        ]
    );
    let since_2000 = AllowedDays::Every {
        first: Day::of(2000, 1, 1),
        last: LATEST,
    };
    let later = &edges::of(&since_2000, ANCHOR)[6];
    let days: Vec<String> = later.iter().map(Day::to_string).collect();
    assert_eq!(
        days,
        [
            "2038-01-19",
            "2038-01-20",
            "2019-04-06",
            "2019-04-07",
            "2036-02-07",
            "2038-11-20",
            "2038-11-21",
        ]
    );
}

/// Ranges whose edges leave classes out, or look only at the years around the anchor.
#[test]
fn a_range_s_edges_are_java_s_edition_s_where_it_has_them() {
    let every = |first: Day, last: Day| AllowedDays::Every { first, last };
    assert_eq!(
        classes(&every(Day::of(2026, 3, 1), Day::of(2026, 3, 31))),
        [
            "2 61599 2026-03-01 2026-03-31",
            "3 123254 2026-03-29 2026-03-30 2026-03-31",
            "1 20543 2026-03-31",
        ]
    );
    let later = Day::of(2200, 1, 1);
    assert_eq!(
        classes(&every(later, later.plus(73_413))),
        [
            "2 398844 2200-01-01 2400-12-31",
            "151 1464117539 2204-02-29 2208-02-29 2212-02-29 2216-02-29 2220-02-29 2224-02-29",
            "49 163764675 2204-12-31 2208-12-31 2212-12-31 2216-12-31 2220-12-31 2224-12-31",
            "5878 2293991728786 2204-02-29 2208-02-29 2212-02-29 2216-02-29 2220-02-29 2224-02-29",
            "288 5536406480 2201-12-28 2201-12-29 2201-12-30 2201-12-31 2202-01-01 2202-01-02",
            "804 43032616071 2200-03-31 2200-06-30 2200-09-30 2200-12-31 2201-03-31 2201-06-30",
        ]
    );
    let mondays = AllowedDays::listed(Day::of(2020, 1, 1), Day::of(2021, 12, 31), |day| {
        day.weekday() == 0
    });
    assert_eq!(
        classes(&mondays),
        [
            "2 56243 2020-01-06 2021-12-27",
            "8 675140 2020-03-30 2020-06-29 2020-08-31 2020-11-30 2021-03-29 2021-05-31",
            "2 55886 2020-12-28 2021-01-04",
            "48 22045219 2020-01-06 2020-01-27 2020-02-03 2020-02-24 2020-03-02 2020-03-30",
            "104 102362260 2020-01-06 2020-01-13 2020-01-20 2020-01-27 2020-02-03 2020-02-10",
            "103 100387508 2020-01-06 2020-01-13 2020-01-20 2020-01-27 2020-02-03 2020-02-10",
        ]
    );
    assert_eq!(
        classes(&every(Day::of(1500, 1, 1), Day::of(2600, 12, 31))),
        [
            "2 289270 1500-01-01 2600-12-31",
            "297 521896830 2000-02-29 2004-02-29 1996-02-29 2008-02-29 1992-02-29 2012-02-29",
            "97 52060290 2000-12-31 2004-12-31 1996-12-31 2008-12-31 1992-12-31 2012-12-31",
            "11726 806145990150 2000-02-29 2004-02-29 1996-02-29 2008-02-29 1992-02-29 2012-02-29",
            "576 2016012756 1999-01-04 1999-01-03 1999-01-02 1999-01-01 1998-12-31 1998-12-30",
            "1604 15129688839 2000-12-31 2001-03-31 2000-09-30 2001-06-30 2000-06-30 2001-09-30",
            "11 1308602 1970-01-01 1969-12-31 2038-01-19 2038-01-20 1999-08-22 1999-08-21",
        ]
    );
    assert_eq!(
        classes(&every(ANCHOR, Day::of(2001, 12, 31))),
        [
            "2 34697 2001-01-01 2001-12-31",
            "29 5039633 2001-01-29 2001-01-30 2001-01-31 2001-03-29 2001-03-30 2001-03-31",
            "4 116860 2001-12-28 2001-12-29 2001-12-30 2001-12-31",
            "4 115951 2001-03-31 2001-06-30 2001-09-30 2001-12-31",
        ]
    );
}

/// What `domain` draws from each golden's choices is its day.
fn draws(domain: &Days, goldens: &[(&str, &str)]) {
    for (choices, wanted) in goldens {
        assert_eq!(
            replayed(domain, choices).0.to_string(),
            *wanted,
            "{choices}"
        );
    }
}

/// What Java's `DateDomain` draws from each text's choices, printed by Java's edition: the edge
/// flag, then an edge's class and member, or the offset from the anchor.
#[test]
fn a_day_draws_from_its_choices_as_java_s_edition_does() {
    let far = format!("0 {}", u64::MAX);
    draws(
        &days(ALL, &[]),
        &[
            ("", "2001-01-01"),
            ("0 1", "2001-01-02"),
            ("0 2", "2000-12-31"),
            ("0 3", "2001-01-03"),
            (&far, "1900-01-01"),
            ("1 0 0", "2100-12-31"),
            ("1 0 1", "1900-01-01"),
            ("1 1 0", "2000-02-29"),
            ("1 1 2", "1996-02-29"),
            ("1 3 5", "2012-02-29"),
            ("1 6 3", "2038-01-20"),
            ("0 73412", "1900-01-02"),
            ("0 73413", "1900-01-01"),
        ],
    );
}

/// The same, for a domain refined to weekdays, and bounded ones, inside the window and past it.
#[test]
fn a_refined_or_bounded_day_draws_as_java_s_edition_does() {
    let far = format!("0 {}", u64::MAX);
    draws(
        &days(ALL, &[weekdays()]),
        &[
            ("", "2001-01-01"),
            ("0 1", "2001-01-02"),
            ("0 2", "2000-12-29"),
            ("1 7 0", "2000-02-29"),
            ("1 8 3", "1980-02-29"),
            ("1 9 1", "1996-02-29"),
            (&far, "1900-01-01"),
        ],
    );
    let year = between(Day::of(2026, 1, 1), Day::of(2026, 12, 31));
    draws(
        &days(year, &[]),
        &[
            ("", "2026-01-01"),
            ("0 1", "2026-01-02"),
            ("0 2", "2026-01-03"),
            ("1 0 1", "2026-12-31"),
        ],
    );
    draws(
        &days((None, Some(Day::of(1800, 1, 1))), &[]),
        &[
            ("", "1800-01-01"),
            ("0 1", "1799-12-31"),
            (&far, "1599-01-02"),
        ],
    );
    draws(
        &days((Some(Day::of(2200, 1, 1)), None), &[]),
        &[("", "2200-01-01"), ("0 2", "2200-01-03")],
    );
}

#[test]
fn a_day_s_choices_are_its_edge_flag_then_its_offset_or_its_class_and_member() {
    assert_eq!(replayed(days(ALL, &[]), "").1, "0/0 0/73413");
    assert_eq!(replayed(days(ALL, &[]), "1 1 2").1, "1/1 1/6 2/150");
}

/// A bound not said is the window's end, or a window past the other bound, within what the type
/// holds.
#[test]
fn an_unsaid_bound_is_the_window_s_or_a_window_past_the_other_held_to_the_type() {
    assert_eq!(days(ALL, &[]).range(), (EARLIEST, LATEST));
    let after = Day::of(2200, 1, 1);
    assert_eq!(days((Some(after), None), &[]).range().1, after.plus(73_413));
    let before = Day::of(1800, 1, 1);
    assert_eq!(
        days((None, Some(before)), &[]).range().0,
        before.plus(-73_413)
    );
    let inside = Day::of(2050, 1, 1);
    assert_eq!(days((Some(inside), None), &[]).range(), (inside, LATEST));
    assert_eq!(days((None, Some(inside)), &[]).range(), (EARLIEST, inside));
    assert_eq!(days((Some(LATEST), None), &[]).range(), (LATEST, LATEST));
    assert_eq!(
        days((None, Some(EARLIEST)), &[]).range(),
        (EARLIEST, EARLIEST)
    );
    let held = (Day::of(-9_999, 1, 1), Day::of(9_999, 12, 31));
    let late = Day::of(9_990, 1, 1);
    let to_its_end = Days::new("dates()", (Some(late), None), &[], held);
    assert_eq!(to_its_end.range(), (late, held.1));
    let early = Day::of(-9_990, 1, 1);
    let from_its_start = Days::new("dates()", (None, Some(early)), &[], held);
    assert_eq!(from_its_start.range(), (held.0, early));
}

/// An edge drawn is said as the choices that draw it plainly, and a plain draw that is an edge
/// as its edge's, so shrinking moves between them.
#[test]
fn an_edge_and_a_plain_day_say_each_other_s_choices() {
    let all = days(ALL, &[]);
    let mut edge = Source::replay(&proptastic_files::choices::Choices::parse("1 1 0").unwrap());
    edge.draw(&all);
    let plain = proptastic_files::choices::Choices::from(edge.drawn().plain.unwrap());
    assert_eq!(plain.text(), "0/0 614/73413");
    let mut drawn = Source::replay(&proptastic_files::choices::Choices::parse("0 614").unwrap());
    assert_eq!(drawn.draw(&all), Day::of(2000, 2, 29));
    let as_edge = proptastic_files::choices::Choices::from(drawn.drawn().as_edges.unwrap());
    assert_eq!(as_edge.text(), "1/1 1/6 0/150");
    let mut other = Source::replay(&proptastic_files::choices::Choices::parse("0 5").unwrap());
    other.draw(&all);
    assert_eq!(other.drawn().as_edges, None);
    assert_eq!(all.plain_choices(&Day::of(2000, 2, 29)), Some(vec![0, 614]));
    let weekdays_only = days(ALL, &[weekdays()]);
    assert_eq!(weekdays_only.plain_choices(&Day::of(2001, 1, 6)), None);
    assert_eq!(
        weekdays_only.plain_choices(&Day::of(2001, 1, 5)),
        Some(vec![0, 7])
    );
    assert_eq!(all.plain_choices(&Day::of(1899, 12, 31)), None);
}

/// A day nearest another among those left: either side of a run left out, the earlier of two as
/// near, and the ends past the list.
#[test]
fn the_nearest_allowed_day_is_the_earlier_of_two_as_near() {
    let first = Day::of(2026, 1, 1);
    let thursdays = AllowedDays::listed(first, first.plus(30), |day| day.weekday() == 3);
    assert_eq!(thursdays.count(), 5);
    assert_eq!(thursdays.nearest(first.plus(7)), 1);
    assert_eq!(thursdays.nearest(first.plus(3)), 0);
    assert_eq!(thursdays.nearest(first.plus(4)), 1);
    assert_eq!(thursdays.nearest(first.plus(-9)), 0);
    assert_eq!(thursdays.nearest(first.plus(99)), 4);
    assert_eq!(thursdays.nearest(first.plus(10)), 1);
    assert!(thursdays.has(first.plus(14)));
    let mondays_and_wednesdays =
        AllowedDays::listed(first, first.plus(30), |day| [0, 2].contains(&day.weekday()));
    let tuesday = Day::of(2026, 1, 6);
    assert_eq!(
        mondays_and_wednesdays.at(mondays_and_wednesdays.nearest(tuesday)),
        tuesday.plus(-1)
    );
    assert!(!thursdays.has(first.plus(15)));
    let every = AllowedDays::Every {
        first,
        last: first.plus(30),
    };
    assert_eq!(every.nearest(first.plus(-5)), 0);
    assert_eq!(every.nearest(first.plus(45)), 30);
    assert_eq!(every.nearest(first.plus(12)), 12);
    assert!(every.has(first) && every.has(first.plus(30)));
    assert!(!every.has(first.plus(31)) && !every.has(first.plus(-1)));
    assert_eq!((every.first(), every.last()), (first, first.plus(30)));
}

/// The message `build` is refused with.
fn refused(build: impl FnOnce() -> Days) -> String {
    match caught(build) {
        Err(Outcome::Failed(failure)) => failure.message,
        _ => panic!("not refused"),
    }
}

#[test]
fn a_range_with_no_day_or_too_many_to_list_is_refused() {
    let swapped = between(Day::of(2026, 2, 1), Day::of(2026, 1, 1));
    assert_eq!(
        refused(|| days(swapped, &[])),
        "proptastic: dates() has no values, because 2026-02-01 is after 2026-01-01.\nSwap the \
         bounds, or drop one."
    );
    let wide = between(EARLIEST, EARLIEST.plus(100_000));
    assert_eq!(
        refused(|| days(wide, &[weekdays()])),
        "proptastic: dates() lists the days it draws from, but its range has more than 100,000: \
         bound it within 100,000 days"
    );
    let widest = between(EARLIEST, EARLIEST.plus(99_999));
    assert!(days(widest, &[weekdays()]).range().1 <= EARLIEST.plus(99_999));
    assert!(
        days(between(EARLIEST, EARLIEST.plus(200_000)), &[])
            .range()
            .1
            > EARLIEST
    );
    let weekend = between(Day::of(2026, 12, 5), Day::of(2026, 12, 6));
    assert_eq!(
        refused(|| days(weekend, &[weekdays()])),
        "proptastic: dates() leaves no day to draw between 2026-12-05 and 2026-12-06"
    );
}

/// A share the catalogue measures: whether a day is one of its, and Java's figure.
type Measure = (fn(Day) -> bool, f64);

/// The domains catalogue's shares, as Java's edition measures them over 40,000 draws from
/// `0x5eed` (its `docs/src/data/drawing.json`), each a day the shares before it didn't take. Rust's
/// draws are held to them within a point, the noise of 40,000 draws being under a quarter of one.
#[test]
fn the_shares_are_the_catalogue_s() {
    let held = |drawn: Vec<Day>, measures: &[Measure]| {
        let mut counts = vec![0_u32; measures.len()];
        for day in &drawn {
            let first = measures.iter().position(|(holds, _)| holds(*day)).unwrap();
            counts[first] += 1;
        }
        for (count, (_, java)) in counts.into_iter().zip(measures) {
            let measured = 100.0 * f64::from(count) / drawn.len() as f64;
            assert!((measured - java).abs() < 1.0, "{measured} against {java}");
        }
    };
    let seam = |day: Day| {
        let civil = day.civil();
        (civil.month == 12 && civil.day >= 28) || (civil.month == 1 && civil.day <= 4)
    };
    held(
        sampled(days(ALL, &[]), 0x5eed, 40_000),
        &[
            (|day| day == ANCHOR, 0.0),
            (|day| day == EARLIEST || day == LATEST, 2.8),
            (Day::is_leap_day, 1.0),
            (seam, 10.0),
            (|day| day.civil().day >= 29, 10.3),
            (|_| true, 75.9),
        ],
    );
    let first_or_last_weekday = |day: Day| {
        let civil = day.civil();
        let length = month_length(civil.year, civil.month);
        let weekday_before =
            (1..civil.day).any(|before| Day::of(civil.year, civil.month, before).weekday() < 5);
        let weekday_after = (civil.day + 1..=length)
            .any(|after| Day::of(civil.year, civil.month, after).weekday() < 5);
        !weekday_before || !weekday_after
    };
    held(
        sampled(days(ALL, &[weekdays()]), 0x5eed, 40_000),
        &[
            (|day| day.weekday() >= 5, 0.0),
            (first_or_last_weekday, 20.2),
            (|day| day.weekday() == 0, 15.9),
            (|day| day.weekday() == 4, 15.4),
            (|_| true, 48.5),
        ],
    );
}

/// Only Mondays, as `.on(MONDAY)` will leave them: a draw is always one, and so is every shrink.
#[test]
fn a_refined_domain_draws_only_its_allowed_days() {
    let mondays = days(
        between(Day::of(2020, 1, 1), Day::of(2021, 12, 31)),
        &[mondays_only()],
    );
    assert!(
        sampled(mondays.clone(), 1, 2_000)
            .iter()
            .all(|day| day.weekday() == 0)
    );
    assert_eq!(
        mondays.range(),
        (Day::of(2020, 1, 6), Day::of(2021, 12, 27))
    );
    let both = days(ALL, &[weekdays(), mondays_only()]);
    assert!(sampled(both, 1, 2_000).iter().all(|day| day.weekday() == 0));
}

/// A day whose next day is the last allowed, in the next month, settles across the month's end.
#[test]
fn a_day_settling_into_the_next_month_on_the_last_day_is_an_edge() {
    let january = AllowedDays::listed(Day::of(2026, 1, 1), Day::of(2026, 2, 1), |_| true);
    let classes = edges::of(&january, ANCHOR);
    assert_eq!(
        classes.last().unwrap(),
        &[Day::of(2026, 1, 30), Day::of(2026, 1, 31)]
    );
}
