//! The health checks page: a property whose check gives another outcome from the same choices,
//! which `nondeterministic` warns of, and one whose drawing is slow, which `slow` warns of.

mod support;

use std::hash::{BuildHasher, DefaultHasher, Hash, Hasher, RandomState};

use docs::patterns::orders;
use proptastic::{Domain, at_most, for_all, strings};
use support::Passing;

#[ignore = "the page shows what it warns of, run by its test"]
// snippet: nondeterministic
#[test]
#[proptastic::property]
fn an_order_is_priced_below_its_total() {
    for_all((strings().of_length(12), 10..=10_000_u32)).check(|(order, total)| {
        assert!(orders::priced(&order, total) < total);
    });
}
// end snippet

#[ignore = "the page shows what it warns of, run by its test"]
// snippet: health-slow
#[test]
#[proptastic::property]
fn a_credential_matches_its_password() {
    let passwords = strings().of_length(at_most(20));
    for_all(passwords.map(|password| Credential::of(&password)))
        .check(|stored| assert!(stored.matches(&stored.password)));
}
// end snippet

// snippet: health-slow-fixed
#[test]
#[proptastic::property]
fn a_password_matches_its_credential() {
    for_all(strings().of_length(at_most(20))).check(|password| {
        let stored = Credential::of(&password);
        assert!(stored.matches(&password));
    });
}
// end snippet

/// Enough rounds that drawing 100 credentials takes about 2 s on an M2, in a debug build, so over
/// 1 s on fast CI too.
const ROUNDS: u32 = 160_000;

/// A password as a login keeps it: salted, then stretched over many rounds of hashing, so that
/// each guess costs an attacker time, and so each draw too. std has no password hash, so this
/// stretches with `DefaultHasher`: a stand-in for the page, never a way to keep real passwords.
/// It keeps the password only so the page's first property can check against it.
#[derive(Debug, Clone, proptastic::SourceForm)]
struct Credential {
    password: String,
    salt: u64,
    hash: u64,
}

impl Credential {
    fn of(password: &str) -> Self {
        let salt = RandomState::new().hash_one(password);
        Self {
            password: password.to_string(),
            salt,
            hash: stretched(password, salt),
        }
    }

    fn matches(&self, attempt: &str) -> bool {
        stretched(attempt, self.salt) == self.hash
    }
}

/// `password` and `salt` hashed, then the hash and the password hashed again, `ROUNDS` times.
fn stretched(password: &str, salt: u64) -> u64 {
    let mut hash = salt;
    for _ in 0..ROUNDS {
        let mut hasher = DefaultHasher::new();
        (hash, password).hash(&mut hasher);
        hash = hasher.finish();
    }
    hash
}

#[test]
fn the_warnings_are_the_pages() {
    support::warns(
        "health-checks",
        &[
            Passing {
                name: "nondeterministic",
                test: "an_order_is_priced_below_its_total",
                seed: "0x5eed",
                under: &[],
            },
            Passing {
                name: "slow",
                test: "a_credential_matches_its_password",
                seed: "0x5eed",
                under: &[],
            },
        ],
    );
}
