//! Parses its first argument, so that the parser is linked into a binary without the probes.

fn main() {
    let input = std::env::args().nth(1).unwrap_or_default();
    println!("{:?}", parser::parse(input.as_bytes()));
}
