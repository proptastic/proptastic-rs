//! The fuzzing page's header reader (docs/src/header.rs), with a bug only one shape of input
//! reaches: a header that says it has no blocks divides by zero. Its magic bytes are checked three
//! ways, each a search of its own.

/// The bytes every file starts with.
const MAGIC: [u8; 4] = [0xCA, 0xFE, 0xBA, 0xBE];

/// Each block's size in the header `bytes` start with, or none when they don't: the magic
/// checked a byte at a time in a loop.
pub fn block_size(bytes: &[u8]) -> Option<u32> {
    if bytes.len() < 6 {
        return None;
    }
    for (at, magic) in MAGIC.iter().enumerate() {
        if bytes[at] != *magic {
            return None;
        }
    }
    Some(u32::from(bytes[5]) / u32::from(bytes[4]))
}

/// The magic compared byte by byte as `i8`s, signed, where 0xCA is -54.
pub fn block_size_signed(bytes: &[u8]) -> Option<u8> {
    if bytes.len() < 6 {
        return None;
    }
    let byte = |at: usize| i8::from_ne_bytes([bytes[at]]);
    if byte(0) != -54 || byte(1) != -2 || byte(2) != -70 || byte(3) != -66 {
        return None;
    }
    Some(bytes[5] / bytes[4])
}

/// The magic read as one `u32`, and compared at once.
pub fn block_size_whole(bytes: &[u8]) -> Option<u8> {
    if bytes.len() < 6 {
        return None;
    }
    let magic = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    if magic != 0xCAFE_BABE {
        return None;
    }
    Some(bytes[5] / bytes[4])
}
