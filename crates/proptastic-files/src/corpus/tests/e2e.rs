//! The tests here that start a process or wait on the clock: the end-to-end tier, which the
//! unit tier skips (`cargo xtask tiers`).

use super::*;

#[test]
fn a_directory_says_its_property_once() {
    let dir = scratch("described");
    describe(&dir, "id.k", "3f1c", "u64").unwrap();
    let file = dir.join(DESCRIPTION);
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        "key=id.k\ndomain=3f1c\nshape=u64\n"
    );
    let read = read_kept(&dir).unwrap().property.unwrap();
    assert_eq!(
        (read.key.as_str(), read.domain.as_str(), read.shape.as_str()),
        ("id.k", "3f1c", "u64")
    );
    let written = std::fs::metadata(&file).unwrap().modified().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));
    describe(&dir, "id.k", "3f1c", "u64").unwrap();
    assert_eq!(
        std::fs::metadata(&file).unwrap().modified().unwrap(),
        written
    );
    describe(&dir, "id.k", "9999", "u32").unwrap();
    assert!(
        std::fs::read_to_string(&file)
            .unwrap()
            .contains("shape=u32")
    );
    remove(&dir);
}
