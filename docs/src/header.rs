//! The coverage-guided fuzzing page's header reader, with a bug only one shape of input reaches,
//! and two other ways to write its check of the magic bytes.

// snippet: fuzzing-reader
/// A file's header: how many blocks it holds, and each one's size.
#[derive(Debug, PartialEq, Eq)]
pub struct Header {
    pub blocks: u32,
    pub block_size: u32,
}

/// The bytes every file starts with.
const MAGIC: [u8; 4] = [0xCA, 0xFE, 0xBA, 0xBE];

/// The header `bytes` start with, or none when they don't.
pub fn read(bytes: &[u8]) -> Option<Header> {
    if bytes.len() < 6 {
        return None;
    }
    for (at, magic) in MAGIC.iter().enumerate() {
        if bytes[at] != *magic {
            return None;
        }
    }
    let blocks = u32::from(bytes[4]);
    let size = u32::from(bytes[5]);
    Some(Header {
        blocks,
        block_size: size / blocks,
    })
}
// end snippet

// snippet: fuzzing-signed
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
// end snippet

// snippet: fuzzing-whole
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
// end snippet
