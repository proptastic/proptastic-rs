//! How sure a pass is, worked from the numbers its event holds (decision 41): the `how sure:` line
//! and its long form, word for word as the Java library prints them under `PROPTASTIC_EXPLAIN`, so
//! `explain` and a run's own output say the same thing.
//!
//! With no failure in `n` independent random draws, the share of inputs drawn the same way that
//! fail is below `1 - 0.05^(1/n)` at 95% confidence, about `3/n`, the rule of three. It's a bound
//! on the domains' distribution only, so the line says "drawn this way".

use crate::summary::thousands;

/// The confidence the bound is stated at, as a percentage.
const CONFIDENCE: u32 = 95;

/// The fewest draws from which 3/n is within a tenth of the exact bound.
const RULE_OF_THREE_FROM: u64 = 20;

/// The widest a line of the long form is.
const WIDTH: usize = 80;

/// What a pass counted, by its name in an event's `howSure`: a property's tries, a stateful
/// test's runs, or runs on threads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    Tries,
    Runs,
    ThreadedRuns,
}

impl Unit {
    /// The unit an event's `howSure.unit` names, `None` for one this proptastic doesn't know.
    pub fn named(unit: &str) -> Option<Unit> {
        match unit {
            "tries" => Some(Unit::Tries),
            "runs" => Some(Unit::Runs),
            "threadedRuns" => Some(Unit::ThreadedRuns),
            _ => None,
        }
    }

    fn one(self) -> &'static str {
        match self {
            Unit::Tries => "try",
            Unit::Runs | Unit::ThreadedRuns => "run",
        }
    }

    fn many(self) -> &'static str {
        match self {
            Unit::Tries => "tries",
            Unit::Runs | Unit::ThreadedRuns => "runs",
        }
    }

    fn drawn(self) -> &'static str {
        match self {
            Unit::Tries => "inputs",
            Unit::Runs | Unit::ThreadedRuns => "runs",
        }
    }

    fn counted(self, passed: u64) -> String {
        let noun = if passed == 1 { self.one() } else { self.many() };
        format!("{} {noun}", thousands(passed))
    }
}

/// How an edition cases the words the long form's advice names: `.edges(…)` in Java, Rust and
/// Swift, `.Edges(…)` in C#, as each language cases a method.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Casing {
    Camel,
    Pascal,
}

impl Casing {
    /// The casing the edition `edition`, as a manifest names it, spells its words in.
    pub fn of(edition: &str) -> Casing {
        if edition == "csharp" {
            Casing::Pascal
        } else {
            Casing::Camel
        }
    }

    /// The advice to add a value the domains don't draw, its words cased as the edition's.
    fn edges(self) -> &'static str {
        match self {
            Casing::Camel => INPUT_EDGES,
            Casing::Pascal => INPUT_EDGES_PASCAL,
        }
    }
}

/// The `how sure:` line's words after its label: `0 of 100 tries failed, so under 3% of inputs
/// drawn this way fail it (95% confidence)`.
pub fn said(passed: u64, unit: Unit) -> String {
    format!(
        "0 of {} failed, so under {}% of {} drawn this way fail it ({CONFIDENCE}% confidence)",
        unit.counted(passed),
        percent(bound(passed)),
        unit.drawn()
    )
}

/// The long form, a fact a line or more, each four spaces in and wrapped at 80 columns: what was
/// counted, how the bound is worked out, what "drawn this way" covers and doesn't, and why
/// shrinking has no part in it. Its advice names the edition's words, cased as `casing`.
pub fn explained(passed: u64, unit: Unit, casing: Casing) -> Vec<String> {
    let each = match unit {
        Unit::Tries => "",
        Unit::Runs => " each a whole sequence of steps,",
        Unit::ThreadedRuns => " each a sequence of steps for every thread,",
    };
    let mut lines = fact(
        &format!("the {}", unit.many()),
        &format!(
            "{}, drawn at random,{each} and none failed. Examples and corpus entries were \
             chosen, not drawn, so they aren't counted.",
            thousands(passed)
        ),
    );
    if unit == Unit::ThreadedRuns {
        lines.extend(fact(
            "the schedules",
            "every schedule the first line names was run, in a fixed order, not drawn: that part \
             is a search, not a sample, so it needs no bound. The bound is over the runs.",
        ));
    }
    lines.extend(the_bound(passed, unit));
    let inputs = unit == Unit::Tries;
    lines.extend(fact(
        "drawn this way",
        if inputs { DRAWN_INPUTS } else { DRAWN_STEPS },
    ));
    lines.extend(fact(
        "edge cases",
        if inputs { casing.edges() } else { STEP_EDGES },
    ));
    lines.extend(fact(
        "shrinking",
        "only runs after a failure, so it has no part in a pass.",
    ));
    lines
}

/// The bound, worked out: the exact share, and the rule of three it's close to.
fn the_bound(passed: u64, unit: Unit) -> Vec<String> {
    let exact = exact(bound(passed));
    let all = if passed == 1 {
        format!("the one {}", unit.one())
    } else {
        format!("all {}", unit.counted(passed))
    };
    // A non-breaking space keeps the formula on one line.
    let formula = format!("1\u{a0}-\u{a0}0.05^(1/{passed})");
    let rule = if passed < RULE_OF_THREE_FROM {
        String::new()
    } else {
        format!(", about 3/{passed}: the rule of three")
    };
    fact(
        "the bound",
        &format!(
            "if {exact}% of {} drawn this way failed, {all} would pass only 5% of the time, and \
             less often if more failed. So, at {CONFIDENCE}% confidence, under {exact}% fail, \
             shown rounded up as {}%. That's {formula}{rule}.",
            unit.drawn(),
            percent(bound(passed))
        ),
    )
}

const DRAWN_INPUTS: &str = "from this property's domains, which draw small values and each \
     domain's edges most often. The bound says nothing of inputs they never draw, nor of how \
     often real use meets any input.";

const INPUT_EDGES: &str = "a value outside the domains, or one they seldom draw, may never have \
     been tried: widen them, or add it with .edges(…) or .example(…).";

const INPUT_EDGES_PASCAL: &str = "a value outside the domains, or one they seldom draw, may never \
     have been tried: widen them, or add it with .Edges(…) or .Example(…).";

const DRAWN_STEPS: &str = "steps and their arguments as this property draws them. The bound says \
     nothing of sequences it never draws, nor of how often real use takes any.";

const STEP_EDGES: &str = "a step or an argument the steps never draw was never tried: the counts \
     on the first line say which came up.";

/// `key: text`, wrapped at 80 columns, each line after the first indented under the key, as the
/// library wraps it: a word goes to the next line when it and the space before it don't fit.
fn fact(key: &str, text: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = format!("    {key}:");
    for word in text.split(' ') {
        if line.chars().count() + 1 + word.chars().count() > WIDTH {
            lines.push(std::mem::replace(&mut line, "     ".to_string()));
        }
        line.push(' ');
        line.push_str(&word.replace('\u{a0}', " "));
    }
    lines.push(line);
    lines
}

/// The upper bound on the failing share, after `passed` draws with no failure.
pub fn bound(passed: u64) -> f64 {
    let confidence = f64::from(CONFIDENCE) / 100.0;
    #[expect(
        clippy::cast_precision_loss,
        reason = "a count of draws is far below 2^52, where a double holds it exactly"
    )]
    let draws = passed as f64;
    1.0 - (1.0 - confidence).powf(1.0 / draws)
}

/// A share as a percentage, rounded up to two figures so "under" stays true: 0.0295 is 3.
pub fn percent(share: f64) -> String {
    figures(share * 100.0, 2, Rounding::Up)
}

/// A share as a percentage to three figures, as the long form works it out: 0.029513 is 2.95.
pub fn exact(share: f64) -> String {
    figures(share * 100.0, 3, Rounding::HalfUp)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Rounding {
    Up,
    HalfUp,
}

/// `value` to `figures` significant figures, from its exact decimal expansion, as Java's
/// `BigDecimal` of a double rounds it, without trailing zeros: `2.9513…` to two figures up is `3`.
fn figures(value: f64, figures: usize, rounding: Rounding) -> String {
    if !(value.is_finite() && value > 0.0) {
        return "0".to_string();
    }
    // Every double's binary fraction ends within 1,074 places; far fewer for a percentage.
    let expanded = format!("{value:.1100}");
    let (whole, fraction) = expanded.split_once('.').unwrap_or((&expanded, ""));
    let digits: Vec<u8> = whole
        .bytes()
        .chain(fraction.bytes())
        .map(|b| b - b'0')
        .collect();
    let point = whole.len();
    let Some(first) = digits.iter().position(|digit| *digit != 0) else {
        return "0".to_string();
    };
    let end = first + figures;
    let mut kept: Vec<u8> = digits[..end.min(digits.len())].to_vec();
    kept.resize(end, 0);
    let rest = digits.get(end..).unwrap_or(&[]);
    let carry = match rounding {
        Rounding::Up => rest.iter().any(|digit| *digit != 0),
        Rounding::HalfUp => rest.first().is_some_and(|digit| *digit >= 5),
    };
    let mut point = point;
    if carry && increment(&mut kept) {
        kept.insert(0, 1);
        point += 1;
    }
    written(&kept, point)
}

/// Adds one at the last digit, carrying; true when it carries out of the first.
fn increment(digits: &mut [u8]) -> bool {
    for digit in digits.iter_mut().rev() {
        if *digit == 9 {
            *digit = 0;
        } else {
            *digit += 1;
            return false;
        }
    }
    true
}

/// `digits` with the point after the `point`th, as plain text without trailing zeros after it.
fn written(digits: &[u8], point: usize) -> String {
    let text: String = digits
        .iter()
        .map(|digit| char::from(b'0' + digit))
        .collect();
    let (whole, fraction) = if point >= text.len() {
        (
            format!("{text}{}", "0".repeat(point - text.len())),
            String::new(),
        )
    } else {
        (text[..point].to_string(), text[point..].to_string())
    };
    let whole = whole.trim_start_matches('0');
    let whole = if whole.is_empty() { "0" } else { whole };
    let fraction = fraction.trim_end_matches('0');
    if fraction.is_empty() {
        whole.to_string()
    } else {
        format!("{whole}.{fraction}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bound_is_rounded_as_the_library_rounds_it() {
        assert_eq!(percent(bound(100)), "3");
        assert_eq!(exact(bound(100)), "2.95");
        assert_eq!(percent(bound(1_000)), "0.3");
        assert_eq!(exact(bound(1_000)), "0.299");
        assert_eq!(percent(bound(10)), "26");
        assert_eq!(exact(bound(10)), "25.9");
        assert_eq!(figures(99.95, 3, Rounding::HalfUp), "100");
        assert_eq!(figures(0.0, 2, Rounding::Up), "0");
    }

    #[test]
    fn the_line_says_what_was_counted() {
        assert_eq!(
            said(100, Unit::Tries),
            "0 of 100 tries failed, so under 3% of inputs drawn this way fail it (95% confidence)"
        );
        assert_eq!(
            said(1, Unit::Runs),
            "0 of 1 run failed, so under 95% of runs drawn this way fail it (95% confidence)"
        );
        assert_eq!(Unit::named("threadedRuns"), Some(Unit::ThreadedRuns));
        assert_eq!(Unit::named("guesses"), None);
    }

    /// The long form for 1,000 tries, as the Java library printed it under `PROPTASTIC_EXPLAIN=1`
    /// in the guide "How sure is a pass?".
    #[test]
    fn the_long_form_is_the_librarys_word_for_word() {
        let expected = "    the tries: 1,000, drawn at random, and none failed. Examples and corpus
      entries were chosen, not drawn, so they aren't counted.
    the bound: if 0.299% of inputs drawn this way failed, all 1,000 tries would
      pass only 5% of the time, and less often if more failed. So, at 95%
      confidence, under 0.299% fail, shown rounded up as 0.3%. That's
      1 - 0.05^(1/1000), about 3/1000: the rule of three.
    drawn this way: from this property's domains, which draw small values and
      each domain's edges most often. The bound says nothing of inputs they
      never draw, nor of how often real use meets any input.
    edge cases: a value outside the domains, or one they seldom draw, may never
      have been tried: widen them, or add it with .edges(…) or .example(…).
    shrinking: only runs after a failure, so it has no part in a pass.";
        assert_eq!(
            explained(1_000, Unit::Tries, Casing::Camel).join("\n"),
            expected
        );
    }

    /// C# cases a method as Pascal does, so its advice names `.Edges(…)` and `.Example(…)`.
    #[test]
    fn the_advice_is_cased_as_the_edition_cases_it() {
        let csharp = explained(1_000, Unit::Tries, Casing::of("csharp")).join("\n");
        assert!(
            csharp.ends_with(
                "      have been tried: widen them, or add it with .Edges(…) or .Example(…).
    shrinking: only runs after a failure, so it has no part in a pass."
            ),
            "{csharp}"
        );
        for edition in ["java", "rust", "swift"] {
            assert_eq!(Casing::of(edition), Casing::Camel, "{edition}");
        }
    }

    #[test]
    fn runs_on_threads_say_the_schedules_were_searched() {
        let lines = explained(5, Unit::ThreadedRuns, Casing::Camel).join("\n");
        assert!(lines.starts_with("    the runs: 5, drawn at random, each a sequence of steps"));
        assert!(lines.contains("    the schedules: every schedule"));
        assert!(lines.contains("all 5 runs would pass"));
        assert!(!lines.contains("rule of three"));
        assert!(lines.contains("drawn this way: steps and their arguments"));
        let one = explained(1, Unit::Runs, Casing::Pascal).join("\n");
        assert!(one.contains("the one run would pass"), "{one}");
    }
}
