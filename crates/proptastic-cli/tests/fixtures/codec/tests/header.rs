//! The fuzzing page's properties: any bytes read as a header or as none, the magic checked in a
//! loop, as signed bytes, and as one `u32`. Each writes the inputs it's given, one hex line each,
//! to the file `CODEC_TRACE` names, so the searches' figures are read from what they tried.

use codec_trace::traced;
use proptastic::{bytes, for_all};

#[test]
fn any_bytes_read_as_a_header_or_none() {
    for_all(bytes().of_size(6..=12)).check(|bytes| {
        traced(&bytes);
        codec::read(&bytes);
    });
}

#[test]
fn any_bytes_size_a_block_signed_or_none() {
    for_all(bytes().of_size(6..=12)).check(|bytes| {
        traced(&bytes);
        codec::block_size_signed(&bytes);
    });
}

#[test]
fn any_bytes_size_a_block_whole_or_none() {
    for_all(bytes().of_size(6..=12)).check(|bytes| {
        traced(&bytes);
        codec::block_size_whole(&bytes);
    });
}
