//! Prints its arguments' bytes in hex, a line of them.

#[cfg(test)]
mod tests;

fn main() {
    let text = std::env::args().skip(1).collect::<Vec<_>>().join(" ");
    println!("{}", line(text.as_bytes()));
}

fn line(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| hexdump::hex(*byte)).collect::<Vec<_>>().join(" ")
}
