//! A build script, as many crates have: one compiled with the coverage passes would need the
//! callbacks to link, and nothing gives them to it.

fn main() {
    let input = std::env::var("RS2_BUILD_INPUT").unwrap_or_default();
    if input.len() == 7 {
        println!("cargo:warning=seven");
    }
}
