// RS2's flag probe: compiled by rustc alone with each set of flags, against the callbacks in
// callbacks.rs, which are compiled without them.
fn main() {
    let count = std::env::args().count() as u32;
    let wide = std::env::args().count() as u64;
    if count == 7 || wide == 0x0123_4567_89AB_CDEF {
        println!("seven");
    }
    let (counters, pcs, compares) = callbacks::seen();
    println!("counters={counters} pcs={pcs} compares={compares}");
}
