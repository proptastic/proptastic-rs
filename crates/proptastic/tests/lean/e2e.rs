//! The tests here that start a process or wait on the clock: the end-to-end tier, which the
//! unit tier skips (`cargo xtask tiers`).

use super::*;

#[test]
fn a_model_lake_built_is_followed_by_its_path_and_versioned_by_its_package() {
    let Some((_held, models)) = models() else {
        return;
    };
    let project = models.join("lean");
    for_all(1..=2400_u32)
        .seed(0x5eed)
        .tries(1_000)
        .follows(lean((project.clone(), "leap-year")), is_leap);
    let failed = catch_unwind(AssertUnwindSafe(|| {
        for_all(1..=2400_u32)
            .seed(0x5eed)
            .follows(lean((project.clone(), "leap-year")), |year: u32| {
                year % 2 == 0
            });
    }));
    let payload = failed.unwrap_err();
    let said = payload.downcast_ref::<String>().unwrap();
    assert!(
        said.starts_with("does not follow model LeapYear 0.1.0 (Lean)\n"),
        "{said}"
    );
}

#[test]
fn a_model_lake_built_is_found_by_its_name_where_models_go() {
    let Some((_held, models)) = models() else {
        return;
    };
    let mut child = Command::new(std::env::current_exe().unwrap());
    // None of the settings this run was given, so what's printed is the case's own.
    for (key, _) in std::env::vars_os() {
        if key.to_string_lossy().starts_with("PROPTASTIC_") {
            child.env_remove(key);
        }
    }
    let output = child
        .args(["followed_by_name", "--exact", "--ignored", "--nocapture"])
        .env("PROPTASTIC_MODELS", models)
        .env("PROPTASTIC_DIR", models.join("out"))
        .output()
        .unwrap();
    let printed = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{printed}");
    assert!(
        printed.contains(
            "followed model LeapYear 0.1.0 on 1,000 tries (Lean; proved leap_2000, common_1900)"
        ),
        "{printed}"
    );
}
