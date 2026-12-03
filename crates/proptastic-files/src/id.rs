//! A counterexample's id, `c` for counterexample and 8 hex digits (the contract's decision 52):
//! the first 8 of the SHA-256 of the property's id, a newline, and its choices as the
//! counterexample file writes them. The library writes it into the counterexample file, as
//! `id=`, and into the `property-failed` event; `example ID` names it, and a pin's `.via` carries
//! it.
//!
//! **The id written is the one to trust.** A property renamed since the counterexample was saved
//! has another id now, and its counterexample would hash to another; so the CLI reads the `id=` a
//! file holds, and never works it out again from the property as the manifest names it today.
//! [`compute`] is for a file that holds no id, and for checking the library's.
//!
//! The rule is the contract's, but what feeds it isn't pinned yet: the choices' text is the
//! library's (`TypedChoices.text()` in Java), and the contract gives no golden ids. Both are being
//! weighed. Until then [`compute`] takes the choices' text exactly as the file wrote it, so it
//! hashes what the library hashed rather than a text written again here, and [`hashed`] is the one
//! place that says what's hashed.

use sha2::{Digest, Sha256};

/// Whether `word` is a counterexample's id: `c` and eight lower-case hex digits.
pub fn is_counterexample_id(word: &str) -> bool {
    word.strip_prefix('c').is_some_and(|hex| {
        hex.len() == 8 && hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    })
}

/// The id of the counterexample with `choices`, its text as the counterexample file writes it,
/// for the property whose exact id, as the manifest has it, is `property`.
pub fn compute(property: &str, choices: &str) -> String {
    let digest = Sha256::digest(hashed(property, choices).as_bytes());
    let hex: String = digest
        .iter()
        .take(4)
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!("c{hex}")
}

/// What decision 52 hashes: the property's id, a newline, and the choices' text.
pub fn hashed(property: &str, choices: &str) -> String {
    format!("{property}\n{choices}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_id_is_a_c_and_eight_lower_case_hex_digits() {
        assert!(is_counterexample_id("c4f1a2b9e"));
        assert!(!is_counterexample_id("c4F1A2B9E"));
        assert!(!is_counterexample_id("m4f1a2b9e"));
        assert!(!is_counterexample_id("c4f1a2b9"));
        assert!(!is_counterexample_id("c4f1a2b9e0"));
        assert!(!is_counterexample_id(""));
    }

    #[test]
    fn the_id_hashes_the_property_a_newline_and_the_choices() {
        // As the Java library worked it out for a counterexample it saved: tests/java.rs checks
        // the file it wrote.
        assert_eq!(
            compute(
                "com.example.SortProperties#smallNumbersOnly()",
                "199/4294967295"
            ),
            "cd0f159a6"
        );
        assert_eq!(hashed("A#b()", "1/1"), "A#b()\n1/1");
        assert!(is_counterexample_id(&compute("", "")));
    }
}
