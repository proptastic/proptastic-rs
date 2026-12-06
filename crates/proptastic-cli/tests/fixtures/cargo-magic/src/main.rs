//! Says how many blocks the header on stdin has: a binary cargo builds beside the tests, which
//! doesn't depend on the library or its probes.

use std::io::Read;

fn main() {
    let mut header = Vec::new();
    let _ = std::io::stdin().read_to_end(&mut header);
    println!("{:?}", magic::blocks(&header));
}
