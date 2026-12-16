//! The cases `report.rs` runs in child processes for what following a model says (decisions 33,
//! 37 and 77): its failure, its pass, and an outcome that never came up. The model is a shell
//! script, so these run where there's a `sh`.

use proptastic::{Model, command, for_all, lean};

/// A leap-year model: it names itself, its version and its outcomes, then reads each try's year,
/// `[2024]`, and says which it is.
fn leap_year() -> Model {
    let hello = r#"{"model":"LeapYear","outcomes":[{"name":"leap","about":"divisible by 4, not by 100 unless by 400"},{"name":"common"}],"proved":["leap_iff"],"version":"1.2.0"}"#;
    let script = format!(
        "echo '{hello}'
         while read -r line; do
           y=${{line#[}}; y=${{y%]}}
           if [ $((y % 4)) -eq 0 ] && {{ [ $((y % 100)) -ne 0 ] || [ $((y % 400)) -eq 0 ]; }}; then
             echo '{{\"outcome\":\"leap\",\"answer\":true}}'
           else
             echo '{{\"outcome\":\"common\",\"answer\":false}}'
           fi
         done"
    );
    command(["sh", "-c", &script])
}

/// Whether `year` is a leap year, as the code says it.
fn is_leap(year: u32) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn does_not_follow() {
    for_all(1..=2400_u32)
        .seed(0x5eed)
        .follows(leap_year(), |year: u32| year % 2 == 0);
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn followed() {
    for_all(1..=2400_u32)
        .seed(0x5eed)
        .tries(1_000)
        .follows(leap_year(), is_leap);
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn followed_with_one_unreachable() {
    for_all(1..=3_u32)
        .seed(0x5eed)
        .unreachable("leap", "no year drawn is divisible by 4")
        .follows(leap_year(), is_leap);
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn never_came_up() {
    for_all(1..=3_u32)
        .seed(0x5eed)
        .follows(leap_year(), is_leap);
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn unreachable_came_up() {
    for_all(1..=8_u32)
        .seed(0x5eed)
        .unreachable("leap", "no year drawn is divisible by 4")
        .follows(leap_year(), is_leap);
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn never_came_up_seeded_by_the_setting() {
    for_all(1..=3_u32).follows(leap_year(), is_leap);
}

#[test]
#[ignore = "a case run by its test in a child process"]
fn unbuilt() {
    for_all(1..=2400_u32)
        .seed(0x5eed)
        .follows(lean("TradingDesk"), is_leap);
}
