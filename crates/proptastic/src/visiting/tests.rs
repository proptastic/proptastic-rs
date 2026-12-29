use super::*;

/// A search given 200,000 runs, once each of 400 states has been gone on from by 300 ways.
#[test]
fn as_many_others_are_kept_as_there_are_runs_to_compare_whatever_the_limit() {
    let keys = Keys::new(|at: &u32| *at);
    let mut search = Search::of_at_most(keys, 2 * MOST);
    for state in 0..400 {
        for way in 0..300 {
            let step = [Choice {
                value: way,
                bound: 299,
            }];
            let to = (state + way as u32) % 400;
            search.places.graph().borrow_mut().took(state, &step, to);
        }
    }
    let mut place = 0;
    while place < search.order.len() {
        search.place_from(place);
        place += 1;
    }
    search.find_others();
    assert_eq!(search.every_other, 120_000 - 399);
    let others = search.to_compare();
    assert_eq!(others.len(), 250 * 400);
    assert!(others.iter().all(|&(_, nth)| nth < 250));
}
