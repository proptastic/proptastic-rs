//! The tests here that start a process or wait on the clock: the end-to-end tier, which the
//! unit tier skips (`cargo xtask tiers`).

use super::*;

#[test]
fn code_that_follows_the_model_passes_saying_what_it_followed() {
    let dir = scratch();
    let leap = |year: u32| year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let claim = for_all(1..=2400_u32)
        .seed(0x5eed)
        .tries(200)
        .followed(settings(&dir, &[]), &leap_year(), leap)
        .map(Ending::claimed)
        .unwrap();
    // Then `why:`, if no pass in this process has pointed to the guide yet.
    let mut lines = claim.lines();
    let (first, how_sure) = (lines.next().unwrap(), lines.next().unwrap());
    assert!(
        first.starts_with("followed model LeapYear 1.2.0 on 200 tries (command) · outcomes leap "),
        "{first}"
    );
    assert_eq!(
        how_sure,
        "  how sure: 0 of 200 tries failed, so under 1.5% of inputs drawn this way fail it \
             (95% confidence)"
    );
    let passed = passed(&dir);
    let model = passed.model.unwrap();
    assert_eq!(model.name, "LeapYear");
    assert_eq!(model.version.as_deref(), Some("1.2.0"));
    assert_eq!(model.kind, "command");
    let outcomes = passed.outcomes.unwrap();
    let names: Vec<&str> = outcomes
        .iter()
        .map(|outcome| outcome.name.as_str())
        .collect();
    assert_eq!(names, ["leap", "common"]);
    assert_eq!(
        outcomes.iter().map(|outcome| outcome.count).sum::<u64>(),
        200
    );
    assert_eq!(outcomes[1].smallest.as_deref(), Some("1"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn code_that_doesn_t_follow_the_model_fails_shrunk() {
    let dir = scratch();
    let failed = for_all(1..=2400_u32)
        .seed(0x5eed)
        .tries(500)
        .followed(settings(&dir, &[]), &leap_year(), |year: u32| year % 4 == 0)
        .unwrap_err();
    assert!(
        failed.starts_with(
            "does not follow model LeapYear 1.2.0 (command)\nmodel LeapYear said false, code \
                 said true (outcome common)\n\n"
        ),
        "{failed}"
    );
    assert!(failed.contains("shrunk counterexample: "), "{failed}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_failure_shrinks_past_what_its_answers_print_to_the_smallest() {
    let dir = scratch();
    // Each answer the code gets wrong prints both, so its message's shape changes with the list's
    // length: the failure is keyed on the model, and shrinks to the shortest that fails.
    let failed = for_all(crate::lists(integers::<u16>()))
        .seed(0x5eed)
        .followed(settings(&dir, &[]), &echo(), |mut numbers: Vec<u16>| {
            if numbers.len() >= 3 {
                numbers.push(0);
            }
            vec![numbers]
        })
        .unwrap_err();
    assert!(
        failed.starts_with(
            "does not follow model Echo (command)\nmodel Echo said [[0, 0, 0]], code said \
             [[0, 0, 0, 0]] (outcome same)\n\n"
        ),
        "{failed}"
    );
    // Any three numbers fail, each and all at once, so none is shown (decision 192).
    assert!(
        failed.contains("shrunk counterexample: [_, _, _]\n"),
        "{failed}"
    );
    assert!(
        failed.contains("pin it: .example(vec![0_u16, 0_u16, 0_u16])\n"),
        "{failed}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_outcome_that_never_came_up_fails_with_the_seed() {
    let dir = scratch();
    let failed = for_all(1..=3_u32)
        .seed(0x5eed)
        .tries(10)
        .followed(settings(&dir, &[]), &leap_year(), |_| false)
        .unwrap_err();
    assert!(
        failed.starts_with(
            "model LeapYear's outcome leap (divisible by 4, not by 100 unless by 400) never \
                 came up in 10 tries (seed 0x5eed), so following it"
        ),
        "{failed}"
    );
    let written = std::fs::read_dir(dir.join("out").join(events::DIR))
        .unwrap()
        .map(|file| std::fs::read_to_string(file.unwrap().path()).unwrap())
        .collect::<Vec<_>>();
    let [event] = written.as_slice() else {
        panic!("one event: {written:?}");
    };
    let event = events::inconclusive(event).unwrap().unwrap();
    assert_eq!(
        (event.why.as_str(), event.names),
        ("outcomes", vec!["leap".into()])
    );
    assert_eq!(event.rendered, failed);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_unreachable_outcome_is_left_out_of_the_floor() {
    let dir = scratch();
    let claim = for_all(1..=3_u32)
        .seed(0x5eed)
        .tries(10)
        .unreachable("leap", "no year here is divisible by 4")
        .followed(settings(&dir, &[]), &leap_year(), |_| false)
        .map(Ending::claimed)
        .unwrap();
    assert!(
        claim.starts_with(
            "followed model LeapYear 1.2.0 on 10 tries (command) · outcomes leap unreachable \
                 (no year here is divisible by 4) · common 10\n"
        ),
        "{claim}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_unreachable_outcome_the_model_hasn_t_got_is_refused() {
    let dir = scratch();
    let refused = for_all(1..=3_u32)
        .unreachable("century", "why")
        .followed(settings(&dir, &[]), &leap_year(), |_| false)
        .unwrap_err();
    assert_eq!(
        refused,
        "proptastic: the model LeapYear has no outcome \"century\": it has leap, common"
    );
}

#[test]
fn several_draws_are_sent_as_an_array_of_each() {
    let dir = scratch();
    let claim = for_all((integers::<i64>(), 0..=1_u8))
        .seed(1)
        .tries(20)
        .followed(settings(&dir, &[]), &echo(), |(number, bit)| (number, bit))
        .map(Ending::claimed)
        .unwrap();
    assert!(claim.starts_with("followed model Echo on 20 tries (command) · outcomes same 20"));
    let one = for_all(integers::<u128>())
        .seed(1)
        .tries(20)
        .followed(settings(&dir, &[]), &echo(), |number| [number])
        .map(Ending::claimed)
        .unwrap();
    assert!(one.starts_with("followed model Echo on 20 tries"), "{one}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn follows_panics_with_a_failure_and_prints_a_pass() {
    let failed = std::panic::catch_unwind(|| {
        for_all(1..=2400_u32)
            .seed(0x5eed)
            .follows(leap_year(), |_| true);
    });
    let payload = failed.err().unwrap();
    let said = payload.downcast_ref::<String>().unwrap();
    // As the settings in the tests' own environment say.
    assert!(
        said.starts_with("does not follow model LeapYear 1.2.0 (command)")
            || said.starts_with("proptastic: PROPTASTIC_"),
        "{said}"
    );
    let leap = |year: u32| year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let passed = std::panic::catch_unwind(|| {
        for_all(1..=2400_u32)
            .seed(0x5eed)
            .follows(leap_year(), leap);
    });
    assert!(passed.is_ok() || std::env::var_os("PROPTASTIC_TRIES").is_some());
}

#[test]
fn a_lean_model_that_starts_and_stops_fails_even_where_an_unbuilt_one_skips() {
    use std::os::unix::fs::PermissionsExt;
    let dir = scratch();
    let bin = dir.join("models").join("lean").join(".lake/build/bin");
    std::fs::create_dir_all(&bin).unwrap();
    let program = bin.join("trading-desk");
    std::fs::write(&program, "#!/bin/sh\nexit 3\n").unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    let refused = for_all(1..=9_u8)
        .followed(settings(&dir, &[]), &lean("TradingDesk"), |_| true)
        .unwrap_err();
    assert_eq!(refused, "the model stopped without a word");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_replay_token_s_try_is_followed_and_claims_nothing() {
    let dir = scratch();
    let followed = |variables: &[(&str, &str)], answer: fn(u32) -> bool| {
        for_all(1900..=2100_u32).seed(0x5eed).followed(
            settings(&dir, variables),
            &leap_year(),
            answer,
        )
    };
    followed(&[], |year| year % 4 == 0).unwrap_err();
    let event = std::fs::read_dir(dir.join("out").join("events"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap();
    let event = std::fs::read_to_string(event.path()).unwrap();
    let token = events::token(&event).unwrap().unwrap();
    let replayed = followed(&[("PROPTASTIC_REPLAY", &token)], |year| {
        year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
    })
    .unwrap();
    assert_eq!(replayed.claimed(), "");
}
