use proptastic_files::choices::Choices;

use super::*;
use crate::{Domain, IntoDomain, Source, integers, lists, numerals};

/// What `together` takes the choices `start` to, as a property drawing `domain` draws them, each
/// candidate failing where `fails` says: the value it ends at, its runs and its steps.
fn from<T>(
    domain: &impl Domain<T>,
    start: &str,
    budget: u32,
    fails: &dyn Fn(&T) -> bool,
) -> (T, u32, u32) {
    let mut source = Source::spanned(Choices::parse(start).unwrap().choices());
    let value = source.draw_in(Label::Draw, domain);
    assert!(fails(&value), "{start} fails");
    let start = source.drawn();
    let mut test = async |candidate: &[Choice]| {
        let mut source = Source::spanned(candidate);
        let value = source.draw_in(Label::Draw, domain);
        fails(&value).then(|| source.drawn())
    };
    let shrunk = crate::checker::now(together(start, &mut test, budget));
    let value = Source::replay(&shrunk.choices.kept()).draw_in(Label::Draw, domain);
    (value, shrunk.runs, shrunk.steps)
}

fn numbers() -> impl Domain<Vec<u8>> {
    lists(integers::<u8>()).into_domain()
}

/// The choices a list of `values` draws, as text.
fn list(values: &[u8]) -> String {
    let items: Vec<String> = values.iter().map(|n| format!("1/1 {n}/255 ")).collect();
    items.concat() + "0/1"
}

#[test]
fn an_element_goes_with_the_numbers_past_it_lowered() {
    let ends = |from_list: &[u8], other: &'static [u8]| {
        let first = from_list.to_vec();
        let fails = move |list: &Vec<u8>| *list == first || list == other;
        from(&numbers(), &list(from_list), 100, &fails)
    };
    // All the numbers at once, then each alone.
    assert_eq!(ends(&[0, 5, 4], &[4, 3]), (vec![4, 3], 1, 1));
    assert_eq!(ends(&[7, 5, 4], &[5, 3]), (vec![5, 3], 3, 1));
    // A later element, with a number before it.
    assert_eq!(ends(&[7, 0, 4], &[6, 4]), (vec![6, 4], 3, 1));
}

#[test]
fn an_amount_moves_to_the_next_number() {
    let pair = (integers::<u8>(), integers::<u8>()).into_domain();
    let sum = |&(a, b): &(u8, u8)| u16::from(a) + u16::from(b) == 100;
    assert_eq!(from(&pair, "40/255 60/255", 100, &sum), ((0, 100), 1, 1));
    // An odd amount leaves one, as twos keep a number's sign; as much as fails, not all.
    assert_eq!(from(&pair, "41/255 59/255", 100, &sum), ((1, 99), 1, 1));
    let from_7 = |pair: &(u8, u8)| pair.0 >= 7 && sum(pair);
    assert_eq!(from(&pair, "40/255 60/255", 100, &from_7), ((8, 92), 6, 3));
    // By one, where that's all there is.
    let by_one = |pair: &(u8, u8)| [(1, 60), (0, 61)].contains(pair);
    assert_eq!(from(&pair, "1/255 60/255", 100, &by_one), ((0, 61), 1, 1));
    // An amount past the next one's bound stops at it.
    let at_bound = |pair: &(u8, u8)| *pair == (9, 250) || pair.1 == 255;
    assert_eq!(
        from(&pair, "9/255 250/255", 100, &at_bound),
        ((1, 255), 1, 1)
    );
}

/// A long list has very many pairs, so a turn that none of them helps stops at its share, and the
/// rest of the budget is still there for the passes after it.
#[test]
fn a_turn_of_moving_amounts_stops_at_its_share() {
    let ones = vec![
        Choice {
            value: 1,
            bound: 255
        };
        200
    ];
    let mut source = Source::spanned(&ones);
    for _ in &ones {
        source.draw_in(Label::Draw, &integers::<u8>());
    }
    let mut test = async |_: &[Choice]| None;
    let mut shrinker = Shrinker::new(source.drawn(), &mut test, 2_000);
    crate::checker::now(shrinker.move_amounts());
    assert_eq!((shrinker.runs, shrinker.budget), (100, 2_000));
}

#[test]
fn neighbouring_runs_swap_where_that_puts_the_smaller_first() {
    let three = (integers::<u8>(), integers::<u8>(), integers::<u8>()).into_domain();
    let sorted = |&(a, b, c): &(u8, u8, u8)| {
        let mut all = [a, b, c];
        all.sort_unstable();
        all == [2, 5, 9]
    };
    let ends = |start: &str| from(&three, start, 100, &sorted);
    // One number past the two before it, and the last two alone.
    assert_eq!(ends("5/255 9/255 2/255"), ((2, 5, 9), 13, 1));
    assert_eq!(ends("2/255 9/255 5/255"), ((2, 5, 9), 5, 1));
    // Nothing to swap: its last fifteen runs trade one for one, or delete one and move another.
    assert_eq!(ends("2/255 5/255 9/255"), ((2, 5, 9), 22, 0));
}

/// A byte and a number up to 999, as [`from`] takes them from `start`, failing at `start`, and
/// where `fails` says.
fn unlike(start: (u8, u16), fails: impl Fn((u8, u16)) -> bool) -> ((u8, u16), u32, u32) {
    let pair = (integers::<u8>(), integers::<u16>().at_most(999)).into_domain();
    let begin = format!("{}/255 {}/999", start.0, start.1);
    from(&pair, &begin, 100, &|&pair: &(u8, u16)| {
        pair == start || fails(pair)
    })
}

#[test]
fn numbers_under_unlike_bounds_trade_one_not_an_amount() {
    // As a date's day and its zone do: no more than one or two moves, and no place is swapped.
    let sum = |(a, b): (u8, u16)| u16::from(a) + b == 100;
    assert_eq!(unlike((60, 40), sum), ((59, 41), 2, 1));
}

/// A number goes to 0 as a later one goes up by one; else down by one, that up by one or two.
#[test]
fn a_number_is_lowered_as_a_later_one_is_raised() {
    let to = |start, other| unlike(start, move |pair| pair == other);
    assert_eq!(to((7, 3), (0, 4)), ((0, 4), 1, 1));
    assert_eq!(to((7, 3), (6, 4)), ((6, 4), 2, 1));
    assert_eq!(to((7, 3), (6, 5)), ((6, 5), 3, 1));
    assert_eq!(to((2, 3), (1, 5)), ((1, 5), 3, 1));
    // One lower than 1 is 0, which goes with one more alone, and nothing is lower than 0.
    assert_eq!(to((1, 3), (0, 5)), ((1, 3), 3, 0));
    assert_eq!(to((0, 3), (0, 4)), ((0, 3), 2, 0));
}

#[test]
fn a_choice_is_raised_no_further_than_its_bound() {
    // One from its bound: by one, never by two.
    let to = |start, other| unlike(start, move |pair| pair == other);
    assert_eq!(to((7, 998), (9, 9)), ((7, 998), 4, 0));
    assert_eq!(to((7, 999), (9, 9)), ((7, 999), 2, 0));
    assert_eq!(to((7, 997), (6, 999)), ((6, 999), 3, 1));
}

/// A run of choices goes as one after it moves by one, down before up.
#[test]
fn a_run_goes_as_a_choice_after_it_moves_by_one() {
    // The first number deleted, the next is the first, and the last is drawn at its simplest.
    let to = |start, other| unlike(start, move |pair| pair == other);
    assert_eq!(to((50, 40), (39, 0)), ((39, 0), 4, 1));
    assert_eq!(to((50, 40), (41, 0)), ((41, 0), 5, 1));
    // An element with its flag, where the number left goes up.
    let up = |list: &Vec<u8>| *list == [5, 7] || *list == [8];
    let (value, _, steps) = from(&numbers(), &list(&[5, 7]), 400, &up);
    assert_eq!((value, steps), (vec![8], 1));
}

#[test]
fn the_longest_run_goes_first() {
    let five = lists(integers::<u8>().at_least(1)).of_size(5);
    let start = "8/254 1/254 2/254 3/254 4/254";
    // Four numbers go as the last goes up, or one as the next does: the four go.
    let fails = |list: &Vec<u8>| {
        [[9, 2, 3, 4, 5], [6, 1, 1, 1, 1], [3, 3, 4, 5, 1]]
            .contains(&[list[0], list[1], list[2], list[3], list[4]])
    };
    let (value, _, steps) = from(&five.into_domain(), start, 400, &fails);
    assert_eq!((value, steps), (vec![6, 1, 1, 1, 1], 1));
}

#[test]
fn a_choice_after_a_deleted_run_may_pass_its_old_bound() {
    // Its bound was 255, and is 999 once the number before it goes.
    let pair = (integers::<u16>().at_most(999), integers::<u8>()).into_domain();
    let fails = |&pair: &(u16, u8)| pair == (300, 255) || pair == (256, 0);
    let (value, _, steps) = from(&pair, "300/999 255/255", 100, &fails);
    assert_eq!((value, steps), ((256, 0), 1));
}

#[test]
fn no_edge_is_drawn_where_a_choice_is_deleted() {
    // Any text fails, and "-" takes fewer choices than "0", as it's an edge.
    let any = from(&numerals(), "0 0 0", 400, &|_| true);
    assert_eq!((any.0.as_str(), any.2), ("0", 0));
}

#[test]
fn a_choice_after_a_deleted_run_never_wraps() {
    // The largest choice, the least number, has none higher, and 0 none lower.
    let pair = (integers::<i64>(), integers::<i64>()).into_domain();
    let max = u64::MAX;
    let runs = |start: &str| {
        let drawn = from(&pair, start, 100, &|_| true).0;
        from(&pair, start, 100, &move |pair| *pair == drawn).1
    };
    assert_eq!(runs(&format!("0/{max} {max}/{max}")), 1);
    assert_eq!(runs(&format!("0/{max} 0/{max}")), 1);
}

#[test]
fn the_first_step_ends_the_moves() {
    // The last two could swap next, but every other pass goes first.
    let three = (integers::<u8>(), integers::<u8>(), integers::<u8>()).into_domain();
    let sum = |&(a, b, c): &(u8, u8, u8)| u16::from(a) + u16::from(b) + u16::from(c) == 100;
    assert_eq!(
        from(&three, "10/255 60/255 30/255", 100, &sum),
        ((0, 70, 30), 1, 1)
    );
    // By one too.
    assert_eq!(
        from(&three, "1/255 69/255 30/255", 100, &sum),
        ((0, 70, 30), 1, 1)
    );
}

#[test]
fn an_amount_past_the_largest_number_stops_at_it() {
    // The choice at the bound is the least number, as choices step between a number's signs.
    let pair = (integers::<i64>(), integers::<i64>()).into_domain();
    let (max, start) = (u64::MAX, (5, i64::MIN + 3));
    let fails = |pair: &(i64, i64)| *pair == start || pair.1 == i64::MIN;
    assert_eq!(
        from(&pair, &format!("9/{max} {}/{max}", max - 5), 100, &fails),
        ((1, i64::MIN), 1, 1)
    );
}

#[test]
fn a_move_looks_at_no_more_than_400_candidates() {
    // Deleting any of the nines is one candidate, but each is looked at: 20 times 21.
    let start = [&[9; 20][..], &[5]].concat();
    let fails = |list: &Vec<u8>| *list == start || *list == [8; 20];
    let (value, _, steps) = from(&numbers(), &list(&start), 2_000, &fails);
    assert_eq!((value, steps), (start.clone(), 0));
}

#[test]
fn an_element_alone_is_not_deleted_with_nothing_to_lower() {
    // Every pass before these tried that: its first four runs are swaps.
    let zeros = |list: &Vec<u8>| *list == [0, 0];
    assert_eq!(
        from(&numbers(), &list(&[0, 0]), 100, &zeros),
        (vec![0, 0], 24, 0)
    );
}

#[test]
fn nothing_runs_past_the_budget() {
    let (value, runs, steps) = from(&numbers(), &list(&[9; 40]), 5, &|list| list.len() == 40);
    assert_eq!((value.len(), runs, steps), (40, 5, 0));
    // A long input has more pairs than the moves' own limit.
    let (_, runs, _) = from(&numbers(), &list(&[9; 40]), 2_000, &|list| {
        *list == vec![9; 40]
    });
    assert_eq!(runs, 400);
}
