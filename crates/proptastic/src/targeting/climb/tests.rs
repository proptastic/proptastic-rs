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
