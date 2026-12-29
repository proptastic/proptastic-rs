//! [`Trace`], what a stateful test's run did up to its failure, as the failure shows it: the steps
//! it took, numbered, the state after the last when the steps have a text for it, and the pin that
//! replays them (decision 32).

use std::fmt::{self, Debug};
use std::rc::Rc;
use std::sync::Arc;

use proptastic_files::choices::Choice;

use crate::form::Form;
use crate::handles::Kept;
use crate::source_form::Plain;
use crate::source_form::{SourceForm, quoted};

/// What the pin of steps named by their names notes: typed pins are `#[step_builder]`'s (the
/// `stepBuilder` binding).
const TYPED_PINS: &str = "typed pins come from #[step_builder]";

/// One step as a failure shows it: for people, `withdraw("alice", 1)`, and as the source that pins
/// it, `step("withdraw", ("alice".to_string(), 1_i64))`, none when an argument has no source form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Said {
    pub shown: Form,
    pub source: Option<Form>,
    /// Whether its pin names the step by its name, `step("withdraw", …)`, so the pin line notes
    /// where typed pins come from; a step `#[step_builder]` made pins as itself.
    pub by_name: bool,
    /// The module whose functions its pin calls, `bank::banking_step`, which the pin line notes
    /// a `use` of: a step `#[step_builder]` made, or one whose pin names a handle by the
    /// reference a step builder made, `account(1)` (decision 105).
    pub uses: Option<&'static str>,
    /// Its arguments as plain values, as a TLA+ spec's `last` compares them; none when one has no
    /// plain kind, and no step of a spec with arguments is then this one.
    pub plain: Option<Vec<Plain>>,
}

impl Said {
    /// The step as one that kept `kept`, shown as making them: `let account1 = open()`, or
    /// `open()  // keeps account1, account2` for several (decision 105).
    pub(crate) fn keeping(self, kept: &[Kept]) -> Self {
        let names: Vec<String> = kept.iter().map(|kept| kept.shown().flat()).collect();
        let shown = match names.as_slice() {
            [] => self.shown,
            [one] => Form::field(format!("let {one} = "), self.shown),
            several => self
                .shown
                .followed_by(&format!("  // keeps {}", several.join(", "))),
        };
        Self { shown, ..self }
    }
}

/// What draws a step's arguments again, from the choices they were drawn from, to say the step.
pub(crate) type Again = Rc<dyn Fn(&[Choice]) -> Said>;

/// What a step says of itself, once it's asked: a run that passes shows none of its steps, and
/// writing them out would cost more than taking them.
pub(crate) enum Told {
    Said(Box<Said>),
    /// The choices its arguments were drawn from, and what says it from them.
    Drawn {
        choices: Vec<Choice>,
        again: Again,
    },
}

impl Told {
    pub(crate) fn said(&self) -> Said {
        match self {
            Self::Said(said) => (**said).clone(),
            Self::Drawn { choices, again } => again(choices),
        }
    }
}

/// A step a run took, and the handles it kept.
pub(crate) struct Taken {
    pub told: Told,
    pub kept: Vec<Kept>,
}

impl Taken {
    pub(crate) fn said(&self) -> Said {
        self.told.said().keeping(&self.kept)
    }

    /// Each of `taken` as a failure shows it.
    pub(crate) fn all(taken: &[Self]) -> Vec<Said> {
        taken.iter().map(Self::said).collect()
    }
}

/// How the run ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Ending {
    /// The invariant of this name didn't hold, at the start or after the last step.
    Broke(String),
    /// The last step panicked, as a failed assertion does.
    Failed,
    /// The last step returned an `Err`.
    Threw,
    /// The run left the spec it follows (decision 34): keyed on `key`, the spec's name, so a new
    /// version of the spec is the same bug, and saying `more` once the failure is shown.
    Spec { key: String, more: Later },
}

/// What a failure says only once it's shown, as working it out may run TLC: shrinking makes many
/// failures, and only the last is shown.
#[derive(Clone)]
pub(crate) struct Later(pub Arc<dyn Fn() -> String + Send + Sync>);

impl Debug for Later {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Later(…)")
    }
}

impl PartialEq for Later {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for Later {}

/// What a stateful test's run did up to its failure: the steps it took, in order, the last of them
/// the one that failed, the state after it when the steps have a text for it (`.show()`), and how
/// it ended. A skipped step isn't here, so the steps replay as listed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Trace {
    pub taken: Vec<Said>,
    pub state: Option<String>,
    pub ending: Ending,
}

impl Trace {
    /// What keys the bug: the invariant that broke, or the spec the run left; none for a step's
    /// own failure.
    pub(crate) fn key(&self) -> Option<&str> {
        match &self.ending {
            Ending::Broke(name) | Ending::Spec { key: name, .. } => Some(name),
            Ending::Failed | Ending::Threw => None,
        }
    }

    /// What the failure says once it's shown, beyond its message.
    pub(crate) fn later(&self) -> Option<String> {
        match &self.ending {
            Ending::Spec { more, .. } => Some((more.0)()),
            _ => None,
        }
    }

    /// The line under a step's own failure, `step 3 failed: withdraw("alice", 1)`, or `threw` for
    /// one that returned an `Err`; none when an invariant broke, whose message says it all.
    pub(crate) fn line(&self) -> Option<String> {
        let how = match self.ending {
            Ending::Broke(_) | Ending::Spec { .. } => return None,
            Ending::Failed => "failed",
            Ending::Threw => "threw",
        };
        Some(format!("step {} {how}: {}", self.taken.len(), self.last()))
    }

    /// The last step taken, as people read it: the one that failed, or after which an invariant
    /// broke.
    fn last(&self) -> String {
        self.taken
            .last()
            .map_or_else(String::new, |said| said.shown.flat())
    }

    /// The steps numbered, a line each, and the state after the last when the steps have a text
    /// for it: what a failure shows under `shrunk steps:`.
    pub(crate) fn text(&self) -> String {
        if self.taken.is_empty() {
            return "(none: it failed at the start)".to_string();
        }
        let mut lines: Vec<String> = self
            .taken
            .iter()
            .enumerate()
            .map(|(index, said)| format!("{}. {}", index + 1, said.shown.flat()))
            .collect();
        if let (Some(state), Some(last)) = (&self.state, lines.last_mut()) {
            last.push_str(&format!("    ← {state}"));
        }
        lines.join("\n")
    }

    /// The steps as the source `.example([…])` takes, `[proptastic::step("deposit", …), …]`; none
    /// when an argument has no source form.
    pub(crate) fn source(&self) -> Option<Form> {
        let steps = self
            .taken
            .iter()
            .map(|said| said.source.clone())
            .collect::<Option<Vec<Form>>>()?;
        Some(Form::call("[", steps, "]"))
    }

    /// What the pin line notes: the `use` its step builder's pins need, when it calls them; else
    /// where typed pins come from, when it names a step by its name. An enum's values pin as
    /// themselves.
    pub(crate) fn note(&self) -> Option<String> {
        note(&self.taken)
    }
}

/// What a pin of `steps` notes: `use crate::bank::banking_step::*` when one calls a step
/// builder's pin functions; else where typed pins come from, when one names a step by its name.
fn note(steps: &[Said]) -> Option<String> {
    if let Some(module) = steps.iter().find_map(|said| said.uses) {
        return Some(format!("use {}::*", used(module, &test_crate())));
    }
    steps
        .iter()
        .any(|said| said.by_name)
        .then(|| TYPED_PINS.to_string())
}

/// `module`, a path from its crate's name, as a `use` reads it in the crate `here`: from `crate`
/// when it's that crate's, `crate::bank::banking_step`, else as it is.
pub(crate) fn used(module: &str, here: &str) -> String {
    match module.split_once("::") {
        Some((name, rest)) if name == here => format!("crate::{rest}"),
        _ if module == here => "crate".to_string(),
        _ => module.to_string(),
    }
}

/// The crate of the test binary running: its file's name without cargo's hash, `bank` of
/// `bank-1a2b3c4d5e6f7a8b`.
fn test_crate() -> String {
    let binary = std::env::current_exe().ok();
    let stem = binary
        .as_deref()
        .and_then(std::path::Path::file_stem)
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default();
    unhashed(&stem).to_string()
}

/// `stem` without the `-` and the hash cargo puts after a test binary's crate's name.
pub(crate) fn unhashed(stem: &str) -> &str {
    match stem.rsplit_once('-') {
        Some((name, hash)) if !hash.is_empty() && hash.chars().all(|c| c.is_ascii_hexdigit()) => {
            name
        }
        _ => stem,
    }
}

/// The message of an invariant that broke after `taken`, or at the start when there are none:
/// `invariant "money is conserved" broke after step 3: withdraw("alice", 1)`.
pub(crate) fn broke(invariant: &str, taken: &[Said]) -> String {
    let name = quoted(invariant);
    match taken.last() {
        None => format!("invariant {name} broke at the start"),
        Some(last) => format!(
            "invariant {name} broke after step {}: {}",
            taken.len(),
            last.shown.flat()
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(shown: &str, source: Option<&str>) -> Said {
        Said {
            shown: Form::text(shown),
            source: source.map(Form::text),
            by_name: true,
            uses: None,
            plain: None,
        }
    }

    fn trace(taken: Vec<Said>, ending: Ending) -> Trace {
        Trace {
            taken,
            state: None,
            ending,
        }
    }

    #[test]
    fn a_step_s_own_failure_is_named_under_it() {
        let taken = vec![said("open()", None), said("withdraw(1)", None)];
        let failed = trace(taken.clone(), Ending::Failed);
        assert_eq!(failed.line().unwrap(), "step 2 failed: withdraw(1)");
        assert_eq!(failed.key(), None);
        let threw = trace(taken.clone(), Ending::Threw);
        assert_eq!(threw.line().unwrap(), "step 2 threw: withdraw(1)");
        assert_eq!(threw.key(), None);
        let broke = trace(taken, Ending::Broke("sums".into()));
        assert_eq!((broke.line(), broke.key()), (None, Some("sums")));
        assert_eq!((broke.later(), failed.later()), (None, None));
        let more = Later(Arc::new(|| "\n  keeps   invariant Within".to_string()));
        let left = trace(
            Vec::new(),
            Ending::Spec {
                key: "spec Counter".into(),
                more: more.clone(),
            },
        );
        assert_eq!((left.line(), left.key()), (None, Some("spec Counter")));
        assert_eq!(left.later().unwrap(), "\n  keeps   invariant Within");
        assert_eq!(more, more.clone());
        assert_ne!(more, Later(Arc::new(String::new)));
        assert_eq!(format!("{more:?}"), "Later(…)");
    }

    #[test]
    fn the_steps_are_numbered_and_the_state_follows_the_last() {
        let taken = vec![said("open()", None), said("withdraw(1)", None)];
        let mut shown = trace(taken, Ending::Failed);
        assert_eq!(shown.text(), "1. open()\n2. withdraw(1)");
        shown.state = Some("Purse { cents: -1 }".into());
        assert_eq!(
            shown.text(),
            "1. open()\n2. withdraw(1)    ← Purse { cents: -1 }"
        );
        let at_the_start = Trace {
            state: Some("Purse { cents: 0 }".into()),
            ..trace(Vec::new(), Ending::Broke("sums".into()))
        };
        assert_eq!(at_the_start.text(), "(none: it failed at the start)");
        assert_eq!(at_the_start.last(), "");
    }

    #[test]
    fn the_pin_is_every_step_s_source_or_none() {
        let taken = vec![
            said("open()", Some("step(\"open\", ())")),
            said("pay(1)", Some("step(\"pay\", 1_i64)")),
        ];
        let pinned = trace(taken, Ending::Failed);
        assert_eq!(
            pinned.source().unwrap().flat(),
            "[step(\"open\", ()), step(\"pay\", 1_i64)]"
        );
        assert_eq!(pinned.note().unwrap(), TYPED_PINS);
        let opaque = trace(vec![said("open()", None)], Ending::Failed);
        assert_eq!(opaque.source(), None);
    }

    #[test]
    fn only_a_pin_that_names_a_step_by_its_name_notes_typed_pins() {
        let typed = Said {
            by_name: false,
            ..said("pay(1)", Some("BankingStep::pay(1_i64)"))
        };
        let alone = trace(vec![typed.clone(), typed.clone()], Ending::Failed);
        assert_eq!(alone.note(), None);
        let mixed = trace(vec![typed, said("open()", None)], Ending::Failed);
        assert_eq!(mixed.note().unwrap(), TYPED_PINS);
        assert_eq!(trace(Vec::new(), Ending::Failed).note(), None);
    }

    #[test]
    fn a_broken_invariant_says_after_which_step_or_at_the_start() {
        let taken = vec![said("open()", None), said("pay(\"a\")", None)];
        assert_eq!(
            broke("no \"debt\"", &taken),
            "invariant \"no \\\"debt\\\"\" broke after step 2: pay(\"a\")"
        );
        assert_eq!(broke("sums", &[]), "invariant \"sums\" broke at the start");
    }

    #[test]
    fn a_step_that_kept_handles_is_shown_making_them() {
        let open = || Said {
            shown: Form::call("open(", Vec::new(), ")"),
            ..said("", None)
        };
        let one = open().keeping(&[crate::handle("account", 1)]);
        assert_eq!(one.shown.flat(), "let account1 = open()");
        let two = open().keeping(&[crate::handle("account", 1), crate::handle("account", 2)]);
        assert_eq!(two.shown.flat(), "open()  // keeps account1, account2");
        assert_eq!(open().keeping(&[]).shown.flat(), "open()");
    }

    #[test]
    fn a_pin_that_calls_a_step_builder_s_functions_notes_their_use() {
        let uses = Said {
            uses: Some("bank::banking_step"),
            plain: None,
            ..said("open()", Some("open()"))
        };
        let module = format!("use {}::*", used("bank::banking_step", &test_crate()));
        let mixed = trace(vec![said("pay(1)", None), uses], Ending::Failed);
        assert_eq!(mixed.note().unwrap(), module);
        assert_eq!(module, "use bank::banking_step::*");
    }

    #[test]
    fn a_module_of_the_test_s_own_crate_is_used_from_crate() {
        assert_eq!(
            used("bank::tests::banking_step", "bank"),
            "crate::tests::banking_step"
        );
        assert_eq!(used("bank::banking_step", "teller"), "bank::banking_step");
        assert_eq!(used("bank", "bank"), "crate");
        assert_eq!(used("banking::x", "bank"), "banking::x");
        assert_eq!(unhashed("bank-1a2b3c4d5e6f7a8b"), "bank");
        assert_eq!(unhashed("my-bank"), "my-bank");
        assert_eq!(unhashed("bank-"), "bank-");
        assert_eq!(unhashed("rust_out"), "rust_out");
        assert_eq!(test_crate(), "proptastic");
    }
}
