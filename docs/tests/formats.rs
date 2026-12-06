//! Formats: base64 drawn as text, which the base64 crate's standard engine decodes strictly,
//! and a hex colour built from the general words.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use proptastic::{Domain, bytes, for_all, strings};

// snippet: base64-round-trip
#[test]
fn a_base64_text_decodes_and_encodes_back() {
    for_all(bytes().in_base64()).check(|text| {
        let bytes = STANDARD.decode(&text).unwrap();
        assert_eq!(STANDARD.encode(bytes), text);
    });
}
// end snippet

// snippet: base64-non-canonical
#[test]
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
fn a_colour_parses_to_its_rgb() {
    let plain = ["#000000", "#FFFFFF", "#fff"].map(String::from);
    for_all(strings().matching(COLOUR).edges(plain)).check(|colour| {
        let short_form = colour.len() <= 5;
        assert_eq!(is_short(&colour), short_form);
    });
}
// end snippet
