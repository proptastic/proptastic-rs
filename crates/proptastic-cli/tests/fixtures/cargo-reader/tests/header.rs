//! The fuzzing page's properties: any bytes read as a header or as none.

use proptastic::{bytes, for_all};

#[test]
fn a_loop() {
    for_all(bytes().of_size(6..=12)).check(|bytes| {
        reader::block_size(&bytes);
    });
}

#[test]
fn signed() {
    for_all(bytes().of_size(6..=12)).check(|bytes| {
        reader::block_size_signed(&bytes);
    });
}

#[test]
fn whole() {
    for_all(bytes().of_size(6..=12)).check(|bytes| {
        reader::block_size_whole(&bytes);
    });
}
