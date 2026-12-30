//! A run whose floor judges the runs once they all ran, as a spec followed by TLC traces does
//! (decision 110), by a floor of the test's own: a digit it refuses fails the check only once it's
//! judged, as a step TLC doesn't allow does.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use proptastic_files::events::Model;

use super::*;
use crate::following::{Again, Floor, Followed, Unmet, unmet};
use crate::search::armed::Armed;

/// A floor that judges the digits the tries checked once they all ran, refusing `refused`.
#[derive(Default)]
pub(super) struct Judging {
    pub(super) refused: Option<u64>,
    /// What judging says in place of what the digits do, when it isn't theirs: an error, or a
    /// failure though no digit is refused.
    pub(super) said: Option<Result<bool, String>>,
    /// An outcome that never came up, which the floor fails on.
    pub(super) unmet: Option<&'static str>,
    /// Whether each digit is judged as it's checked.
    pub(super) on: Cell<bool>,
    /// Each time the run turned judging on or off.
    pub(super) turned: RefCell<Vec<bool>>,
    /// The digits the tries checked, each try run again for `nondeterministic` left out.
    pub(super) checked: RefCell<Vec<u64>>,
}

impl Floor for Judging {
    fn floor(&self, _again: &Again) -> Result<Followed, Unmet> {
        if let Some(name) = self.unmet {
            return Err(unmet(name, format!("{name} never came up")));
        }
        let model = Model {
            name: "Digits".into(),
            version: None,
            kind: "TLA+".into(),
            proved: Vec::new(),
        };
        Ok(Followed {
            model,
            outcomes: Vec::new(),
        })
    }

    fn judges_later(&self) -> bool {
        true
    }

    fn judging(&self, on: bool) {
        self.on.set(on);
        self.turned.borrow_mut().push(on);
    }

    fn failed_later(&self) -> Result<bool, String> {
        let digits = self.checked.borrow();
        let failed = self
            .said
            .clone()
            .unwrap_or_else(|| Ok(digits.iter().any(|digit| Some(*digit) == self.refused)))?;
        self.on.set(failed);
        Ok(failed)
    }
}

/// How a run of `judging` checks digits: `discarded` is assumed away, `failing` fails as any
/// check does, and the digit `judging` refuses fails once it's judged.
pub(super) struct Checking {
    discarded: Option<u64>,
    failing: Option<u64>,
}

/// Checks that nothing discards and nothing fails.
pub(super) const NOTHING: Checking = Checking {
    discarded: None,
    failing: None,
};

/// The digits a property seeded 1 checks, under `variables`, judged by `judging` and checked as
/// `checking` says, and how it ended.
pub(super) fn judged(
    dir: &Path,
    variables: &[(&str, &str)],
    judging: &Rc<Judging>,
    checking: &Checking,
) -> Result<u32, String> {
    let floor: Rc<dyn Floor> = Rc::clone(judging) as Rc<dyn Floor>;
    let judge = Rc::clone(judging);
    let property = for_all(Digits)
        .seed(1)
        .tries(5)
        .allow("nondeterministic", "counts its checks");
    let check = move |digit: u64| {
        if !crate::health::running_again() {
            judge.checked.borrow_mut().push(digit);
        }
        assume(Some(digit) != checking.discarded);
        let refused = judge.on.get() && Some(digit) == judge.refused;
        assert!(!refused, "digit {digit} isn't allowed");
        assert!(Some(digit) != checking.failing, "digit {digit} fails");
    };
    property.ran_with(settings(dir, variables), Armed::taken, check, Some(floor))
}

/// The digits a property seeded 1 checks when nothing fails, in order.
fn drawn() -> Vec<u64> {
    let judging = Rc::new(Judging::default());
    let nothing = Checking {
        discarded: None,
        failing: None,
    };
    judged(&scratch(), &[], &judging, &nothing).unwrap();
    judging.checked.take()
}

#[test]
fn a_run_judged_later_judges_its_examples_as_they_run() {
    let judging = Rc::new(Judging::default());
    let nothing = Checking {
        discarded: None,
        failing: None,
    };
    judged(&scratch(), &[], &judging, &nothing).unwrap();
    assert_eq!(*judging.turned.borrow(), [true, false]);
}

#[test]
fn a_digit_refused_once_judged_fails_the_first_try_that_checked_it() {
    let digits = drawn();
    let (discarded, refused) = (digits[0], digits[2]);
    assert!(discarded != refused && digits[1] != refused, "{digits:?}");
    let dir = scratch();
    let file = dir.join("runs.tsv");
    let log = file.display().to_string();
    let judging = Rc::new(Judging {
        refused: Some(refused),
        ..Judging::default()
    });
    let checking = Checking {
        discarded: Some(discarded),
        failing: None,
    };
    let failed = judged(&dir, &[("PROPTASTIC_LOG", &log)], &judging, &checking).unwrap_err();
    // The discarded try isn't run again: the refused digit is the second try that counted.
    assert!(failed.contains("failed after 2 tries"), "{failed}");
    assert!(
        failed.contains(&format!("shrunk counterexample: {refused}")),
        "{failed}"
    );
    let line = logged(&file).pop().unwrap();
    assert_eq!([&line[3], &line[4], &line[6]], ["failed", "2", "-"]);
}

#[test]
fn a_failure_found_before_the_runs_were_judged_gives_way_to_a_refused_digit_checked_earlier() {
    let digits = drawn();
    let (refused, failing) = (digits[0], digits[3]);
    assert!(refused != failing, "{digits:?}");
    let judging = Rc::new(Judging {
        refused: Some(refused),
        ..Judging::default()
    });
    let checking = Checking {
        discarded: None,
        failing: Some(failing),
    };
    let dir = scratch();
    let file = dir.join("runs.tsv");
    let log = file.display().to_string();
    let failed = judged(&dir, &[("PROPTASTIC_LOG", &log)], &judging, &checking).unwrap_err();
    assert!(failed.contains("failed after 1 try"), "{failed}");
    assert!(
        failed.contains(&format!("digit {refused} isn't allowed")),
        "{failed}"
    );
    // Found once, where the run stopped: the tries left aren't run.
    let lines = logged(&file);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!([&lines[0][3], &lines[0][4]], ["failed", "1"]);
}

#[test]
fn what_couldn_t_be_judged_fails_the_property() {
    let judging = Rc::new(Judging {
        said: Some(Err("TLC broke".into())),
        ..Judging::default()
    });
    let nothing = Checking {
        discarded: None,
        failing: None,
    };
    let failed = judged(&scratch(), &[], &judging, &nothing).unwrap_err();
    assert!(failed.contains("TLC broke"), "{failed}");
}

#[test]
fn a_failure_once_judged_that_no_try_run_again_fails_is_flaky() {
    let judging = Rc::new(Judging {
        said: Some(Ok(true)),
        ..Judging::default()
    });
    let nothing = Checking {
        discarded: None,
        failing: None,
    };
    let dir = scratch();
    let failed = judged(&dir, &[], &judging, &nothing).unwrap_err();
    assert_eq!(inconclusive(&dir, &failed), ("flaky".into(), vec![], 5));
    assert!(
        failed.contains(&format!(
            ": a step its runs took failed once they all ran, but no run fails when run again: {}",
            report::FLAKY
        )),
        "{failed}"
    );
}

/// The event of a property that failed with no counterexample, which says `failed` whole: why, the
/// names it's about, and the tries that passed.
fn inconclusive(dir: &Path, failed: &str) -> (String, Vec<String>, u64) {
    let event = events::read_inconclusive(&dir.join("out"), &id())
        .unwrap()
        .unwrap();
    assert_eq!(event.rendered, failed);
    (event.why, event.names, event.tries)
}

#[test]
fn an_outcome_that_never_came_up_is_written_in_place_of_the_pass() {
    let judging = Rc::new(Judging {
        unmet: Some("ten"),
        ..Judging::default()
    });
    let nothing = Checking {
        discarded: None,
        failing: None,
    };
    let dir = scratch();
    let failed = judged(&dir, &[], &judging, &nothing).unwrap_err();
    assert_eq!(failed, "ten never came up");
    assert_eq!(
        inconclusive(&dir, &failed),
        ("outcomes".into(), vec!["ten".into()], 5)
    );
}

#[test]
fn a_failure_found_before_the_runs_were_judged_is_judged_before_the_health_checks() {
    // Over 3 in 4 tries are discarded, which the health checks fail once the run ends; the
    // fifth try that counts fails first, and those before it are refused once judged.
    let judging = Rc::new(Judging {
        refused: Some(0),
        ..Judging::default()
    });
    let floor: Rc<dyn Floor> = Rc::clone(&judging) as Rc<dyn Floor>;
    let judge = Rc::clone(&judging);
    let counted = Cell::new(0);
    let check = move |digit: u64| {
        let first = !judge.on.get() && !crate::health::running_again();
        if first {
            judge.checked.borrow_mut().push(digit);
        }
        assume(digit == 0);
        let refused = judge.on.get() && Some(digit) == judge.refused;
        assert!(!refused, "digit {digit} isn't allowed");
        if first {
            counted.set(counted.get() + 1);
            assert!(counted.get() != 5, "the fifth try fails");
        }
    };
    let property = for_all(Digits).seed(1).tries(50);
    let failed = property
        .ran_with(settings(&scratch(), &[]), Armed::taken, check, Some(floor))
        .unwrap_err();
    let drawn = judging.checked.take();
    let discarded = drawn.iter().filter(|digit| **digit != 0).count();
    assert!((20..100).contains(&drawn.len()), "{drawn:?}");
    assert!(discarded * 4 > drawn.len() * 3, "{drawn:?}");
    assert!(failed.contains("digit 0 isn't allowed"), "{failed}");
}
