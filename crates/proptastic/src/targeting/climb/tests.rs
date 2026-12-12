use super::*;

// Each list is what the Java edition's Climb ran from the same seed, start and score.

/// What the first `count` tries of a climb from `start` run, `seed` seeding its stream.
fn tries(seed: u64, count: usize, start: &str, score: impl Fn(&[Choice]) -> f64) -> Vec<String> {
    let mut climb = Climb::default();
    let start = Choices::parse(start).unwrap();
    climb.scored(score(start.choices()), || start.clone());
    let mut random = Splittable::new(seed);
    (0..count)
        .map(|_| {
            let drawn = climb.next(&mut random);
            climb.scored(score(drawn.choices()), || drawn.clone());
            drawn.text().to_string()
        })
        .collect()
}

fn total(choices: &[Choice]) -> f64 {
    choices.iter().map(|choice| choice.value as f64).sum()
}

/// Minus how far the first number is from 700; none at all is the farthest.
fn near_700(choices: &[Choice]) -> f64 {
    choices
        .first()
        .map_or(-1_000.0, |choice| -(choice.value as f64 - 700.0).abs())
}

#[test]
fn a_change_that_helped_goes_twice_as_far_then_half() {
    let expected = [
        "",
        "40/1000",
        "660/1000",
        "1000/1000",
        "661/1000",
        "662/1000",
        "664/1000",
        "668/1000",
        "676/1000",
        "692/1000",
        "724/1000",
        "708/1000",
        "700/1000",
    ];
    assert_eq!(tries(3, 13, "40/1000", near_700), expected);
}

#[test]
fn good_tries_join() {
    let expected = [
        "3/9 4/9 3/9 4/9",
        "3/9 4/9",
        "3/9 4/9 3/9 4/9",
        "3/9 4/9 1/9 4/9",
        "",
        "4/9 4/9 3/9 4/9",
        "5/9 4/9 3/9 4/9",
        "7/9 4/9 3/9 4/9",
    ];
    assert_eq!(tries(5, 8, "3/9 4/9", total), expected);
}

#[test]
fn the_way_that_pays_is_taken_more() {
    let longest = tries(1, 60, "3/9 4/9", |choices| choices.len() as f64);
    assert!(longest[59].split(' ').count() > 40, "{longest:?}");
    // One number: a join is the number again, or two, or nothing.
    let nearest = tries(2, 200, "40/1000", near_700);
    let empty = nearest[100..].iter().filter(|text| text.is_empty()).count();
    assert!(empty < 25, "{empty}");
}

#[test]
fn a_best_of_no_choices_climbs_to_no_choices() {
    assert_eq!(tries(1, 3, "", total), ["", "", ""]);
}

#[test]
fn a_try_with_no_score_didn_t_help() {
    // As a discarded one says none, so no change is made again.
    let mut climb = Climb::default();
    climb.scored(1.0, || Choices::parse("40/1000").unwrap());
    let mut random = Splittable::new(3);
    let ran: Vec<_> = (0..12)
        .map(|_| climb.next(&mut random).text().to_string())
        .collect();
    let expected = [
        "",
        "40/1000",
        "660/1000",
        "1000/1000",
        "41/1000",
        "49/1000",
        "40/1000",
        "40/1000 40/1000",
        "1000/1000",
        "20/1000",
        "80/1000",
        "41/1000",
    ];
    assert_eq!(ran, expected);
}

#[test]
fn a_choice_of_every_bit_climbs_past_the_largest_signed_one() {
    let near = |choices: &[Choice]| {
        choices
            .first()
            .map_or(-1e30, |choice| -(choice.value as f64 - 1.2e19).abs())
    };
    let ran: Vec<_> = tries(7, 13, "9000000000000000000", near)
        .iter()
        .map(|text| text.replace("/18446744073709551615", ""))
        .collect();
    // Past 9223372036854775807, then back by halves.
    let expected = [
        "9000000000000000000",
        "0",
        "0",
        "9000000000000000000 9000000000000000000",
        "0",
        "",
        "4500000000000000000",
        "9803848125589857807",
        "10607696251179715614",
        "12215392502359431228",
        "15430785004718862456",
        "13823088753539146842",
        "13019240627949289035",
    ];
    assert_eq!(ran, expected);
}

#[test]
fn the_best_eight_are_kept_and_of_one_score_the_first() {
    let mut climb = Climb::default();
    let one = |value| Choices::from(vec![Choice { value, bound: 99 }]);
    for (score, value) in [(1.0, 1), (1.0, 2), (3.0, 3), (2.0, 4), (3.0, 5)] {
        climb.scored(score, || one(value));
    }
    let kept = |climb: &Climb| -> Vec<u64> {
        climb
            .good
            .iter()
            .map(|(_, drawn)| drawn.choices()[0].value)
            .collect()
    };
    assert_eq!(kept(&climb), [3, 5, 4, 1, 2]);
    for value in 6..20 {
        climb.scored(0.0, || one(value));
    }
    assert_eq!(kept(&climb), [3, 5, 4, 1, 2, 6, 7, 8]);
}

/// The first number, or less than any when there's none.
fn first(choices: &[Choice]) -> f64 {
    choices.first().map_or(-1.0, |choice| choice.value as f64)
}

#[test]
fn a_change_that_helped_goes_further_down_too() {
    // From 345, down one to 344 helps, so 342, 338, toward 300.
    let near_300 = |choices: &[Choice]| {
        choices
            .first()
            .map_or(-1e9, |choice| -(choice.value as f64 - 300.0).abs())
    };
    let expected = [
        "346/1000", "402/1000", "", "177/1000", "", "173/1000", "345/1000", "344/1000", "342/1000",
        "338/1000",
    ];
    assert_eq!(tries(1, 10, "900/1000", near_300), expected);
}

#[test]
fn a_change_stops_at_the_most_its_choice_can_be() {
    // From 814, twice as far is past the choice's most, 1,000, so the climb goes another way.
    let expected = [
        "606/1000",
        "0/1000",
        "619/1000",
        "632/1000",
        "658/1000",
        "710/1000",
        "814/1000",
        "",
        "1000/1000",
        "",
    ];
    assert_eq!(tries(0, 10, "600/1000", first), expected);
}

#[test]
fn a_change_may_reach_the_most_its_choice_can_be() {
    // The same climb where the most is 1,671: from 839, twice as far lands on it, and it's taken.
    let expected = [
        "7/1671",
        "0/1671",
        "20/1671",
        "33/1671",
        "59/1671",
        "111/1671",
        "215/1671",
        "423/1671",
        "839/1671",
        "1671/1671",
        "",
    ];
    assert_eq!(tries(0, 11, "1/1671", first), expected);
}

#[test]
fn a_big_change_is_neither_doubled_nor_wrapped() {
    // A move of more than a quarter of every bit isn't doubled, as twice it wouldn't fit; and once
    // the same move again would wrap past the most a choice can be, round to a small one, it stops.
    let ran: Vec<_> = tries(5, 6, "1/18446744073709551615", first)
        .iter()
        .map(|text| text.replace("/18446744073709551615", ""))
        .collect();
    let expected = [
        "1",
        "1",
        "8350974385709173517",
        "16701948771418347033",
        "16701948771418347032",
        "13145571946871622659",
    ];
    assert_eq!(ran, expected);
}

#[test]
fn a_shorter_best_ends_the_change_that_helped() {
    // A best another label's try made may be shorter than where the last change that helped was:
    // that change isn't made again, and the climb goes on from the new best.
    let mut climb = Climb::default();
    climb.scored(1.0, || Choices::parse("3/9 4/9").unwrap());
    let mut random = Splittable::new(2);
    let changed = climb.next(&mut random);
    assert_eq!(changed.text(), "3/9 3/9");
    climb.scored(2.0, || changed.clone());
    climb.scored(3.0, || Choices::parse("5/9").unwrap());
    assert_eq!(climb.next(&mut random).text(), "");
}

#[test]
fn a_try_below_the_best_eight_isn_t_kept_or_built() {
    let mut climb = Climb::default();
    let one = |value| Choices::from(vec![Choice { value, bound: 99 }]);
    for value in 0..8 {
        climb.scored(1.0, || one(value));
    }
    // Ninth of nine, and tied with the eighth: a later one of a score goes after it.
    climb.scored(1.0, || panic!("a try that isn't kept isn't built"));
    climb.scored(0.0, || panic!("a try that isn't kept isn't built"));
    // Higher than all but none: it goes in, and the last of the eight goes.
    climb.scored(2.0, || one(20));
    let kept: Vec<u64> = climb
        .good
        .iter()
        .map(|(_, drawn)| drawn.choices()[0].value)
        .collect();
    assert_eq!(kept, [20, 0, 1, 2, 3, 4, 5, 6]);
}
