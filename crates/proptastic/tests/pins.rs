//! Every pin a whole number prints compiles to the number that failed (decision 188): its name at
//! a bound, `u64::MAX - 1`, and its hex near a power of two, `-0x8000_0001_i64`, as much as its
//! decimal. `pins/table.rs` holds the pins, each in an array of its type, so a pin of another
//! type fails to compile; the library's unit test `the_pins_table_is_what_the_pins_print` holds
//! the table to what the pins print now.

#[path = "pins/table.rs"]
#[rustfmt::skip]
mod table;

#[test]
fn every_pin_compiles_to_the_number_that_failed() {
    let rows = table::pinned();
    assert!(rows.len() > 4_000, "{} pins", rows.len());
    for (pinned, number) in rows {
        assert_eq!(pinned, number);
    }
}
