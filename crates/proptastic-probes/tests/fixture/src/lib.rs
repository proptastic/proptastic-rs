//! The code under test: a branch on a byte, a comparison with a constant, a `match` the compiler
//! keeps as a switch, and a loop, each something the probes must see.

/// What a message is, by its first byte.
pub fn kind(message: &[u8]) -> &'static str {
    match message.first() {
        Some(b'P') => "ping",
        Some(_) => "other",
        None => "empty",
    }
}

/// Whether a word is the magic one.
pub fn magic(word: u32) -> bool {
    word == 0xCAFE_F00D
}

/// An opcode's cost.
pub fn cost(opcode: u8) -> u32 {
    match opcode {
        1 => 10,
        2 => 20,
        16 => 30,
        127 => 40,
        _ => 0,
    }
}

/// Goes round a loop `times` times.
pub fn spin(times: u32) -> u32 {
    let mut turns = 0;
    for _ in 0..times {
        turns = std::hint::black_box(turns + 1);
    }
    turns
}
