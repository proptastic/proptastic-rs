use super::*;

#[test]
fn a_pass_says_how_many_states_it_visited_and_how_far_in() {
    let search = searched(switches(3), |set| *set, MOST).unwrap();
    assert!(search.done());
    assert_eq!(
        search.passed("p"),
        "p passed in every state: 8, the furthest 3 steps in"
    );
    let still = steps(|| 0_u8).step("look", (), |_: &mut u8, ()| ());
    assert_eq!(
        searched(still, |n| *n, MOST).unwrap().passed("p"),
        "p passed in every state: 1, the furthest 0 steps in"
    );
}

#[test]
fn a_model_with_no_end_fails_and_says_how_far_it_got() {
    let count = || {
        steps(|| 0_u64).step("add", integers::<u64>().at_most(9), |n: &mut u64, by| {
            *n += by
        })
    };
    let ended = stopped(searched(count(), |n| *n, 200));
    assert_eq!(
        ended,
        "p failed: 100,000 runs didn't reach every state\n  states so far: 28\n   the furthest: 3 \
         steps in\n  ! bound what the steps draw or how far the state can go, leave out of \
         .in_every_state(…) what no step depends on, or take it off to sample runs"
    );
    let slow = steps(|| 0_u64).step("add", (), |n: &mut u64, ()| *n += 1);
    let ended = stopped(searched(slow, |n| *n, MOST));
    assert!(ended.starts_with(
        "p failed: the 50 steps a run may take didn't reach every state\n  states so far: 51\n"
    ));
}

#[test]
fn just_as_many_runs_as_it_may_make_is_enough() {
    let runs = 2 + 4 * 4;
    assert!(searched(switches(2), |set| *set, runs).is_ok());
    assert!(searched(switches(2), |set| *set, runs - 1).is_err());
}

#[test]
fn a_state_that_leaves_out_what_the_next_step_depends_on_fails() {
    // The lamp blows on its third press, which its light doesn't show.
    let lamp = steps(|| (false, 0_u8)).step("press", (), |lamp: &mut (bool, u8), ()| {
        lamp.1 += u8::from(lamp.1 < 3);
        lamp.0 = !lamp.0 && lamp.1 < 3;
    });
    let ended = stopped(searched(lamp, |lamp| lamp.0, MOST));
    assert_eq!(
        ended,
        "p failed: two runs reach one state, then go on differently\n    state: false\n  one run: no \
         steps, then press() → true\n  another: press(), press(), then press() → false\n  ! the \
         next step depends on something .in_every_state(…) leaves out: add it"
    );
}

#[test]
fn a_step_one_run_skips_or_hasn_t_is_told_apart() {
    let gate = || steps(|| (0_u8, false));
    // Opening shows nothing, and passing needs it.
    let skips = gate()
        .step("open", (), |gate: &mut (u8, bool), ()| gate.1 = true)
        .step("pass", (), |gate: &mut (u8, bool), ()| gate.0 = 1)
        .when(|gate| gate.1);
    let ended = stopped(searched(skips, |gate| gate.0, MOST));
    assert!(
        ended.contains(
            "  one run: no steps, then skips that step\n  another: open(), then pass() → 1\n"
        ),
        "{ended}"
    );
    // One more to pick from, once opened.
    let more = gate()
        .step("open", (), |gate: &mut (u8, bool), ()| gate.1 = true)
        .step(
            "pick",
            from_state(|gate: &(u8, bool)| integers::<u8>().at_most(u8::from(gate.1))),
            |_: &mut (u8, bool), _| (),
        );
    let ended = stopped(searched(more, |gate| gate.0, MOST));
    assert!(
        ended.contains(
            "  one run: no steps, then has no such step to take\n  another: open(), then pick(1) → 0\n"
        ),
        "{ended}"
    );
    // One fewer.
    let fewer = gate()
        .step("open", (), |gate: &mut (u8, bool), ()| gate.1 = true)
        .step(
            "pick",
            from_state(|gate: &(u8, bool)| integers::<u8>().at_most(u8::from(!gate.1))),
            |_: &mut (u8, bool), _| (),
        );
    let ended = stopped(searched(fewer, |gate| gate.0, MOST));
    assert!(
        ended.contains(
            "  one run: no steps, then pick(1) → 0\n  another: open(), then has no such step to take\n"
        ),
        "{ended}"
    );
}

#[test]
fn a_state_unequal_to_itself_fails_at_once() {
    let started = Rc::new(Cell::new(0));
    let ids =
        steps(move || started.replace(started.get() + 1)).step("look", (), |_: &mut u32, ()| ());
    let ended = stopped(searched(ids, |id| *id, MOST));
    assert_eq!(
        ended,
        "p failed: its state at the start isn't equal to itself\n  one run: 0\n  another: 1\n  ! a \
         run of no steps must always end in one state: give .in_every_state(…) what the next step \
         depends on, and start each run the same"
    );
}

#[test]
fn a_draw_that_s_discarded_is_a_way_that_goes_nowhere() {
    let odd = steps(|| 0_u8).step(
        "set",
        integers::<u8>().at_most(3).map(|n| {
            assume(n % 2 == 1);
            n
        }),
        |at: &mut u8, n| *at = n,
    );
    let search = searched(odd, |at| *at, MOST).unwrap();
    assert_eq!(
        search.passed("p"),
        "p passed in every state: 3, the furthest 1 step in"
    );
}

#[test]
fn the_other_runs_are_compared_up_to_a_limit_each_state_s_first_before_any_second() {
    let search = searched(switches(3), |set| *set, 60).unwrap();
    // 8 states by 6 ways are 48 runs, 41 of them to a state seen before; 60 more compare ten.
    assert_eq!(
        search.passed("p"),
        "p passed in every state: 8, the furthest 3 steps in · 10 of 41 other runs to them compared"
    );
    let order = search.to_compare();
    assert!(order[..8].iter().all(|(_, other)| *other == 0));
    assert!(order[8..].iter().all(|(_, other)| *other > 0));
}

#[test]
fn the_desk_keeps_its_limit_in_every_state_and_its_reopening_bug_is_found() {
    let whole = |desk: &Desk| {
        (
            desk.position,
            desk.leases.clone(),
            desk.out.clone(),
            desk.closed,
        )
    };
    assert_eq!(
        searched(desk(true), whole, MOST).unwrap().passed("p"),
        "p passed in every state: 90, the furthest 7 steps in"
    );
    let message = failure(desk(false), |property| property.in_every_state(whole));
    assert!(
        message.starts_with("invariant \"within the limit\" broke after step 7: execute("),
        "{message}"
    );
    // Without what's still out, the shortest runs miss the bug, and comparing the rest doesn't.
    let ended = stopped(searched(
        desk(true),
        |desk| (desk.position, desk.leases.clone(), desk.closed),
        MOST,
    ));
    assert!(ended.contains("two runs reach one state, then go on differently"));
}
