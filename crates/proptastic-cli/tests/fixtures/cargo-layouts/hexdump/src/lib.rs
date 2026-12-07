//! A byte in hex, for the binary beside it.

/// `byte` as two hex digits.
pub fn hex(byte: u8) -> String {
    format!("{byte:02x}")
}

#[cfg(test)]
mod tests {
    use proptastic::{for_all, integers};

    #[test]
    fn a_byte_is_two_hex_digits() {
        for_all(integers::<u8>()).check(|byte| assert_eq!(super::hex(byte).len(), 2));
    }
}
