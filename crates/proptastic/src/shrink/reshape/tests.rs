use proptastic_files::choices::Choice;

use super::*;
use crate::branches::tests::tree;
use crate::checker::now;
use crate::shrink::{Ran, Replaying};
use crate::spans::Label;
use crate::{Source, booleans, integers, recursive_from};

#[test]
fn a_raised_flag_is_tried_with_room_made_around_it() {
    // The inmost branch's flag is low, in a branch whose number is 4 of 9.
    let raised = tree().with(4, 0, 1);
    assert_eq!(turned(&tree(), 4), [raised.clone(), raised.with(3, 0, 5)]);
}

#[test]
fn a_flag_turned_low_needs_no_room() {
    let high = tree().with(4, 0, 1);
    assert_eq!(turned(&high, 4), [tree()]);
}

#[test]
fn a_branch_in_no_other_has_no_room_to_make() {
    let low = tree().with(1, 0, 0);
    assert_eq!(turned(&low, 1), [tree()]);
}

/// Runs of a tree two branches deep that always fails the same way, never simpler than it was.
fn runs(budget: u32) -> (u32, u32) {
    let domain = recursive_from(2, |left: u32, inner| {
        crate::domain(move |source: &mut Source| {
            let more = left > 0 && source.draw(booleans());
            let number = source.draw(integers::<u32>().at_most(9));
            if more {
                number + source.draw(inner(left - 1))
            } else {
                number
            }
        })
    });
    let mut asked = 0;
    let start = {
        let choices = [(1, 1), (5, 9), (1, 1), (5, 9), (5, 9)];
        let choices = choices.map(|(value, bound)| Choice { value, bound });
        let mut source = Source::spanned(&choices);
        source.draw_in(Label::Draw, &domain);
        source.drawn()
    };
    let mut test = Replaying(async |replay: &dyn Fn() -> Source| {
        let mut source = replay();
        source.draw_in(Label::Draw, &domain);
        asked += 1;
        Ran {
            drawn: Some(source.drawn()),
            failed: false,
        }
    });
    let shrunk = now(reshaped(start, &mut test, budget));
    (asked, shrunk.runs)
}

#[test]
fn it_stops_once_the_budget_is_spent() {
    assert_eq!([0, 1, 3].map(runs), [(0, 0), (1, 1), (3, 3)]);
}

#[test]
fn a_replayed_test_says_what_failed_and_nothing_of_what_passed() {
    let mut test = Replaying(async |replay: &dyn Fn() -> Source| {
        let mut source = replay();
        let number = source.draw_in(Label::Draw, &integers::<u32>().at_most(9));
        Ran {
            drawn: Some(source.drawn()),
            failed: number > 4,
        }
    });
    let mut kept = |value| {
        let failed = now(test.failing(&[Choice { value, bound: 9 }]));
        failed.map(|drawn| drawn.choices[0].value)
    };
    assert_eq!([4, 5].map(&mut kept), [None, Some(5)]);
}
