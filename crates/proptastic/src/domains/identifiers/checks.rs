//! The four identifiers and their checks: how each draws its body, the check it computes from
//! that body, and whether a value passes it.

use crate::Source;

/// The IBAN countries, as their code then each part of the account number, its BBAN: how many
/// characters, then their kind, `n` digits, `a` capital letters, `c` either. Only countries whose
/// BBAN has no national check digit, so a validator that checks one has nothing to refuse.
pub(crate) const IBAN_COUNTRIES: [&str; 8] = [
    "DE 8n10n",
    "GB 4a6n8n",
    "NL 4a10n",
    "AT 5n11n",
    "IE 4a6n8n",
    "CH 5n12c",
    "DK 4n9n1n",
    "LU 3n13c",
];

/// The ISIN countries: those with the most securities, and XS, an international one.
pub(crate) const ISIN_COUNTRIES: [&str; 7] = ["US", "GB", "DE", "FR", "JP", "CH", "XS"];

/// A Luhn number's lengths, a payment card's, its check digit included.
const SHORTEST_LUHN: u64 = 12;
const LONGEST_LUHN: u64 = 19;

pub(crate) const DIGITS: &[u8] = b"0123456789";
pub(crate) const LETTERS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const ALPHANUMERICS: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ";

/// A digit's worth in a Luhn sum where it's doubled: twice it, its two digits added.
const DOUBLED: [u32; 10] = [0, 2, 4, 6, 8, 1, 3, 5, 7, 9];

/// An identifier with a check (decision 98): a body drawn by construction, then its check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Identifier {
    /// 12 to 19 digits, as a payment card's: digits, then the Luhn check digit.
    Luhn,
    /// A country, two check digits by ISO 13616's mod 97, then the country's BBAN.
    Iban,
    /// A country, nine letters or digits, then the Luhn digit of the whole, A as 10.
    Isin,
    /// An ISBN-13: 978 or 979, nine digits, then the check digit, digits weighted 1 and 3.
    Isbn,
}

impl Identifier {
    /// A body drawn from `source`: everything but the check, as Java's edition draws it.
    pub(crate) fn body(self, source: &mut Source) -> String {
        match self {
            Self::Luhn => {
                let length = SHORTEST_LUHN + source.choice(LONGEST_LUHN - SHORTEST_LUHN);
                drawn(source, length - 1, DIGITS)
            }
            Self::Iban => iban_body(source),
            Self::Isin => {
                let country = ISIN_COUNTRIES[picked(source, ISIN_COUNTRIES.len())];
                country.to_string() + &drawn(source, 9, ALPHANUMERICS)
            }
            Self::Isbn => {
                let prefix = if source.choice(1) == 0 { "978" } else { "979" };
                prefix.to_string() + &drawn(source, 9, DIGITS)
            }
        }
    }

    /// `body` with its check where the format puts it.
    pub(crate) fn with_check(self, body: &str) -> String {
        match self {
            Self::Luhn => format!("{body}{}", luhn(body)),
            Self::Iban => {
                let (country, bban) = body.split_at(2);
                let remainder = mod97(&format!("{bban}{country}00"));
                format!("{country}{:02}{bban}", 98 - remainder)
            }
            Self::Isin => format!("{body}{}", luhn(&as_digits(body))),
            Self::Isbn => format!("{body}{}", isbn_check(body)),
        }
    }

    /// Whether `value` passes its check: it is its own body with the check that body makes.
    pub(crate) fn valid(self, value: &str) -> bool {
        let body = match self {
            Self::Iban => format!("{}{}", &value[..2], &value[4..]),
            _ => value[..value.len() - 1].to_string(),
        };
        self.with_check(&body) == value
    }
}

/// A country from `IBAN_COUNTRIES`, then each part of its BBAN in that part's alphabet.
fn iban_body(source: &mut Source) -> String {
    let country = IBAN_COUNTRIES[picked(source, IBAN_COUNTRIES.len())];
    let mut body = country[..2].to_string();
    let mut count = 0;
    for kind in country[3..].bytes() {
        let alphabet = match kind {
            b'n' => DIGITS,
            b'a' => LETTERS,
            b'c' => ALPHANUMERICS,
            digit => {
                count = count * 10 + u64::from(digit - b'0');
                continue;
            }
        };
        body += &drawn(source, count, alphabet);
        count = 0;
    }
    body
}

/// One of `count` things, by its place: the first the simplest.
fn picked(source: &mut Source, count: usize) -> usize {
    source.choice(count as u64 - 1) as usize
}

/// `count` characters of `alphabet`, each its first as a counterexample shrinks.
fn drawn(source: &mut Source, count: u64, alphabet: &[u8]) -> String {
    (0..count)
        .map(|_| char::from(alphabet[picked(source, alphabet.len())]))
        .collect()
}

/// The Luhn check digit of `payload`'s digits: from the right, every other one doubled, the first
/// of them the last digit's.
fn luhn(payload: &str) -> u32 {
    let sum: u32 = payload
        .bytes()
        .rev()
        .enumerate()
        .map(|(place, digit)| {
            let digit = u32::from(digit - b'0');
            if place % 2 == 0 {
                DOUBLED[digit as usize]
            } else {
                digit
            }
        })
        .sum();
    (10 - sum % 10) % 10
}

/// The ISBN-13 check digit of `body`'s twelve digits, weighted 1 and 3 from the left.
fn isbn_check(body: &str) -> u32 {
    let sum: u32 = body
        .bytes()
        .enumerate()
        .map(|(place, digit)| u32::from(digit - b'0') * if place % 2 == 0 { 1 } else { 3 })
        .sum();
    (10 - sum % 10) % 10
}

/// `text` with each letter as its number, A as 10 to Z as 35.
fn as_digits(text: &str) -> String {
    text.bytes()
        .map(|each| match each {
            b'0'..=b'9' => char::from(each).to_string(),
            letter => (letter - b'A' + 10).to_string(),
        })
        .collect()
}

/// `text`, its letters as their numbers, mod 97.
fn mod97(text: &str) -> u32 {
    as_digits(text).bytes().fold(0, |remainder, digit| {
        (remainder * 10 + u32::from(digit - b'0')) % 97
    })
}
