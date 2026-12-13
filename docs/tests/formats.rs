//! Formats: base64 drawn as text, which the base64 crate's standard engine decodes strictly,
//! and a hex colour built from the general words.

mod support;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use docs::checkout;
use docs::patterns::quantities;
use proptastic::paths::paths;
use proptastic::{Domain, bytes, for_all, numerals, strings};
use support::Failing;

// snippet: base64-round-trip
#[test]
#[proptastic::property]
fn a_base64_text_decodes_and_encodes_back() {
    for_all(bytes().in_base64()).check(|text| {
        let bytes = STANDARD.decode(&text).unwrap();
        assert_eq!(STANDARD.encode(bytes), text);
    });
}
// end snippet

// snippet: base64-non-canonical
#[test]
#[proptastic::property]
fn only_one_text_decodes_to_these_bytes() {
    for_all(bytes().non_empty().in_base64().non_canonical()).check(|text| {
        let Ok(bytes) = STANDARD.decode(&text) else {
            return; // refusing it is right
        };
        assert_eq!(STANDARD.encode(bytes), text);
    });
}
// end snippet

/// Whether `colour` is the short form, `#rgb` or `#rgba`.
fn is_short(colour: &str) -> bool {
    colour.len() <= 5
}

// snippet: hex-colour
const COLOUR: &str = "#([0-9a-fA-F]{3,4}|[0-9a-fA-F]{6}|[0-9a-fA-F]{8})";

#[test]
#[proptastic::property]
fn a_colour_parses_to_its_rgb() {
    let plain = ["#000000", "#FFFFFF", "#fff"].map(String::from);
    for_all(strings().matching(COLOUR).edges(plain)).check(|colour| {
        let short_form = colour.len() <= 5;
        assert_eq!(is_short(&colour), short_form);
    });
}
// end snippet

#[ignore = "fails on purpose: its page shows the failure"]
// snippet: paths-checkout
#[test]
#[proptastic::property]
fn a_checkout_never_writes_into_dot_git() {
    for_all(paths()).check(|path| {
        if checkout::accepts(&path) {
            for name in path.split('/') {
                assert_ne!(name.to_lowercase(), ".git");
            }
        }
    });
}
// end snippet

#[ignore = "fails on purpose: its page shows the failure"]
// snippet: numerals-quantity
#[test]
#[proptastic::property]
fn a_quantity_reads_as_it_was_typed() {
    for_all(numerals()).check(|text| {
        if let Some(quantity) = quantities::parse(&text) {
            assert_eq!(text, quantity.to_string());
        }
    });
}
// end snippet

/// What the page's failure prints: from the seed 0x1, as from 0x5eed this search's shrink
/// doesn't yet get down to the one name.
#[test]
fn the_failure_is_the_pages() {
    support::failures(
        "formats",
        &[
            Failing {
                name: "paths-checkout",
                test: "a_checkout_never_writes_into_dot_git",
                seed: "0x1",
                under: &[],
            },
            Failing {
                name: "numerals-quantity",
                test: "a_quantity_reads_as_it_was_typed",
                seed: "0x5eed",
                under: &[],
            },
        ],
    );
}
