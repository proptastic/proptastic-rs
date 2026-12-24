//! The tests here that start the contract's model, a process: the end-to-end tier, which the unit
//! tier skips (`cargo xtask tiers`).

use std::process::Command;

use super::*;

/// Follows the contract's model on 10,000 numbers of a type.
macro_rules! follows_the_contract {
    ($($name:ident: $whole:ident),* $(,)?) => {$(
        #[test]
        fn $name() {
            let Some(serve) = serve() else { return };
            let numbers = for_all(numbers!($whole)).tries(10_000);
            let numbers = if $whole::BITS <= 16 {
                numbers
                    .unreachable("bound", "8 and 16 bits stay decimal")
                    .unreachable("hex", "8 and 16 bits stay decimal")
            } else {
                numbers
            };
            let model = command([serve.as_str(), "decision-188", "rust", stringify!($whole)]);
            numbers.follows(model, |number: $whole| written(&number));
        }
    )*};
}

follows_the_contract!(
    an_i8_is_written_as_the_contract_says: i8,
    an_i16_is_written_as_the_contract_says: i16,
    an_i32_is_written_as_the_contract_says: i32,
    an_i64_is_written_as_the_contract_says: i64,
    an_i128_is_written_as_the_contract_says: i128,
    an_isize_is_written_as_the_contract_says: isize,
    a_u8_is_written_as_the_contract_says: u8,
    a_u16_is_written_as_the_contract_says: u16,
    a_u32_is_written_as_the_contract_says: u32,
    a_u64_is_written_as_the_contract_says: u64,
    a_u128_is_written_as_the_contract_says: u128,
    a_usize_is_written_as_the_contract_says: usize,
);

/// The tests above can fail: a mistake in one number, named from 100 away where the rule stops at
/// 99, is found and shrunk to that number.
#[test]
fn a_number_named_from_a_hundred_away_is_caught() {
    if serve().is_none() {
        return;
    }
    let folder = std::env::temp_dir().join(format!("proptastic-bounds-{}", std::process::id()));
    let output = Command::new(std::env::current_exe().unwrap())
        .args(["a_number_is_named_from_a_hundred_away", "--exact"])
        .args(["--ignored", "--nocapture"])
        .env("PROPTASTIC_DIR", folder)
        .env("PROPTASTIC_CORPUS", "off")
        .env("PROPTASTIC_REPLAY", "false")
        .env("PROPTASTIC_COLOR", "never")
        .output()
        .unwrap();
    let printed = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "{printed}");
    assert!(
        printed.contains("shrunk counterexample: n = 2147483547\n"),
        "{printed}"
    );
}
