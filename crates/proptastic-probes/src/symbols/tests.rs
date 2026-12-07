//! The readers, against ELF and Mach-O files made here byte by byte, and this test binary's own.

use std::io::Cursor;

use super::{Function, Symbols};

/// What a symbol table holds, as the files below are made from.
struct Entry {
    name: &'static str,
    kind: u8,
    section: u8,
    start: u64,
    size: u64,
}

/// A function of `size` bytes from `start`, defined in the first section.
fn function(name: &'static str, start: u64, size: u64) -> Entry {
    Entry {
        name,
        kind: ELF_FUNCTION,
        section: 1,
        start,
        size,
    }
}

/// `st_info`'s for a global function, and for a global object.
const ELF_FUNCTION: u8 = 0x12;
const ELF_OBJECT: u8 = 0x11;

/// The names of `entries`, from 1, as a string table, with where each starts.
fn strings(entries: &[Entry]) -> (Vec<u8>, Vec<u32>) {
    let mut table = vec![0];
    let mut at = Vec::new();
    for entry in entries {
        at.push(table.len() as u32);
        table.extend_from_slice(entry.name.as_bytes());
        table.push(0);
    }
    (table, at)
}

/// A 64-bit little-endian ELF file whose `.symtab` holds `entries`: its header, the string table,
/// the symbols, then the section headers, the null section, `.symtab`, and `.strtab`.
fn elf(entries: &[Entry]) -> Vec<u8> {
    let (names, at) = strings(entries);
    let mut symbols = vec![0; 24];
    for (entry, name) in entries.iter().zip(at) {
        symbols.extend_from_slice(&name.to_le_bytes());
        symbols.push(entry.kind);
        symbols.push(0);
        symbols.extend_from_slice(&u16::from(entry.section).to_le_bytes());
        symbols.extend_from_slice(&entry.start.to_le_bytes());
        symbols.extend_from_slice(&entry.size.to_le_bytes());
    }
    let names_at = 64u64;
    let symbols_at = names_at + names.len() as u64;
    let sections_at = symbols_at + symbols.len() as u64;
    let mut file = vec![0; 64];
    file[..6].copy_from_slice(b"\x7fELF\x02\x01");
    file[0x28..0x30].copy_from_slice(&sections_at.to_le_bytes());
    file[0x3c..0x3e].copy_from_slice(&3u16.to_le_bytes());
    file.extend_from_slice(&names);
    file.extend_from_slice(&symbols);
    file.extend(vec![0; 64]);
    file.extend(section(2, symbols_at, symbols.len() as u64, 2));
    file.extend(section(3, names_at, names.len() as u64, 0));
    file
}

/// An ELF section header.
fn section(kind: u32, offset: u64, size: u64, link: u32) -> Vec<u8> {
    let mut header = vec![0; 64];
    header[4..8].copy_from_slice(&kind.to_le_bytes());
    header[0x18..0x20].copy_from_slice(&offset.to_le_bytes());
    header[0x20..0x28].copy_from_slice(&size.to_le_bytes());
    header[0x28..0x2c].copy_from_slice(&link.to_le_bytes());
    header
}

/// A 64-bit Mach-O file: a segment with `sections`, each where it starts and how long it is, a
/// command it doesn't know, and `LC_SYMTAB` with `entries`, each `kind` an `n_type`.
fn macho(sections: &[(u64, u64)], entries: &[Entry]) -> Vec<u8> {
    let mut segment = vec![0; 72];
    segment[..4].copy_from_slice(&0x19u32.to_le_bytes());
    segment[4..8].copy_from_slice(&(72 + 80 * sections.len() as u32).to_le_bytes());
    segment[64..68].copy_from_slice(&(sections.len() as u32).to_le_bytes());
    for (start, size) in sections {
        let mut section = vec![0; 80];
        section[32..40].copy_from_slice(&start.to_le_bytes());
        section[40..48].copy_from_slice(&size.to_le_bytes());
        segment.extend(section);
    }
    // A command of a kind it doesn't read, whose size says 0, as no linker writes: it's skipped as
    // the 8 bytes of its header.
    let unknown = [0x99, 0, 0, 0, 0, 0, 0, 0];
    let commands_len = segment.len() + unknown.len() + 24;
    let symbols_at = 32 + commands_len as u32;
    let (names, at) = strings(entries);
    let names_at = symbols_at + 16 * entries.len() as u32;
    let mut symtab = Vec::new();
    for word in [
        2,
        24,
        symbols_at,
        entries.len() as u32,
        names_at,
        names.len() as u32,
    ] {
        symtab.extend_from_slice(&word.to_le_bytes());
    }
    let mut file = vec![0; 32];
    file[..4].copy_from_slice(&[0xcf, 0xfa, 0xed, 0xfe]);
    file[20..24].copy_from_slice(&(commands_len as u32).to_le_bytes());
    file.extend(segment);
    file.extend(unknown);
    file.extend(symtab);
    for (entry, name) in entries.iter().zip(at) {
        file.extend_from_slice(&name.to_le_bytes());
        file.push(entry.kind);
        file.push(entry.section);
        file.extend_from_slice(&[0, 0]);
        file.extend_from_slice(&entry.start.to_le_bytes());
    }
    file.extend(names);
    file
}

/// A Mach-O symbol of `kind` named `name`, in section `section`, from `start`.
fn defined(name: &'static str, kind: u8, section: u8, start: u64) -> Entry {
    Entry {
        name,
        kind,
        section,
        start,
        size: 0,
    }
}

/// `n_type`s: an external symbol defined in a section, one undefined, and a debugging entry whose
/// type bits read as a section's.
const IN_SECTION: u8 = 0x0f;
const UNDEFINED: u8 = 0x01;
const DEBUGGING: u8 = 0x2e;

fn read(bytes: Vec<u8>) -> Option<Symbols> {
    Symbols::from_image(&mut Cursor::new(bytes))
}

fn functions(symbols: &Symbols) -> Vec<(u64, u64, &str)> {
    symbols
        .functions
        .iter()
        .map(|Function { start, end, name }| (*start, *end, name.as_str()))
        .collect()
}

#[test]
fn an_elf_files_functions_are_its_defined_function_symbols() {
    let mut undefined = function("abort", 0, 0);
    undefined.section = 0;
    let mut data = function("COUNT", 0x3000, 8);
    data.kind = ELF_OBJECT;
    let symbols = read(elf(&[
        function("_RNvCs1_5codec4read", 0x2000, 0x40),
        undefined,
        data,
        function("main", 0x1000, 0x20),
    ]))
    .unwrap();

    assert_eq!(
        functions(&symbols),
        [
            (0x1000, 0x1020, "main"),
            (0x2000, 0x2040, "_RNvCs1_5codec4read")
        ]
    );
    assert_eq!(symbols.address("main"), Some(0x1000));
    assert_eq!(symbols.address("COUNT"), None);
}

#[test]
fn an_address_is_held_by_the_function_it_falls_in() {
    let symbols = read(elf(&[
        function("first", 0x1000, 0x20),
        function("second", 0x1040, 0x10),
    ]))
    .unwrap();

    assert_eq!(symbols.holding(0x1000), Some("first"));
    assert_eq!(symbols.holding(0x101f), Some("first"));
    assert_eq!(symbols.holding(0x1020), None, "between the two");
    assert_eq!(symbols.holding(0x1048), Some("second"));
    assert_eq!(symbols.holding(0xfff), None, "before the first");
    assert_eq!(symbols.holding(0x1050), None, "after the last");
}

#[test]
fn only_a_64_bit_little_endian_elf_file_is_read() {
    let file = elf(&[function("main", 0x1000, 0x20)]);
    let mut thirty_two = file.clone();
    thirty_two[4] = 1;
    let mut big_endian = file.clone();
    big_endian[5] = 2;

    assert!(read(file).is_some());
    assert_eq!(read(thirty_two), None);
    assert_eq!(read(big_endian), None);
}

#[test]
fn an_elf_file_without_its_symbol_table_has_none() {
    let mut stripped = elf(&[function("main", 0x1000, 0x20)]);
    // The `.symtab` header, the second, made another kind of section.
    let at = stripped.len() - 2 * 64 + 4;
    stripped[at..at + 4].copy_from_slice(&8u32.to_le_bytes());
    let mut cut = elf(&[function("main", 0x1000, 0x20)]);
    cut.truncate(cut.len() - 1);

    assert_eq!(read(stripped), None);
    assert_eq!(
        read(cut),
        None,
        "a file that ends inside its section headers"
    );
}

#[test]
fn a_mach_o_symbol_ends_where_the_next_starts_or_its_section_ends() {
    let symbols = read(macho(
        &[(0x1000, 0x100), (0x2000, 0x80)],
        &[
            defined("_main", IN_SECTION, 1, 0x1000),
            defined("__RNvCs1_5codec4read", IN_SECTION, 1, 0x1040),
            defined("_COUNT", IN_SECTION, 2, 0x2010),
            defined("_free", UNDEFINED, 0, 0),
            defined("ltmp0", DEBUGGING, 1, 0x1010),
            defined("_lost", IN_SECTION, 9, 0x3000),
        ],
    ))
    .unwrap();

    assert_eq!(
        functions(&symbols),
        [
            (0x1000, 0x1040, "main"),
            (0x1040, 0x1100, "_RNvCs1_5codec4read"),
            (0x2010, 0x2080, "COUNT"),
            (0x3000, 0x3000, "lost"),
        ]
    );
    assert_eq!(symbols.address("main"), Some(0x1000));
}

#[test]
fn a_mach_o_name_without_an_underscore_is_kept_whole() {
    let symbols = read(macho(
        &[(0x1000, 0x100)],
        &[defined("ltmp0", IN_SECTION, 1, 0x1000)],
    ))
    .unwrap();

    assert_eq!(functions(&symbols), [(0x1000, 0x1100, "ltmp0")]);
}

#[test]
fn a_mach_o_file_without_a_symbol_table_has_none() {
    let mut file = macho(
        &[(0x1000, 0x100)],
        &[defined("_main", IN_SECTION, 1, 0x1000)],
    );
    // LC_SYMTAB, the last command, made one it doesn't read.
    let at = 32 + 72 + 80 + 8;
    file[at] = 0x98;

    assert_eq!(read(file), None);
}

#[test]
fn anything_else_has_none() {
    assert_eq!(read(b"MZ\x90\x00 a Windows binary".to_vec()), None);
    assert_eq!(read(b"\x7fEL".to_vec()), None, "too short to say");
    assert_eq!(read(Vec::new()), None);
}

#[test]
fn a_name_runs_to_its_first_zero() {
    assert_eq!(
        super::name_at(b"\0main\0next\0", 1).as_deref(),
        Some("main")
    );
    assert_eq!(super::name_at(b"\0main", 1), None, "a table cut short");
    assert_eq!(super::name_at(b"\0main\0", 9), None, "past the table");
}

/// A function of this binary's own, to be found in its symbol table.
#[inline(never)]
fn findable() -> u64 {
    std::hint::black_box(7)
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn this_binary_tells_where_its_own_functions_are() {
    let here = std::env::current_exe().unwrap();
    let symbols = Symbols::read(&here).unwrap();
    let pcs_init = crate::callbacks::__sanitizer_cov_pcs_init as *const () as usize as u64;
    let bias = pcs_init.wrapping_sub(symbols.address("__sanitizer_cov_pcs_init").unwrap());
    let address = (findable as *const () as usize as u64).wrapping_sub(bias);

    assert_eq!(findable(), 7);
    let name = symbols.holding(address).unwrap();
    assert!(name.contains("8findable"), "{name}");
    assert!(name.contains("proptastic_probes"), "{name}");
}

#[cfg(windows)]
#[test]
fn a_windows_binary_has_no_symbols_read() {
    assert_eq!(Symbols::read(&std::env::current_exe().unwrap()), None);
}

#[test]
fn a_missing_file_has_none() {
    assert_eq!(Symbols::read(std::path::Path::new("no/such/binary")), None);
}

/// `bytes` with `value`'s little-endian bytes written at `at`.
fn patched<const N: usize>(mut bytes: Vec<u8>, at: usize, value: [u8; N]) -> Vec<u8> {
    bytes[at..at + N].copy_from_slice(&value);
    bytes
}

/// An ELF file with one function, `main`, and where its section headers start.
fn one_function_elf() -> (Vec<u8>, usize) {
    let file = elf(&[function("main", 0x1000, 0x20)]);
    let sections = file.len() - 3 * 64;
    (file, sections)
}

#[test]
fn an_elf_file_that_points_past_its_end_has_none() {
    let (file, sections) = one_function_elf();
    let far = 1u64 << 40;
    let cases = [
        ("cut inside its header", file[..16].to_vec()),
        (
            "headers past the end",
            patched(file.clone(), 0x28, far.to_le_bytes()),
        ),
        (
            "a link to no section",
            patched(file.clone(), sections + 64 + 0x28, 9u32.to_le_bytes()),
        ),
        (
            "symbols past the end",
            patched(file.clone(), sections + 64 + 0x18, far.to_le_bytes()),
        ),
        (
            "names past the end",
            patched(file.clone(), sections + 128 + 0x18, far.to_le_bytes()),
        ),
    ];
    for (case, bytes) in cases {
        assert_eq!(read(bytes), None, "{case}");
    }
}

#[test]
fn an_elf_symbol_whose_name_isnt_in_the_table_is_left_out() {
    let file = elf(&[function("main", 0x1000, 0x20), function("next", 0x2000, 8)]);
    // The first symbol after the null one, at the start of the symbols, after the names.
    let first = 64 + b"\0main\0next\0".len() + 24;
    let symbols = read(patched(file, first, 9999u32.to_le_bytes())).unwrap();

    assert_eq!(functions(&symbols), [(0x2000, 0x2008, "next")]);
}

/// A Mach-O file with one section and one symbol, `_main`: its header is 32 bytes, its segment
/// 152, the command it doesn't know 8, then `LC_SYMTAB` 24, then the symbol.
fn one_symbol_macho() -> Vec<u8> {
    macho(
        &[(0x1000, 0x100)],
        &[defined("_main", IN_SECTION, 1, 0x1000)],
    )
}

const SEGMENT_AT: usize = 32;
const UNKNOWN_AT: usize = 32 + 152;
const SYMTAB_AT: usize = 32 + 152 + 8;
const SYMBOL_AT: usize = SYMTAB_AT + 24;

#[test]
fn a_mach_o_file_that_points_past_its_end_or_its_commands_has_none() {
    let file = one_symbol_macho();
    assert!(read(file.clone()).is_some());
    let far = 1u32 << 30;
    let commands = (152 + 8 + 24) as u32;
    let cases = [
        ("cut inside its header", file[..16].to_vec()),
        (
            "commands past the end",
            patched(file.clone(), 20, far.to_le_bytes()),
        ),
        (
            "symbols past the end",
            patched(file.clone(), SYMTAB_AT + 8, far.to_le_bytes()),
        ),
        (
            "names past the end",
            patched(file.clone(), SYMTAB_AT + 16, far.to_le_bytes()),
        ),
        (
            "a command cut short at the end",
            patched(file.clone(), 20, (commands + 4).to_le_bytes()),
        ),
        (
            "a command longer than the rest",
            patched(file.clone(), UNKNOWN_AT + 4, 1000u32.to_le_bytes()),
        ),
        (
            "a segment too short for its header",
            patched(file.clone(), SEGMENT_AT + 4, 8u32.to_le_bytes()),
        ),
        (
            "a segment too short for its sections",
            patched(file.clone(), SEGMENT_AT + 64, 2u32.to_le_bytes()),
        ),
        (
            "a symbol table too short",
            patched(file.clone(), SYMTAB_AT + 4, 8u32.to_le_bytes()),
        ),
    ];
    for (case, bytes) in cases {
        assert_eq!(read(bytes), None, "{case}");
    }
}

#[test]
fn a_mach_o_symbol_whose_name_isnt_in_the_table_is_left_out() {
    let symbols = read(patched(
        one_symbol_macho(),
        SYMBOL_AT,
        9999u32.to_le_bytes(),
    ))
    .unwrap();

    assert_eq!(functions(&symbols), []);
}

#[test]
fn mach_o_symbols_out_of_order_end_where_the_next_by_address_starts() {
    let symbols = read(macho(
        &[(0x1000, 0x100)],
        &[
            defined("_later", IN_SECTION, 1, 0x1080),
            defined("_first", IN_SECTION, 1, 0x1000),
        ],
    ))
    .unwrap();

    assert_eq!(
        functions(&symbols),
        [(0x1000, 0x1080, "first"), (0x1080, 0x1100, "later")]
    );
}

/// A file that can't be read: it fails to seek, or, when `seeks`, to read.
struct Unreadable {
    seeks: bool,
}

impl std::io::Read for Unreadable {
    fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
        Err(std::io::Error::other("unreadable"))
    }
}

impl std::io::Seek for Unreadable {
    fn seek(&mut self, _: std::io::SeekFrom) -> std::io::Result<u64> {
        if self.seeks {
            Ok(0)
        } else {
            Err(std::io::Error::other("unseekable"))
        }
    }
}

#[test]
fn an_image_gives_the_bytes_asked_for_or_none() {
    use super::Image;
    let mut cursor = Cursor::new(b"0123456789".to_vec());

    assert_eq!(cursor.bytes(2, 3), Some(b"234".to_vec()));
    assert_eq!(cursor.bytes(8, 3), None, "the image ends first");
    assert_eq!(Unreadable { seeks: false }.bytes(0, 1), None);
    assert_eq!(Unreadable { seeks: true }.bytes(0, 1), None);
}
