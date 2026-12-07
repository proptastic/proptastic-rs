//! The tests here that start a process or wait on the clock: the end-to-end tier, which the
//! unit tier skips (`cargo xtask tiers`).

use super::*;

#[test]
fn nextest_is_installed_in_cargos_home_or_on_the_path() {
    let home = std::env::temp_dir().join(format!("proptastic-nextest-{}", std::process::id()));
    std::fs::remove_dir_all(&home).ok();
    std::fs::create_dir_all(home.join(".cargo/bin")).unwrap();
    script(&home.join(".cargo/bin").join(PROGRAM), "#!/bin/sh\n");
    let text = |path: &Path| path.display().to_string();
    let (home_text, cargos) = (text(&home), text(&home.join(".cargo")));
    let (bin, empty) = (text(&home.join(".cargo/bin")), text(&home.join("empty")));
    assert!(installed(None, None, Some(&home_text)));
    assert!(installed(None, Some(&cargos), None));
    assert!(!installed(None, Some(&empty), Some(&home_text)));
    assert!(installed(Some(&bin), Some(&empty), None));
    assert!(!installed(Some(&empty), Some(&empty), None));
    assert!(!installed(None, None, None));
    std::fs::remove_dir_all(home).ok();
}
