//! A run given a replay token: when a failure prints one, and the one input it runs.

use proptastic_files::token::Token;

use super::*;
use crate::run::replayed::{line, went};
use crate::{SourceForm, from_state, steps};

/// An order with no source form, so nothing can pin one.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Order {
    held: u64,
    open: bool,
}

impl SourceForm for Order {}

/// Orders of up to `most` held, open or not: two choices.
struct Orders {
    most: u64,
}

const ORDERS: Orders = Orders { most: 5_000 };

impl Domain<Order> for Orders {
    fn draw(&self, source: &mut Source) -> Order {
        Order {
            held: source.choice(self.most),
            open: source.choice(1) == 1,
        }
    }
}

/// The orders a property seeded 1 checks, over orders of up to `most`, pinning one, and how it
/// ended: failing on those `fails` says.
fn orders(
    dir: &Path,
    variables: &[(&str, &str)],
    most: u64,
    fails: impl Fn(Order) -> bool,
) -> (Vec<Order>, Result<(), String>) {
    let mut seen = Vec::new();
    let pinned = Order {
        held: 0,
        open: true,
    };
    let property = for_all(Orders { most })
        .seed(1)
        .example(pinned)
        .allow("nondeterministic", "counts its checks");
    let ended = property.run(settings(dir, variables), |order| {
        seen.push(order);
        assert!(!fails(order), "no");
    });
    (seen, ended)
}

/// A shut order of at least 1,000, which shrinks to 1,000.
fn large(order: Order) -> bool {
    order.held >= 1_000 && !order.open
}

const SMALLEST: Order = Order {
    held: 1_000,
    open: false,
};

/// The token in the last event under `dir`, if it has one.
fn token_in(dir: &Path) -> Option<String> {
    events::read_token(&dir.join("out"), &id()).unwrap()
}

/// The token of the last failure under `dir`.
fn token(dir: &Path) -> String {
    token_in(dir).unwrap()
}

/// The line of `failure` whose key is `key`, without the key.
fn fact<'a>(failure: &'a str, key: &str) -> Option<&'a str> {
    let key = format!("{key}: ");
    failure
        .lines()
        .find_map(|line| line.trim_start().strip_prefix(&key))
}

/// The name of the test this thread runs, as a failure says it.
fn name() -> String {
    let thread = std::thread::current();
    let path = thread.name().unwrap();
    path.rsplit("::").next().unwrap().to_string()
}

/// What a token that doesn't fit the test this thread runs is refused with.
fn misfit(token: &str) -> String {
    format!(
        "proptastic: the replay token {}_… doesn't fit {}: it's from another test, or this one's \
         domains have changed since",
        &token[..12],
        name()
    )
}

#[test]
fn an_input_with_no_source_form_has_a_replay_line_before_its_rerun() {
    let dir = scratch();
    let cli = [("PROPTASTIC_COMMANDS", "proptastic")];
    let property = for_all(ORDERS).run(settings(&dir, &cli), |order| assert!(!large(order)));
    let failure = property.unwrap_err();
    let token = token(&dir);
    let input = Choices::parse("1000/5000 0/1").unwrap();
    assert_eq!(token, Token::of(&id(), &input, None).unwrap().to_string());
    let line = format!("proptastic run --only='{}' --replay={token}", id());
    assert_eq!(fact(&failure, "replay"), Some(line.as_str()));
    assert!(fact(&failure, "pin it").unwrap().starts_with(".seed("));
    let at = |key: &str| failure.find(&format!(" {key}: ")).unwrap();
    assert!(at("failed at") < at("replay") && at("replay") < at("rerun"));
}

#[test]
fn an_input_a_pin_holds_has_its_token_in_the_event_alone() {
    let dir = scratch();
    let failure = checked(&dir, &[], |digit| digit >= 3).1.unwrap_err();
    assert_eq!(fact(&failure, "replay"), None);
    assert!(token(&dir).ends_with("_3"));
    // Saved, only this machine has it.
    let failure = checked(&dir, &[], |digit| digit >= 3).1.unwrap_err();
    let line = format!("PROPTASTIC_REPLAY={} {}", token(&dir), this_test());
    assert_eq!(fact(&failure, "replay"), Some(line.as_str()));
}

#[test]
fn a_corpus_entry_s_failure_has_a_replay_line() {
    let dir = scratch();
    let record = [("PROPTASTIC_CORPUS_RECORD", "true")];
    checked(&dir, &record, |digit| digit >= 3).1.unwrap_err();
    counterexamples::delete(&dir.join("out"), &id()).unwrap();
    let failure = checked(&dir, &[], |digit| digit >= 3).1.unwrap_err();
    assert!(failure.contains(" failed after 1 try "), "{failure}");
    assert!(failed(&dir).from_corpus.unwrap());
    assert!(fact(&failure, "replay").is_some(), "{failure}");
}

#[test]
fn a_pinned_example_s_failure_has_no_token() {
    let dir = scratch();
    let tokens = [("PROPTASTIC_TOKENS", "on")];
    let failure = orders(&dir, &tokens, 9, |_| true).1.unwrap_err();
    assert_eq!(fact(&failure, "replay"), None);
    assert_eq!(token_in(&dir), None);
}

#[test]
fn every_failure_has_a_replay_line_when_asked() {
    let dir = scratch();
    let tokens = [("PROPTASTIC_TOKENS", "true")];
    let failure = checked(&dir, &tokens, |digit| digit >= 3).1.unwrap_err();
    assert!(fact(&failure, "pin it").unwrap().starts_with(".example("));
    let line = fact(&failure, "replay").unwrap();
    assert!(line.starts_with(&format!("PROPTASTIC_REPLAY={} ", token(&dir))));
}

/// The failure of a list of `size` numbers with no source form, unshrunk, under `tokens`.
fn wide(dir: &Path, size: usize, tokens: &str) -> String {
    #[derive(Debug)]
    struct Wide;
    impl SourceForm for Wide {}
    struct Wides(usize);
    impl Domain<Wide> for Wides {
        fn draw(&self, source: &mut Source) -> Wide {
            for _ in 0..self.0 {
                source.even(0);
                source.even(1_u64 << 63);
            }
            Wide
        }
    }
    let variables = [
        ("PROPTASTIC_SHRINK", "false"),
        ("PROPTASTIC_REPLAY", "false"),
        ("PROPTASTIC_TOKENS", tokens),
    ];
    let property = for_all(Wides(size)).seed(1);
    let ended = property.run(settings(dir, &variables), |_| assert!(dir.is_file(), "no"));
    ended.unwrap_err()
}

#[test]
fn a_token_over_a_thousand_characters_is_in_the_event_alone_unless_asked() {
    let dir = scratch();
    assert!(fact(&wide(&dir, 20, "off"), "replay").is_some());
    assert!(token(&dir).len() <= 1_000);
    assert_eq!(fact(&wide(&dir, 60, "off"), "replay"), None);
    assert!(token(&dir).len() > 1_000);
    assert!(fact(&wide(&dir, 60, "on"), "replay").is_some());
}

#[test]
fn a_token_runs_its_input_alone_and_fails_unshrunk() {
    let dir = scratch();
    orders(&dir, &[], 5_000, large).1.unwrap_err();
    let token = token(&dir);
    std::fs::remove_dir_all(dir.join("corpus")).unwrap();
    let replay = [
        ("PROPTASTIC_REPLAY", token.as_str()),
        ("PROPTASTIC_CORPUS_RECORD", "true"),
        ("PROPTASTIC_AGENT", "off"),
    ];
    let (seen, ended) = orders(&dir, &replay, 5_000, |order| order.held >= 500);
    assert_eq!(seen, [SMALLEST]);
    let failure = ended.unwrap_err();
    let header = format!("\n{} failed on the replayed input\n", name());
    assert!(failure.contains(&header), "{failure}");
    assert_eq!(
        fact(&failure, "counterexample"),
        Some("Order { held: 1000, open: false }")
    );
    assert_eq!(fact(&failure, "pin it"), None);
    assert_eq!(fact(&failure, "rerun"), None);
    let line = format!("PROPTASTIC_REPLAY={token} {}", this_test());
    assert_eq!(fact(&failure, "replay"), Some(line.as_str()));
    let event = failed(&dir);
    assert_eq!(token_in(&dir).as_ref(), Some(&token));
    assert_eq!(
        (event.shrunk, event.flaky, event.tries),
        (false, false, Some(0))
    );
    assert_eq!((event.from_corpus, event.rerun), (Some(false), None));
    // Saved as any counterexample is, but not added to the corpus.
    let saved = counterexamples::read(&dir.join("out"), &id())
        .unwrap()
        .unwrap();
    assert_eq!(saved.choices.text(), "1000/5000 0/1");
    assert!(!dir.join("corpus").exists());
}

#[test]
fn a_replayed_failure_leads_with_its_verdict_and_keeps_its_pin() {
    let dir = scratch();
    checked(&dir, &[], |digit| digit >= 3).1.unwrap_err();
    let token = token(&dir);
    let replay = [
        ("PROPTASTIC_REPLAY", token.as_str()),
        ("PROPTASTIC_AGENT", "on"),
    ];
    let (seen, ended) = checked(&dir, &replay, |digit| digit >= 3);
    assert_eq!(seen, [3]);
    let failure = ended.unwrap_err();
    let verdict = "proptastic: FAIL · a property failed on the replayed input\n";
    assert!(failure.starts_with(verdict), "{failure}");
    assert_eq!(fact(&failure, "pin it"), Some(".example(3_u64)"));
}

#[test]
fn a_token_whose_input_passes_writes_its_event_and_changes_no_other_file() {
    let dir = scratch();
    orders(&dir, &[], 5_000, large).1.unwrap_err();
    let token = token(&dir);
    let replay = [("PROPTASTIC_REPLAY", token.as_str())];
    let (seen, ended) = orders(&dir, &replay, 5_000, |_| false);
    assert_eq!((seen, ended), (vec![SMALLEST], Ok(())));
    let event = passed(&dir);
    assert_eq!(token_in(&dir), Some(token));
    assert_eq!((event.tries, event.discarded, event.corpus), (1, 0, 0));
    assert_eq!((event.seed.as_str(), event.how_sure), ("0x1", None));
    assert!(
        counterexamples::read(&dir.join("out"), &id())
            .unwrap()
            .is_some()
    );
}

#[test]
fn an_input_the_check_now_assumes_away_is_discarded() {
    let dir = scratch();
    checked(&dir, &[], |digit| digit >= 3).1.unwrap_err();
    let token = token(&dir);
    let replay = settings(&dir, &[("PROPTASTIC_REPLAY", &token)]);
    let property = for_all(Digits);
    property.run(replay, |digit| assume(digit < 3)).unwrap();
    assert_eq!((passed(&dir).tries, passed(&dir).discarded), (0, 1));
}

#[test]
fn a_token_for_other_domains_is_refused_before_its_check_runs() {
    let dir = scratch();
    orders(&dir, &[], 5_000, large).1.unwrap_err();
    let token = token(&dir);
    let replay = [("PROPTASTIC_REPLAY", token.as_str())];
    // The same values under another bound, and a value past its bound.
    for most in [6_000, 999] {
        let (seen, ended) = orders(&dir, &replay, most, |_| true);
        assert_eq!((seen, ended), (Vec::new(), Err(misfit(&token))), "{most}");
    }
    // Fewer draws, then more.
    let (seen, ended) = checked(&dir, &replay, |_| true);
    assert_eq!((seen, ended), (Vec::new(), Err(misfit(&token))));
    let several =
        for_all((ORDERS, ORDERS)).run(settings(&dir, &replay), |_| assert!(dir.is_file(), "ran"));
    assert_eq!(several.unwrap_err(), misfit(&token));
}

#[test]
fn another_test_s_token_is_refused_though_its_domains_are_the_same() {
    let dir = scratch();
    let input = Choices::parse("3/9").unwrap();
    let other = Token::of("another", &input, None).unwrap().to_string();
    let (seen, ended) = checked(&dir, &[("PROPTASTIC_REPLAY", &other)], |_| true);
    assert_eq!((seen, ended), (Vec::new(), Err(misfit(&other))));
    let own = Token::of(&id(), &input, None).unwrap().to_string();
    let (seen, ended) = checked(&dir, &[("PROPTASTIC_REPLAY", &own)], |_| false);
    assert_eq!((seen, ended), (vec![3], Ok(())));
}

/// Steps that withdraw up to what's left of 10, drawn as each is taken; the last coin costs a
/// fee, unless `fixed`.
fn withdrawing(dir: &Path, token: &str, fixed: bool) -> Result<(), String> {
    let account = steps(|| 10_i64)
        .step(
            "withdraw",
            from_state(|left: &i64| 0..=(*left).max(0)),
            move |left, amount| {
                let fee = i64::from(!fixed && *left == amount);
                *left -= amount + fee;
            },
        )
        .invariant("not below zero", |left| *left >= 0);
    let settings = settings(dir, &[("PROPTASTIC_REPLAY", token)]);
    for_all(account).seed(1).played(settings)
}

#[test]
fn a_stateful_run_s_token_replays_its_steps_and_may_go_on_past_them() {
    let dir = scratch();
    withdrawing(&dir, "true", false).unwrap_err();
    let token = token(&dir);
    let failure = withdrawing(&dir, &token, false).unwrap_err();
    assert!(
        failure.contains(" failed on the replayed input\n"),
        "{failure}"
    );
    assert!(failure.contains("\n  steps:\n"), "{failure}");
    withdrawing(&dir, &token, true).unwrap();
    assert_eq!(token_in(&dir).as_ref(), Some(&token));
    // Drawn as they're taken, another test's are told apart only once they ran.
    let other = token.replacen(&token[4..12], "00000000", 1);
    assert_eq!(withdrawing(&dir, &other, true), Err(misfit(&other)));
}

#[test]
fn a_replay_is_in_the_manifest() {
    let dir = scratch();
    let input = Choices::parse("3/9").unwrap();
    let token = Token::of(&id(), &input, None).unwrap().to_string();
    let ended = checked(&dir, &[("PROPTASTIC_REPLAY", &token)], |_| false).1;
    assert_eq!(ended, Ok(()));
    let listed = manifest::read(&dir.join("out")).unwrap().unwrap();
    let ids: Vec<&str> = listed
        .properties
        .iter()
        .map(|one| one.id.as_str())
        .collect();
    assert_eq!(ids, [id()]);
}

/// Digits, but for the first drawn after `turns` others, which are of one more.
struct Turning {
    turns: std::cell::Cell<u32>,
}

impl Domain<u64> for Turning {
    fn draw(&self, source: &mut Source) -> u64 {
        let left = self.turns.get().checked_sub(1);
        self.turns.set(left.unwrap_or_default());
        source.choice(if left.is_some() { 9 } else { 10 })
    }
}

#[test]
fn a_replay_that_no_longer_fits_when_it_s_judged_is_refused() {
    let dir = scratch();
    let input = Choices::parse("3/9").unwrap();
    let token = Token::of(&id(), &input, None).unwrap().to_string();
    let judging: Rc<dyn crate::following::Floor> = Rc::new(judged::Judging {
        said: Some(Ok(true)),
        ..judged::Judging::default()
    });
    let turning = Turning {
        turns: std::cell::Cell::new(1),
    };
    let replay = settings(&dir, &[("PROPTASTIC_REPLAY", &token)]);
    let armed = crate::search::armed::Armed::taken;
    let ended = for_all(turning).ran_with(replay, armed, |_| {}, Some(judging));
    assert_eq!(ended, Err(misfit(&token)));
}

#[test]
fn a_run_judged_later_is_replayed_again_to_be_judged() {
    let dir = scratch();
    let input = Choices::parse("3/9").unwrap();
    let token = Token::of(&id(), &input, None).unwrap().to_string();
    let replay = [("PROPTASTIC_REPLAY", token.as_str())];
    let judged = |refused| {
        let judging = Rc::new(judged::Judging {
            refused,
            ..judged::Judging::default()
        });
        let ended = judged::judged(&dir, &replay, &judging, &judged::NOTHING);
        assert_eq!(judging.turned.take(), [false], "judged once it ran");
        (judging.checked.take(), ended)
    };
    let (digits, ended) = judged(Some(3));
    assert_eq!(digits, [3, 3]);
    let failure = ended.unwrap_err();
    assert!(failure.contains("digit 3 isn't allowed"), "{failure}");
    assert!(
        failure.contains(" failed on the replayed input\n"),
        "{failure}"
    );
    assert_eq!(judged(Some(4)), (vec![3], Ok(0)));
    let unjudged = Rc::new(judged::Judging {
        said: Some(Err("no TLC".into())),
        ..judged::Judging::default()
    });
    let ended = judged::judged(&dir, &replay, &unjudged, &judged::NOTHING);
    assert_eq!(ended, Err("no TLC".into()));
}

#[test]
fn a_replay_s_empty_claim_says_nothing() {
    assert_eq!(line(""), "");
    assert_eq!(line("passed"), "passed\n");
}

#[test]
fn a_replay_that_didn_t_fail_says_how_it_went() {
    let same = Some(("2026e", "2026e"));
    assert_eq!(
        went("sort", None, same, 100),
        "sort passed on the replayed input"
    );
    assert_eq!(
        went("sort", Some("assume"), None, 100),
        "sort discarded the replayed input: assume"
    );
    assert_eq!(
        went("sort", None, Some(("2026a", "2026e")), 100),
        "sort passed on the replayed input\n  ! the token was made under tzdb 2026a and replayed \
         under 2026e: a zone's rules may have changed, and with them the value its choices draw"
    );
}
