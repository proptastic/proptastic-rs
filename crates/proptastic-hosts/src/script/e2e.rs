//! The tests here that start a process or wait on the clock: the end-to-end tier, which the
//! unit tier skips (`cargo xtask tiers`).

use super::*;

#[test]
fn a_script_runs_as_soon_as_it_is_written() {
    let file = std::env::temp_dir().join(format!("proptastic-script-{}", std::process::id()));
    script(&file, "#!/bin/sh\necho ran\n");
    let output = Command::new(&file).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&output.stdout), "ran\n");
    std::fs::remove_file(file).ok();
}
