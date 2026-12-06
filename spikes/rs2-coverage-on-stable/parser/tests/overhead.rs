//! A property-like loop over the parser, timed, so `run.sh` can compare a build without the
//! coverage passes against builds with them. Each try draws a message, or one input in two random
//! bytes, parses it, and checks that whatever parses encodes back to itself. `RS2_TRIES` says how
//! many tries (20,000 by default, so a plain `cargo test` stays quick); `RS2_READ=1` also resets
//! and reads every counter around each try, as a search does.

use std::io::Write as _;
use std::time::Instant;

use parser::{Message, encode, parse};

/// xorshift64*: a fixed seed, so every build runs the same inputs.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn bytes(&mut self, most: usize) -> Vec<u8> {
        let length = (self.next() as usize) % (most + 1);
        (0..length).map(|_| self.next() as u8).collect()
    }
}

fn draw(random: &mut Random) -> Vec<u8> {
    match random.next() % 8 {
        0 => encode(&Message::Ping),
        1 => encode(&Message::Data(random.bytes(64))),
        2 => encode(&Message::Subscribe(random.bytes(24))),
        3 => encode(&Message::Close(random.next())),
        _ => random.bytes(32),
    }
}

#[test]
fn a_property_loop() {
    let tries: u64 = std::env::var("RS2_TRIES")
        .ok()
        .and_then(|tries| tries.parse().ok())
        .unwrap_or(20_000);
    let read = std::env::var("RS2_READ").as_deref() == Ok("1");
    probes::arm_compares(read);
    let mut random = Random(0x5EED);
    let mut reached = 0;
    let started = Instant::now();
    for _ in 0..tries {
        if read {
            probes::reset();
        }
        let input = draw(&mut random);
        if let Ok(message) = parse(&input) {
            assert_eq!(parse(&encode(&message)), Ok(message));
        }
        if read {
            reached += probes::reached().len();
            let _ = probes::take_compares();
        }
    }
    let nanos = started.elapsed().as_nanos() / u128::from(tries.max(1));
    std::hint::black_box(reached);
    if let Some(dir) = std::env::var_os("FACTS_DIR") {
        let scenario = std::env::var("FACTS_SCENARIO").unwrap_or_default();
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(std::path::Path::new(&dir).join("overhead.tsv"))
            .unwrap();
        writeln!(file, "{scenario}\t{nanos}").unwrap();
    }
}
