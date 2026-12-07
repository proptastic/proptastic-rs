use proptastic_files::choices::Choices;

use super::*;
use crate::{Domain, Source, integers};

fn constant(width: u8, left: u64, right: u64) -> Compare {
    Compare {
        width,
        constant: true,
        left,
        right,
    }
}

fn compared(bits: u64, width: u8) -> Compared {
    Compared { bits, width }
}

/// A value drawn from `domain`, the dictionary's one value put in, then drawn again.
fn redrawn<T>(dictionary: &Dictionary, domain: impl Domain<T>, seed: u64) -> T {
    let mut source = Source::random(1);
    domain.draw(&mut source);
    let into = dictionary.put_into(&mut Splittable::new(seed), Input::drawn(&source));
    Source::replay(&into.choices()).draw(domain)
}

/// An input of `text`'s choices, each drawn as a plain choice, so with no encoding.
fn plain(text: &str) -> Input {
    let choices = Choices::parse(text).unwrap();
    let mut source = Source::replay(&choices);
    for choice in choices.choices() {
        source.choice(choice.bound);
    }
    Input::drawn(&source)
}

#[test]
fn an_input_counts_the_constants_it_compared_with_once_and_both_sides_of_the_rest() {
    let mut dictionary = Dictionary::default();
    dictionary.add(&[
        constant(1, 0xCA, 7),
        constant(1, 0xCA, 8),
        Compare {
            width: 4,
            constant: false,
            left: 5,
            right: 6,
        },
        constant(0, 9, 8),
    ]);
    dictionary.add(&[constant(1, 0xCA, 7)]);
    assert_eq!(
        dictionary.counts,
        BTreeMap::from([
            (compared(0xCA, 1), 2),
            (compared(5, 4), 1),
            (compared(6, 4), 1)
        ])
    );
    assert_eq!(
        dictionary.top(),
        [compared(0xCA, 1), compared(5, 4), compared(6, 4)]
    );
}

#[test]
fn a_comparison_of_a_value_with_itself_counts_nothing() {
    let mut dictionary = Dictionary::default();
    dictionary.add(&[
        constant(8, 6, 6),
        Compare {
            width: 8,
            constant: false,
            left: 0x5eed,
            right: 0x5eed,
        },
        constant(1, 0xCA, 3),
    ]);
    assert_eq!(dictionary.counts, BTreeMap::from([(compared(0xCA, 1), 1)]));
}

#[test]
fn past_the_most_the_least_compared_go_and_a_change_picks_among_the_top() {
    let mut dictionary = Dictionary::default();
    for value in 0..MOST as u64 {
        dictionary.add(&[constant(8, value, u64::MAX)]);
    }
    dictionary.add(&[constant(8, 7, u64::MAX)]);
    dictionary.add(&[constant(8, 1 << 40, u64::MAX)]);
    assert_eq!(dictionary.counts.len(), MOST);
    // The least compared, the lowest of them, went: 0, then the one just added was the next.
    assert!(!dictionary.counts.contains_key(&compared(0, 8)));
    assert!(dictionary.counts.contains_key(&compared(1 << 40, 8)));
    let top = dictionary.top();
    assert_eq!(top.len(), TOP);
    assert_eq!(top[0], compared(7, 8));
    assert_eq!(top[1], compared(1, 8));
    assert_eq!(top[TOP - 1], compared(16, 8));
}

#[test]
fn a_value_is_swapped_at_its_width() {
    assert_eq!(compared(0xCAFE_F00D, 4).swapped(), compared(0x0DF0_FECA, 4));
    assert_eq!(compared(0xCAFE, 2).swapped(), compared(0xFECA, 2));
    assert_eq!(compared(0xCA, 1).swapped(), compared(0xCA, 1));
    let long = compared(0x0123_4567_89AB_CDEF, 8);
    assert_eq!(long.swapped(), compared(0xEFCD_AB89_6745_2301, 8));
}

/// A compared number goes into an integer's choice as the choice that draws it, not as the choice
/// itself: 1,000 is choice 1,999 of an `i32` and -1,000 choice 2,000, as their choices go 0, 1,
/// -1, 2…
#[test]
fn a_compared_number_goes_into_an_integer_as_the_number_it_is() {
    for number in [1_000_i64, -1_000] {
        let mut dictionary = Dictionary::default();
        dictionary.add(&[constant(4, number as u32 as u64, 0)]);
        // Each seed that doesn't swap it puts the number in, whatever the type.
        let unswapped = |seed| {
            let mut random = Splittable::new(seed);
            random.below(1);
            random.below(2) != 0
        };
        let seeds: Vec<u64> = (0..40).filter(|&seed| unswapped(seed)).collect();
        assert!(seeds.len() > 10);
        for &seed in &seeds {
            assert_eq!(redrawn(&dictionary, integers::<i32>(), seed), number as i32);
            assert_eq!(redrawn(&dictionary, integers::<i64>(), seed), number);
            let between = integers::<i32>().at_least(-5_000).at_most(2_000);
            assert_eq!(redrawn(&dictionary, between, seed), number as i32);
        }
    }
    let mut byte = Dictionary::default();
    byte.add(&[constant(1, 0xCA, 0)]);
    assert_eq!(redrawn(&byte, integers::<u8>(), 3), 0xCA);
    assert_eq!(redrawn(&byte, integers::<i8>(), 3), -54);
    // A number no reading of puts in the range leaves the input as it was.
    let mut wide = Dictionary::default();
    wide.add(&[constant(4, 70_000, 0)]);
    let mut source = Source::random(1);
    let drawn = integers::<u8>().draw(&mut source);
    assert_eq!(redrawn(&wide, integers::<u8>(), 3), drawn);
}

#[test]
fn a_range_reads_a_compared_number_signed_then_unsigned() {
    let bytes = Whole::new(0, 255, 0);
    assert_eq!(bytes.choice_of_compared(0xCA, 1), Some(0xCA));
    assert_eq!(bytes.choice_of_compared(0xFFFF_FFCA, 4), None);
    assert_eq!(bytes.choice_of_compared(0x1CA, 1), Some(0xCA));
    // An `i8`'s keys: its least is the top bit less 128.
    let sign = 1_u128 << 127;
    let signed = Whole::new(sign - 128, sign + 127, sign);
    assert_eq!(signed.choice_of_compared(0xFF, 1), Some(2));
    assert_eq!(signed.choice_of_compared(0xFFFF_FFFF, 4), Some(2));
    assert_eq!(signed.choice_of_compared(0x7F, 1), Some(253));
    let wide = Whole::new(0, u128::MAX, 1 << 127);
    assert_eq!(wide.choice_of_compared(1, 8), None);
}

/// A byte read and compared signed keeps -54: it goes into a byte's choice as 0xCA, under every
/// seed, as into each wider choice in two's complement.
#[test]
fn a_negative_compared_number_goes_in_in_two_s_complement() {
    let mut dictionary = Dictionary::default();
    dictionary.add(&[constant(4, 0xFFFF_FFCA, 0)]);
    let from = plain("1/1 0/255 0/9");
    for seed in 0..50 {
        let into = dictionary.put_into(&mut Splittable::new(seed), from.clone());
        // The flag and the choice of 0 to 9 can't hold it; swapped, nothing can.
        let text = into.choices().text().to_string();
        assert!(
            ["1/1 202/255 0/9", "1/1 0/255 0/9"].contains(&text.as_str()),
            "{text}"
        );
    }
    let minus = |bits, width| compared(bits, width);
    assert_eq!(raw(minus(0xCA, 1), 0xFFFF), Some(0xCA));
    assert_eq!(raw(minus(0xFFCA, 2), 0xFF), Some(0xCA));
    assert_eq!(raw(minus(0xFFCA, 2), 0xFFFF), Some(0xFFCA));
    assert_eq!(raw(minus(0xFFFF_FFCA, 4), 0xFFFF), Some(0xFFCA));
    assert_eq!(raw(minus(0xFFFF_FFCA, 4), u64::MAX), Some(0xFFFF_FFCA));
    assert_eq!(raw(minus(u64::MAX - 53, 8), 0xFFFF_FFFF), Some(0xFFFF_FFCA));
    assert_eq!(raw(minus(u64::MAX - 53, 8), u64::MAX), Some(u64::MAX - 53));
    // The least a byte holds, and one past it, which only wider choices hold.
    assert_eq!(raw(minus(0xFF80, 2), 0xFF), Some(0x80));
    assert_eq!(raw(minus(0xFF7F, 2), 0xFF), None);
    assert_eq!(raw(minus(0xFF7F, 2), 0xFFF), None);
    assert_eq!(raw(minus(1 << 63, 8), u64::MAX), Some(1 << 63));
    // A choice no width of a type: 0 to 999 holds no negative number.
    assert_eq!(raw(minus(0xFFFF, 2), 999), None);
    assert_eq!(raw(minus(7, 2), 999), Some(7));
    assert_eq!(raw(minus(7, 2), 7), Some(7));
    assert_eq!(raw(minus(0x7FFF, 2), 999), None);
    assert_eq!(raw(minus(1, 1), 1), None);
}

#[test]
fn nothing_to_put_in_or_nowhere_to_put_it_leaves_the_input_as_it_was() {
    let from = plain("1/1 0/1");
    let empty = Dictionary::default();
    assert!(empty.is_empty());
    assert_eq!(empty.put_into(&mut Splittable::new(1), from.clone()), from);
    let mut dictionary = Dictionary::default();
    dictionary.add(&[constant(1, 7, 0)]);
    assert!(!dictionary.is_empty());
    assert_eq!(
        dictionary.put_into(&mut Splittable::new(1), from.clone()),
        from
    );
}

#[test]
fn a_value_goes_into_any_of_the_choices_it_fits() {
    let mut dictionary = Dictionary::default();
    dictionary.add(&[constant(1, 7, 0)]);
    let from = plain("0/9 0/1 0/255 0/3");
    let mut places = std::collections::BTreeSet::new();
    for seed in 0..60 {
        let into = dictionary.put_into(&mut Splittable::new(seed), from.clone());
        let at = (0..4).find(|&at| into.choice(at).value == 7).unwrap();
        places.insert(at);
    }
    assert_eq!(places.into_iter().collect::<Vec<_>>(), [0, 2]);
}

#[test]
fn a_wide_value_is_tried_as_written_and_byte_swapped() {
    let mut dictionary = Dictionary::default();
    dictionary.add(&[constant(2, 0x0102, 0)]);
    let from = plain("0/65535");
    let mut values = std::collections::BTreeSet::new();
    for seed in 0..40 {
        values.insert(
            dictionary
                .put_into(&mut Splittable::new(seed), from.clone())
                .choice(0)
                .value,
        );
    }
    assert_eq!(values.into_iter().collect::<Vec<_>>(), [0x0102, 0x0201]);
}

#[test]
fn a_positive_number_past_a_bound_never_goes_in() {
    assert_eq!(raw(compared(300, 2), 255), None);
    assert_eq!(raw(compared(0x7FFF_FFFF, 4), 0xFFFF), None);
}
