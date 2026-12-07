//! The tests here that start a process or wait on the clock: the end-to-end tier, which the
//! unit tier skips (`cargo xtask tiers`).

use super::*;

#[test]
fn each_pin_is_laid_out_as_rustfmt_lays_it_with_its_tokens() {
    let widths = at_the_widths();
    let pins: Vec<&str> = PINS
        .iter()
        .copied()
        .chain(widths.iter().map(String::as_str))
        .collect();
    let file = chained(&pins);
    assert_eq!(rustfmt(&file), file);
    for pin in pins {
        let laid_out = laid_out(pin, "v", "        ").join("\n");
        let via = format!("{pin}.via(\"v\")");
        assert_eq!(tokens(&laid_out), tokens(&via), "{laid_out}");
    }
}
