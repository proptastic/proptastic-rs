//! A 64-bit little-endian ELF file's functions: its `.symtab`'s `STT_FUNC` entries, with the
//! string table the section links to.

use super::{Function, Image, name_at, u16_at, u32_at, u64_at};

/// The four bytes an ELF file starts with.
pub(super) const MAGIC: &[u8] = b"\x7fELF";

/// `e_ident`'s class for 64-bit, and its data for little-endian.
const CLASS_64: u8 = 2;
const LITTLE_ENDIAN: u8 = 1;

/// The header's length, and a section header's.
const HEADER: u64 = 64;
const SECTION: usize = 64;

/// `sh_type` of the full symbol table.
const SYMTAB: u32 = 2;

/// A symbol's length, and its type's in `st_info`'s low four bits for a function.
const SYMBOL: usize = 24;
const FUNCTION: u8 = 2;

/// A section header's fields this reads.
struct Section {
    kind: u32,
    offset: u64,
    size: u64,
    link: u32,
}

/// The functions in `image`'s `.symtab`; none when it isn't a 64-bit little-endian ELF file or
/// has no symbol table.
pub(super) fn functions(image: &mut impl Image) -> Option<Vec<Function>> {
    let header = image.bytes(0, HEADER)?;
    if header.get(4..6)? != [CLASS_64, LITTLE_ENDIAN] {
        return None;
    }
    let sections = sections(image, &header)?;
    let symtab = sections.iter().find(|section| section.kind == SYMTAB)?;
    let strtab = sections.get(usize::try_from(symtab.link).ok()?)?;
    let symbols = image.bytes(symtab.offset, symtab.size)?;
    let strings = image.bytes(strtab.offset, strtab.size)?;
    Some(
        symbols
            .chunks_exact(SYMBOL)
            .filter_map(|symbol| function(symbol, &strings))
            .collect(),
    )
}

/// The section headers, from where the header says they are.
fn sections(image: &mut impl Image, header: &[u8]) -> Option<Vec<Section>> {
    let offset = u64_at(header, 0x28)?;
    let count = u16_at(header, 0x3c)?;
    let table = image.bytes(offset, u64::from(count) * SECTION as u64)?;
    table
        .chunks_exact(SECTION)
        .map(|section| {
            Some(Section {
                kind: u32_at(section, 4)?,
                offset: u64_at(section, 0x18)?,
                size: u64_at(section, 0x20)?,
                link: u32_at(section, 0x28)?,
            })
        })
        .collect()
}

/// The function `symbol` is, named from `strings`; none when it's another kind of symbol, or
/// undefined here.
fn function(symbol: &[u8], strings: &[u8]) -> Option<Function> {
    let defined = u16_at(symbol, 6)? != 0;
    if symbol[4] & 0xf != FUNCTION || !defined {
        return None;
    }
    let start = u64_at(symbol, 8)?;
    Some(Function {
        start,
        end: start.saturating_add(u64_at(symbol, 16)?),
        name: name_at(strings, usize::try_from(u32_at(symbol, 0)?).ok()?)?,
    })
}
