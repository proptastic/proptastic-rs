//! Telling proptastic's functions from the person's by their mangled names, and the PC table's
//! entries by the functions that hold them.

use super::{ANCHOR, attributable, checks_addresses, counted, is_proptastics, owned_in};
use crate::counters::Pc;
use crate::symbols::{Function, Symbols};

#[test]
fn a_function_in_one_of_proptastics_crates_is_proptastics() {
    // proptastic::check, compiled into the crate under test.
    assert!(is_proptastics("_RNvCsaBc12_10proptastic5check"));
    // proptastic_probes::reset, its crate root with no disambiguator.
    assert!(is_proptastics("_RNvC17proptastic_probes5reset"));
    assert!(is_proptastics("_RNvCs1_16proptastic_files4read"));
    assert!(is_proptastics("_RNvCs1_17proptastic_macros6expand"));
}

#[test]
fn std_compiled_for_proptastics_types_is_proptastics() {
    // core::ptr::drop_in_place::<proptastic::Source>, the drop glue of one of its types.
    assert!(is_proptastics(
        "_RINvNtCs8uu_4core3ptr13drop_in_placeNtCsaBc12_10proptastic6SourceEB4_"
    ));
    // The same, with the type's crate root backreferenced later, as v0 does after the first.
    assert!(is_proptastics(
        "_RINvNtCs8uu_4core3ptr13drop_in_placeINtCs1_10proptastic3GenNtB1a_6SourceEEB4_"
    ));
}

#[test]
fn the_crates_own_generic_code_compiled_for_proptastics_types_is_proptastics() {
    // codec::read::<proptastic::Source>: the crate's generic, called with a `Source`, can't be told
    // from proptastic's own by its name, so it's left out of the count (R50).
    assert!(is_proptastics(
        "_RINvCs1_5codec4readNtCsaBc12_10proptastic6SourceE"
    ));
}

#[test]
fn the_persons_code_and_std_compiled_for_it_is_not() {
    // codec::read.
    assert!(!is_proptastics("_RNvCs1_5codec4read"));
    // core::ptr::drop_in_place::<codec::Header>.
    assert!(!is_proptastics(
        "_RINvNtCs8uu_4core3ptr13drop_in_placeNtCs1_5codec6HeaderEB4_"
    ));
    // A crate whose name starts as one of proptastic's does, and one that holds its name.
    assert!(!is_proptastics("_RNvCs1_16proptastic_extra1f"));
    assert!(!is_proptastics("_RNvCs1_12proptasticky1f"));
    assert!(!is_proptastics("_RNvCs1_13my_proptastic1f"));
    // A `C` whose disambiguator never ends, and one that names nothing.
    assert!(!is_proptastics("_RNvCs10proptastic"));
    assert!(!is_proptastics("_RNvCx10proptastic"));
    assert!(!is_proptastics("_RNvC"));
}

#[test]
fn a_legacy_name_is_proptastics_when_its_path_starts_in_its_crates() {
    assert!(is_proptastics("_ZN10proptastic5check17h0123456789abcdefE"));
    assert!(!is_proptastics("_ZN5codec4read17h0123456789abcdefE"));
    // A legacy name says no types, so std's code compiled for proptastic's isn't told apart.
    assert!(!is_proptastics(
        "_ZN4core3ptr13drop_in_place17h0123456789abcdefE"
    ));
}

#[test]
fn a_name_in_neither_mangling_is_not() {
    assert!(!is_proptastics("main"));
    assert!(!is_proptastics("__sanitizer_cov_pcs_init"));
    assert!(!is_proptastics("C10proptastic"));
}

fn function(name: &str, start: u64, end: u64) -> Function {
    Function {
        start,
        end,
        name: name.to_string(),
    }
}

fn pc(address: usize) -> Pc {
    Pc {
        address,
        function_entry: false,
    }
}

#[test]
fn an_entry_counts_unless_the_linker_dropped_it_or_proptastic_holds_it() {
    let symbols = Symbols::new(vec![
        function("_RNvCs1_5codec4read", 0x1000, 0x1100),
        function("_RNvCs1_10proptastic5check", 0x2000, 0x2100),
        function(OVERLAP, 0x3000, 0x3100),
    ]);
    // Loaded 0x5000 past where its symbols say.
    let pcs = [pc(0x6010), pc(0x7010), pc(0x9000), pc(0), pc(1), pc(0x8010)];

    let owned = counted(&pcs, &symbols, 0x5000);
    assert_eq!(owned.counted, [true, false, true, false, false, true]);
    // core's check of an overlap counts, but guides no search.
    assert_eq!(owned.guides, [true, false, true, false, false, false]);
}

/// `core::ub_checks::maybe_is_nonoverlapping::runtime`, compiled into the crate `header`.
const OVERLAP: &str =
    "_RNvNvNtCskADBYZwJmSU_4core9ub_checks23maybe_is_nonoverlapping7runtimeCs7OTscIstOoC_6header";

#[test]
fn cores_checks_of_an_address_are_told_apart() {
    assert!(checks_addresses(OVERLAP));
    // core::slice::raw::from_raw_parts::precondition_check, and the same in the legacy mangling.
    assert!(checks_addresses(
        "_RNvNvNtNtCs1_4core5slice3raw14from_raw_parts18precondition_check"
    ));
    assert!(checks_addresses(
        "_ZN4core9ub_checks23maybe_is_nonoverlapping7runtime17h0123456789abcdefE"
    ));
    // codec's own check, and core's code that isn't one.
    assert!(!checks_addresses("_RNvCs1_5codec18precondition_check"));
    assert!(!checks_addresses(
        "_RINvNtCs8uu_4core3ptr13drop_in_placeNtCs1_5codec6HeaderEB4_"
    ));
}

/// A file of its own for one test, removed when it ends.
struct Scratch(std::path::PathBuf);

impl Scratch {
    fn with(name: &str, bytes: &[u8]) -> Scratch {
        let path = std::env::temp_dir().join(format!("{name}-{}", std::process::id()));
        std::fs::write(&path, bytes).unwrap();
        Scratch(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        std::fs::remove_file(&self.0).ok();
    }
}

#[test]
fn a_binary_without_the_probes_callbacks_isnt_attributable() {
    let not_a_binary = Scratch::with("proptastic-probes-text", b"not a binary");
    // An ELF file with a symbol table, `main` its only function.
    let mut elf = vec![0; 64];
    elf[..6].copy_from_slice(b"\x7fELF\x02\x01");
    let strings = b"\0main\0";
    let mut symbol = vec![0; 24];
    symbol[0] = 1;
    symbol[4] = 0x12;
    symbol[6] = 1;
    let mut table = vec![0; 24];
    table.extend(symbol);
    let sections_at = 64 + strings.len() + table.len();
    elf[0x28..0x30].copy_from_slice(&(sections_at as u64).to_le_bytes());
    elf[0x3c] = 3;
    elf.extend_from_slice(strings);
    elf.extend_from_slice(&table);
    elf.extend(vec![0; 64]);
    for (kind, offset, size, link) in [(2u32, 64 + strings.len(), table.len(), 2u32), (3, 64, 6, 0)]
    {
        let mut header = vec![0; 64];
        header[4..8].copy_from_slice(&kind.to_le_bytes());
        header[0x18..0x20].copy_from_slice(&(offset as u64).to_le_bytes());
        header[0x20..0x28].copy_from_slice(&(size as u64).to_le_bytes());
        header[0x28..0x2c].copy_from_slice(&link.to_le_bytes());
        elf.extend(header);
    }
    let without = Scratch::with("proptastic-probes-elf", &elf);

    assert_eq!(Symbols::read(&without.0).unwrap().address("main"), Some(0));
    assert!(!attributable(&without.0));
    assert!(!attributable(&not_a_binary.0));
    let pcs = [pc(0x10000)];
    assert_eq!(owned_in(&without.0, &pcs, 0), None);
    assert_eq!(owned_in(&not_a_binary.0, &pcs, 0), None);
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn a_test_binary_says_which_of_its_entries_count() {
    let here = std::env::current_exe().unwrap();
    let anchor = crate::callbacks::__sanitizer_cov_pcs_init as *const () as usize;
    let ours = crate::counters::reset as *const () as usize;
    let theirs = std::process::id as *const () as usize;
    // `proptastic_probes::reset` is proptastic's, std's `process::id` isn't, and an address past
    // every function counts.
    let pcs = [pc(ours), pc(theirs), pc(usize::MAX), pc(0)];

    let owned = owned_in(&here, &pcs, anchor as u64).unwrap();
    assert_eq!(owned.counted, [false, true, true, false]);
    assert_eq!(owned.guides, owned.counted);
    assert!(Symbols::read(&here).unwrap().address(ANCHOR).is_some());
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn a_test_binary_built_on_linux_or_macos_is_attributable() {
    assert!(attributable(&std::env::current_exe().unwrap()));
}

#[cfg(windows)]
#[test]
fn a_windows_test_binary_isnt() {
    assert!(!attributable(&std::env::current_exe().unwrap()));
}
