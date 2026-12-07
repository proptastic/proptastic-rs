//! A 64-bit Mach-O file's functions: `LC_SYMTAB`'s symbols defined in a section, each ending where
//! the next in its section starts, or where the section ends, as Mach-O symbols have no size.

use super::{Function, Image, name_at, u32_at, u64_at};

/// The four bytes a 64-bit Mach-O file starts with, little-endian.
pub(super) const MAGIC: &[u8] = &[0xcf, 0xfa, 0xed, 0xfe];

/// The header's length.
const HEADER: u64 = 32;

/// The load commands this reads: a 64-bit segment, with its sections, and the symbol table.
const SEGMENT_64: u32 = 0x19;
const SYMTAB: u32 = 0x2;

/// Where a segment's sections start in its command, and each one's length.
const SECTIONS: usize = 72;
const SECTION: usize = 80;

/// A symbol's length; in its `n_type`, the bits of a debugging entry, and those of a symbol
/// defined in a section.
const SYMBOL: usize = 16;
const STAB: u8 = 0xe0;
const IN_SECTION: u8 = 0x0e;

/// Where `LC_SYMTAB` says the symbols and their names are.
struct Table {
    symbols: u64,
    count: u64,
    strings: u64,
    size: u64,
}

/// A symbol defined in a section: where it starts, the section's number, from 1, and its name.
struct Defined {
    start: u64,
    section: u8,
    name: String,
}

/// The functions in `image`'s symbol table; none when it has none.
pub(super) fn functions(image: &mut impl Image) -> Option<Vec<Function>> {
    let header = image.bytes(0, HEADER)?;
    let commands = image.bytes(HEADER, u64::from(u32_at(&header, 20)))?;
    let (sections, table) = commands_of(&commands)?;
    let symbols = image.bytes(table.symbols, table.count * SYMBOL as u64)?;
    let strings = image.bytes(table.strings, table.size)?;
    let mut defined: Vec<Defined> = symbols
        .chunks_exact(SYMBOL)
        .filter_map(|symbol| defined(symbol, &strings))
        .collect();
    defined.sort_by_key(|symbol| symbol.start);
    Some(ended(&defined, &sections))
}

/// The sections' ends, by their numbers less 1, and the symbol table, from the load commands;
/// none when a command runs past them, or there's no symbol table.
fn commands_of(mut commands: &[u8]) -> Option<(Vec<u64>, Table)> {
    let mut sections = Vec::new();
    let mut table = None;
    while !commands.is_empty() {
        let header = commands.get(..8)?;
        let size = (u32_at(header, 4) as usize).max(8);
        let command = commands.get(..size)?;
        match u32_at(header, 0) {
            SEGMENT_64 => sections.extend(section_ends(command)?),
            SYMTAB => table = Some(symbol_table(command)?),
            _ => {}
        }
        commands = &commands[size..];
    }
    Some((sections, table?))
}

/// Where each section of a segment ends; none when the segment is too short to hold them.
fn section_ends(segment: &[u8]) -> Option<Vec<u64>> {
    let count = u32_at(segment.get(..SECTIONS)?, 64) as usize;
    let sections = segment.get(SECTIONS..SECTIONS + count * SECTION)?;
    Some(
        sections
            .chunks_exact(SECTION)
            .map(|section| u64_at(section, 32).saturating_add(u64_at(section, 40)))
            .collect(),
    )
}

/// Where `LC_SYMTAB` says the symbols are; none when it's too short to say.
fn symbol_table(command: &[u8]) -> Option<Table> {
    let command = command.get(..24)?;
    Some(Table {
        symbols: u64::from(u32_at(command, 8)),
        count: u64::from(u32_at(command, 12)),
        strings: u64::from(u32_at(command, 16)),
        size: u64::from(u32_at(command, 20)),
    })
}

/// The symbol `symbol` is, when it's defined in a section and not a debugging entry, its name
/// from `strings` without the `_` Mach-O puts before every C name; none when it isn't, or its
/// name isn't in `strings`.
fn defined(symbol: &[u8], strings: &[u8]) -> Option<Defined> {
    let kind = symbol[4];
    if kind & STAB != 0 || kind & IN_SECTION != IN_SECTION {
        return None;
    }
    let name = name_at(strings, u32_at(symbol, 0) as usize)?;
    Some(Defined {
        start: u64_at(symbol, 8),
        section: symbol[5],
        name: name.strip_prefix('_').map(str::to_string).unwrap_or(name),
    })
}

/// Each of `defined`, sorted by where they start, ending where the next starts or its section
/// ends, whichever is first.
fn ended(defined: &[Defined], sections: &[u64]) -> Vec<Function> {
    defined
        .iter()
        .enumerate()
        .map(|(index, symbol)| {
            let section_end = usize::from(symbol.section)
                .checked_sub(1)
                .and_then(|number| sections.get(number))
                .copied()
                .unwrap_or(symbol.start);
            let next = defined.get(index + 1).map_or(u64::MAX, |next| next.start);
            Function {
                start: symbol.start,
                end: section_end.min(next),
                name: symbol.name.clone(),
            }
        })
        .collect()
}
