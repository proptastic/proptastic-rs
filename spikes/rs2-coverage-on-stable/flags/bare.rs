// RS2's flag probe without callbacks: what the linker says when nothing defines them.
fn main() {
    let count = std::env::args().count() as u32;
    let wide = std::env::args().count() as u64;
    if count == 7 || wide == 0x0123_4567_89AB_CDEF {
        println!("seven");
    }
}
