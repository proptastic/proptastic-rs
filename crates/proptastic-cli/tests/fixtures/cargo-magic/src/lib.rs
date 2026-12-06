//! The code under test: a header reader with a bug behind its four magic bytes, each compared with
//! a constant in turn, as a reader of a format does, so random bytes reach it one time in 2^32
//! and a search guided by its branches and comparisons reaches it in a few thousand tries.

/// How many blocks a header says follow it, if it's a header: its fifth byte, after the magic
/// bytes `CA FE BA BE`. A header with no blocks divides by zero, the planted bug.
pub fn blocks(header: &[u8]) -> Option<u32> {
    if !is_header(header) || header.len() < 5 {
        return None;
    }
    let count = u32::from(header[4]);
    Some(1_000 / std::hint::black_box(count))
}

/// Whether `header` starts with the magic bytes: the same comparisons, and no bug.
pub fn is_header(header: &[u8]) -> bool {
    header.len() >= 4
        && header[0] == 0xCA
        && header[1] == 0xFE
        && header[2] == 0xBA
        && header[3] == 0xBE
}
