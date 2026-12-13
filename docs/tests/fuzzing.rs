//! The coverage-guided fuzzing page: the header reader's properties, which pass at random, and a
//! domain that builds headers whole, which finds the bug in a plain run.

use docs::header::{block_size_signed, block_size_whole, read};
use proptastic::{Domain, bytes, for_all};

// snippet: fuzzing-property
#[test]
#[proptastic::property]
fn any_bytes_read_as_a_header_or_none() {
    for_all(bytes().of_size(6..=12)).check(|bytes| {
        read(&bytes);
    });
}
// end snippet

#[test]
#[proptastic::property]
fn any_bytes_size_a_block_signed_or_none() {
    for_all(bytes().of_size(6..=12)).check(|bytes| {
        block_size_signed(&bytes);
    });
}

#[test]
#[proptastic::property]
fn any_bytes_size_a_block_whole_or_none() {
    for_all(bytes().of_size(6..=12)).check(|bytes| {
        block_size_whole(&bytes);
    });
}

#[ignore = "fails on purpose: the page shows its failure"]
// snippet: fuzzing-headers
#[test]
#[proptastic::property]
fn any_header_reads_or_none() {
    for_all(headers()).check(|header| {
        read(&header);
    });
}

/// Headers built whole: the magic bytes, then any count and size.
fn headers() -> impl Domain<Vec<u8>> {
    bytes().of_size(2).map(after_the_magic)
}

fn after_the_magic(rest: Vec<u8>) -> Vec<u8> {
    [&[0xCA, 0xFE, 0xBA, 0xBE], rest.as_slice()].concat()
}
// end snippet

#[path = "support/mod.rs"]
mod support;

#[test]
fn a_header_built_whole_finds_the_bug() {
    support::failures(
        "fuzzing",
        &[support::Failing {
            name: "headers",
            test: "any_header_reads_or_none",
            seed: "0x1",
            under: &[],
        }],
    );
}
