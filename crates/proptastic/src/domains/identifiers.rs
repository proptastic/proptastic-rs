//! `luhn_numbers`, `ibans`, `isins` and `isbns`: identifiers with a check (decision 98), each a
//! body drawn by construction and then its check, computed from it, so every value passes its
//! check, as does every value a failure shrinks to. A filter on a check would throw away nine
//! draws in ten.

mod checks;

use crate::attempt::reject;
use crate::{Domain, Source};
use checks::{DIGITS, Identifier, LETTERS};

/// Luhn numbers, as a payment card's: 12 to 19 digits, the last the Luhn check digit of the rest.
/// A counterexample shrinks to `"000000000000"`.
///
/// # Examples
///
/// ```
/// use proptastic::{for_all, luhn_numbers};
///
/// /// The Luhn check: from the right, every second digit doubled, the digits of each added, the
/// /// whole a multiple of 10.
/// fn luhn(digits: &str) -> bool {
///     let mut sum = 0;
///     for (at, each) in digits.chars().rev().enumerate() {
///         let digit = each.to_digit(10).unwrap();
///         let counted = if at % 2 == 1 { digit * 2 } else { digit };
///         sum += counted / 10 + counted % 10;
///     }
///     sum % 10 == 0
/// }
///
/// for_all(luhn_numbers())
///     .id("a_card_number_passes_luhn")
///     .check(|number| assert!(luhn(&number)));
/// ```
pub fn luhn_numbers() -> Identifiers {
    Identifiers::of(Identifier::Luhn)
}

/// IBANs, with no spaces: a country, the two check digits of ISO 13616's mod 97, then the
/// country's account number, its BBAN, in its own format of digits, capital letters or either.
/// The countries are those whose BBAN has no national check digit of its own, so a validator that
/// checks one has nothing to refuse: DE, GB, NL, AT, IE, CH, DK and LU. A counterexample shrinks
/// to the country with the fewest characters to draw, `"NL54AAAA0000000000"`, unless it lowers to
/// German first: shrinking raises a choice only as one before it drops, and the country comes
/// first, so that one stops at `"DE36000000000000000000"`.
///
/// # Examples
///
/// ```
/// use proptastic::{for_all, ibans};
///
/// /// ISO 13616's check: the first four characters moved to the end, each letter as its number,
/// /// A as 10, the whole mod 97 is 1.
/// fn valid(iban: &str) -> bool {
///     let moved = format!("{}{}", &iban[4..], &iban[..4]);
///     let mut remainder = 0;
///     for each in moved.chars() {
///         let number = each.to_digit(36).unwrap();
///         let shift = if number < 10 { 10 } else { 100 };
///         remainder = (remainder * shift + number) % 97;
///     }
///     remainder == 1
/// }
///
/// for_all(ibans()).id("an_iban_passes_its_check").check(|iban| assert!(valid(&iban)));
/// ```
pub fn ibans() -> Identifiers {
    Identifiers::of(Identifier::Iban)
}

/// ISINs: a country (US, GB, DE, FR, JP, CH, or XS, an international one), nine letters or
/// digits, then the Luhn check digit of the whole with each letter as its number, A as 10.
///
/// # Examples
///
/// ```
/// use proptastic::{for_all, isins};
///
/// /// The Luhn check: from the right, every second digit doubled, the digits of each added, the
/// /// whole a multiple of 10.
/// fn luhn(digits: &str) -> bool {
///     let mut sum = 0;
///     for (at, each) in digits.chars().rev().enumerate() {
///         let digit = each.to_digit(10).unwrap();
///         let counted = if at % 2 == 1 { digit * 2 } else { digit };
///         sum += counted / 10 + counted % 10;
///     }
///     sum % 10 == 0
/// }
///
/// for_all(isins())
///     .id("an_isin_passes_luhn_with_its_letters_as_numbers")
///     .check(|isin| {
///         let digits: String = isin.chars().map(|each| each.to_digit(36).unwrap().to_string()).collect();
///         assert!(luhn(&digits));
///     });
/// ```
pub fn isins() -> Identifiers {
    Identifiers::of(Identifier::Isin)
}

/// ISBN-13s, with no hyphens: 978 or 979, nine digits, then the check digit, the digits weighted
/// 1 and 3. A counterexample shrinks to `"9780000000002"`.
///
/// # Examples
///
/// ```
/// use proptastic::{for_all, isbns};
///
/// for_all(isbns())
///     .id("an_isbn_s_weighted_digits_are_a_multiple_of_ten")
///     .check(|isbn| {
///         let digits = isbn.chars().filter_map(|each| each.to_digit(10));
///         let weights = [1, 3].into_iter().cycle();
///         let sum: u32 = digits.zip(weights).map(|(digit, weight)| digit * weight).sum();
///         assert_eq!(sum % 10, 0);
///     });
/// ```
pub fn isbns() -> Identifiers {
    Identifiers::of(Identifier::Isbn)
}

/// Identifiers with a check, as `String`s: made by [`luhn_numbers`], [`ibans`], [`isins`] and
/// [`isbns`], each valid, or each a character off with [`mistyped`](Identifiers::mistyped), so
/// both sides of a validator are drawn.
///
/// # Examples
///
/// ```
/// use proptastic::{for_all, ibans};
///
/// /// ISO 13616's check: the first four characters moved to the end, each letter as its number,
/// /// A as 10, the whole mod 97 is 1.
/// fn valid(iban: &str) -> bool {
///     let moved = format!("{}{}", &iban[4..], &iban[..4]);
///     let mut remainder = 0;
///     for each in moved.chars() {
///         let number = each.to_digit(36).unwrap();
///         let shift = if number < 10 { 10 } else { 100 };
///         remainder = (remainder * shift + number) % 97;
///     }
///     remainder == 1
/// }
///
/// for_all(ibans()).id("ibans_pass").check(|iban| assert!(valid(&iban)));
/// for_all(ibans().mistyped()).id("mistyped_ibans_fail").check(|iban| assert!(!valid(&iban)));
/// ```
#[derive(Debug, Clone, Copy)]
pub struct Identifiers {
    identifier: Identifier,
    mistyped: bool,
}

impl Identifiers {
    fn of(identifier: Identifier) -> Self {
        Self {
            identifier,
            mistyped: false,
        }
    }

    /// Each identifier with one character typed wrong, a digit for another digit or a letter for
    /// another letter, which its check catches: what a validator must refuse. It's drawn valid,
    /// then a place and how far along its alphabet to change it, so it shrinks toward a change at
    /// the first character to the next one.
    ///
    /// # Examples
    ///
    /// ```
    /// use proptastic::{for_all, luhn_numbers};
    ///
    /// /// The Luhn check: from the right, every second digit doubled, the digits of each added, the
    /// /// whole a multiple of 10.
    /// fn luhn(digits: &str) -> bool {
    ///     let mut sum = 0;
    ///     for (at, each) in digits.chars().rev().enumerate() {
    ///         let digit = each.to_digit(10).unwrap();
    ///         let counted = if at % 2 == 1 { digit * 2 } else { digit };
    ///         sum += counted / 10 + counted % 10;
    ///     }
    ///     sum % 10 == 0
    /// }
    ///
    /// for_all(luhn_numbers().mistyped())
    ///     .id("a_mistyped_card_number_fails_luhn")
    ///     .check(|number| assert!(!luhn(&number)));
    /// ```
    pub fn mistyped(self) -> Self {
        Self {
            mistyped: true,
            ..self
        }
    }
}

impl Domain<String> for Identifiers {
    fn draw(&self, source: &mut Source) -> String {
        let identifier = self.identifier;
        let valid = identifier.with_check(&identifier.body(source));
        if !self.mistyped {
            return valid;
        }
        mistype(source, &valid, |typed| identifier.valid(typed))
    }
}

/// `valid` with the character at one place changed to another of its kind that `passes` refuses:
/// each other one in turn from the one drawn, as the check always catches one for a digit, and
/// nearly always the first for a letter.
fn mistype(source: &mut Source, valid: &str, passes: impl Fn(&str) -> bool) -> String {
    let at = source.choice(valid.len() as u64 - 1) as usize;
    let typed = valid.as_bytes()[at];
    let alphabet = if typed.is_ascii_digit() {
        DIGITS
    } else {
        LETTERS
    };
    let from = usize::from(typed - alphabet[0]);
    let step = 1 + source.choice(alphabet.len() as u64 - 2) as usize;
    for tried in 0..alphabet.len() - 1 {
        let other = char::from(alphabet[(from + step + tried) % alphabet.len()]);
        let mistyped = format!("{}{other}{}", &valid[..at], &valid[at + 1..]);
        if !passes(&mistyped) {
            return mistyped;
        }
    }
    reject("`.mistyped()`")
}

#[cfg(test)]
mod tests;
