//! The settings a property refuses when their value isn't one they take, as the contract's
//! `settings` says what each takes: `doctor` says so before a run does. A setting that takes any
//! value, or reads what it doesn't know as off, isn't here.

use proptastic_files::token::Token;

use crate::Environment;
use crate::line;

/// What a wrong value stops: every property, or only what reads the setting.
const EVERY: &str = "every property fails";
const READS: &str = "a property that reads it fails";

/// The most a certainty is: a surer claim is a smaller chance.
const CERTAINTY_AT_MOST: f64 = 0.05;

/// A setting, and what its value must be.
struct Taken {
    variable: &'static str,
    takes: fn(&str) -> bool,
    /// What a wrong value isn't: `a whole number`.
    isnt: &'static str,
    /// What a wrong value does.
    so: &'static str,
    /// A value it takes.
    example: &'static str,
}

const TAKEN: &[Taken] = &[
    Taken {
        variable: "PROPTASTIC_SEED",
        takes: seed,
        isnt: "0x and up to 16 hex digits",
        so: EVERY,
        example: "0x5eed",
    },
    whole("PROPTASTIC_TRIES", EVERY, "1000"),
    whole("PROPTASTIC_REDRAWS", READS, "20"),
    Taken {
        variable: "PROPTASTIC_PROFILE",
        takes: |value| one(value, &["local", "pr", "nightly"]),
        isnt: "local, pr or nightly",
        so: EVERY,
        example: "local",
    },
    Taken {
        variable: "PROPTASTIC_BUDGET",
        takes: |value| proptastic_files::duration::read(value).is_some(),
        isnt: "a duration such as 500ms or 2s",
        so: EVERY,
        example: "2s",
    },
    Taken {
        variable: "PROPTASTIC_CERTAINTY",
        takes: certainty,
        isnt: "a chance above 0 and at most 0.05",
        so: READS,
        example: "1e-9",
    },
    Taken {
        variable: "PROPTASTIC_INCOMPLETE",
        takes: |value| one(value, &["report", "fail"]),
        isnt: "report or fail",
        so: READS,
        example: "report",
    },
    Taken {
        variable: "PROPTASTIC_REPLAY",
        takes: token,
        isnt: "a whole replay token",
        so: EVERY,
        example: "false",
    },
    whole("PROPTASTIC_FUZZ_KEEP", "fuzz stops", "1000"),
    Taken {
        variable: "PROPTASTIC_MODEL_UNAVAILABLE_SKIP",
        takes: |value| one(value, &["on", "off"]),
        isnt: "on or off",
        so: READS,
        example: "on",
    },
    Taken {
        variable: "PROPTASTIC_COLOR",
        takes: |value| one(value, &["auto", "always", "never"]),
        isnt: "auto, always or never",
        so: READS,
        example: "auto",
    },
    Taken {
        variable: "PROPTASTIC_NUMBERS",
        takes: |value| one(value, &["named", "decimal"]),
        isnt: "named or decimal",
        so: EVERY,
        example: "named",
    },
];

const fn whole(variable: &'static str, so: &'static str, example: &'static str) -> Taken {
    Taken {
        variable,
        takes: |value| number(value).is_some(),
        isnt: "a whole number",
        so,
        example,
    }
}

/// A setting whose value it doesn't take.
pub(super) struct Wrong {
    taken: &'static Taken,
    value: String,
}

impl Wrong {
    pub(super) fn said(&self) -> String {
        format!(
            "{} is {}, which isn't {}",
            self.taken.variable, self.value, self.taken.isnt
        )
    }

    /// What it does to the properties.
    pub(super) fn so(&self) -> &'static str {
        self.taken.so
    }

    /// The command that sets it to a value it takes.
    pub(super) fn fix(&self) -> String {
        format!("export {}={}", self.taken.variable, self.taken.example)
    }
}

/// The settings of `environment` whose values they don't take. A blank one counts as not set.
pub(super) fn wrong(environment: &Environment) -> Vec<Wrong> {
    TAKEN
        .iter()
        .filter_map(|taken| {
            let value = environment.get(taken.variable)?.trim();
            (!value.is_empty() && !(taken.takes)(value)).then(|| Wrong {
                taken,
                value: value.to_string(),
            })
        })
        .collect()
}

/// `value` as a whole number of at most nine digits, as the library reads one.
pub(super) fn number(value: &str) -> Option<u64> {
    let digits = value.len() <= 9 && value.bytes().all(|byte| byte.is_ascii_digit());
    value.parse().ok().filter(|_| digits)
}

fn one(value: &str, values: &[&str]) -> bool {
    values.iter().any(|each| each.eq_ignore_ascii_case(value))
}

fn seed(value: &str) -> bool {
    line::is_seed(&value.replacen("0X", "0x", 1))
}

fn certainty(value: &str) -> bool {
    value
        .parse::<f64>()
        .is_ok_and(|chance| chance > 0.0 && chance <= CERTAINTY_AT_MOST)
}

/// Only what looks like a token is read as one: anything else leaves replay on or off.
fn token(value: &str) -> bool {
    !Token::looks_like(value) || Token::parse(value).is_some()
}
