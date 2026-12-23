use proptastic_files::choices::{Choice, Choices};

use super::ranked;

/// `choices` with odd and even ranked apart, then together.
fn both(choices: &str) -> [String; 2] {
    let choices = Choices::parse(choices).unwrap();
    let said = |ranked: Vec<Choice>| Choices::from(ranked).text().to_string();
    [2, 1].map(|parities| said(ranked(choices.choices(), parities)))
}

#[test]
fn odd_and_even_are_ranked_apart_then_together() {
    // 3 and -2, then 50 and -50: each keeps its sign, and its place among those of its sign.
    assert_eq!(
        both("5/255 4/255 99/255 100/255"),
        ["1/255 2/255 3/255 4/255", "2/255 1/255 3/255 4/255"]
    );
    assert_eq!(
        both("9/255 7/255 200/255"),
        ["3/255 1/255 2/255", "2/255 1/255 3/255"]
    );
}

#[test]
fn equal_numbers_stay_equal_and_0_stays_0() {
    assert_eq!(
        both("8/255 0/255 8/255 0/255 6/255"),
        [
            "4/255 0/255 4/255 0/255 2/255",
            "2/255 0/255 2/255 0/255 1/255"
        ]
    );
}

#[test]
fn each_bound_is_ranked_alone_and_flags_are_left() {
    assert_eq!(
        both("1/1 9/255 1/1 9/99 7/99"),
        ["1/1 1/255 1/1 3/99 1/99", "1/1 1/255 1/1 2/99 1/99"]
    );
}

#[test]
fn ranks_can_change_nothing() {
    let least = "1/255 3/255 2/255";
    assert_eq!(both(least), [least, least]);
    assert_eq!(both("0/255 1/1"), ["0/255 1/1", "0/255 1/1"]);
}
