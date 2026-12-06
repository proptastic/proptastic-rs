//! Turns `cfg(proptastic)` on for the docs crate, which is only ever tested, so the code in
//! `src/races.rs` takes `proptastic::sync` as a reader's would under
//! `RUSTFLAGS="--cfg proptastic" cargo test`, and `cargo test` alone finds its races.

fn main() {
    println!("cargo::rustc-check-cfg=cfg(proptastic)");
    println!("cargo::rustc-cfg=proptastic");
}
