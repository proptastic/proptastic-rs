//! A binary's functions, read from its symbol table: where each starts and ends, and its name, so
//! a probe's address can be told the function that holds it (decision 165).
//!
//! Read by hand from the two formats a test binary built on Linux or macOS has: a 64-bit
//! little-endian ELF file's `.symtab`, and a 64-bit Mach-O file's `LC_SYMTAB`. Anything else, a
//! Windows binary among them, has none that can be read: [`Symbols::read`] is none, and the
//! branches counted are every probe's.

use std::io::{Read, Seek, SeekFrom};

mod elf;
mod macho;

/// A function: where it starts, where it ends, past its last byte, and its name as the symbol
/// table has it, mangled.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Function {
    pub start: u64,
    pub end: u64,
    pub name: String,
}

/// A binary's functions, by where they start.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Symbols {
    functions: Vec<Function>,
}

/// Where a binary's bytes are read from: a file, or bytes in memory in the tests.
pub(crate) trait Image {
    /// `len` bytes at `offset`; none when the image ends before them.
    fn bytes(&mut self, offset: u64, len: u64) -> Option<Vec<u8>>;
}

impl<T: Read + Seek> Image for T {
    fn bytes(&mut self, offset: u64, len: u64) -> Option<Vec<u8>> {
        self.seek(SeekFrom::Start(offset)).ok()?;
        let mut bytes = Vec::new();
        self.take(len).read_to_end(&mut bytes).ok()?;
        (bytes.len() as u64 == len).then_some(bytes)
    }
}

impl Symbols {
    /// The functions of the binary at `path`; none when it isn't a 64-bit little-endian ELF or
    /// Mach-O file with a symbol table.
    pub fn read(path: &std::path::Path) -> Option<Symbols> {
        let mut file = std::io::BufReader::new(std::fs::File::open(path).ok()?);
        Self::from_image(&mut file)
    }

    /// The functions of `image`, as [`read`](Self::read).
    pub(crate) fn from_image(image: &mut impl Image) -> Option<Symbols> {
        let magic = image.bytes(0, 4)?;
        let functions = match magic.as_slice() {
            elf::MAGIC => elf::functions(image)?,
            macho::MAGIC => macho::functions(image)?,
            _ => return None,
        };
        Some(Self::new(functions))
    }

    /// `functions`, sorted by where they start.
    pub(crate) fn new(mut functions: Vec<Function>) -> Symbols {
        functions.sort_by_key(|function| function.start);
        Symbols { functions }
    }

    /// Where the function `name` starts; none when the binary has none of that name.
    pub fn address(&self, name: &str) -> Option<u64> {
        self.functions
            .iter()
            .find(|function| function.name == name)
            .map(|function| function.start)
    }

    /// The name of the function that holds `address`; none when none does.
    pub fn holding(&self, address: u64) -> Option<&str> {
        let after = self
            .functions
            .partition_point(|function| function.start <= address);
        let function = &self.functions[after.checked_sub(1)?];
        (address < function.end).then_some(function.name.as_str())
    }
}

/// The `N` bytes at `at` in `bytes`, which the caller has checked are there: a header read whole,
/// or an entry of a table read in entries of its length.
fn bytes_at<const N: usize>(bytes: &[u8], at: usize) -> [u8; N] {
    let mut read = [0; N];
    read.copy_from_slice(&bytes[at..at + N]);
    read
}

/// A little-endian `u16` at `at` in `bytes`, as [`bytes_at`].
fn u16_at(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes(bytes_at(bytes, at))
}

/// A little-endian `u32` at `at` in `bytes`, as [`bytes_at`].
fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes_at(bytes, at))
}

/// A little-endian `u64` at `at` in `bytes`, as [`bytes_at`].
fn u64_at(bytes: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(bytes_at(bytes, at))
}

/// The name at `at` in a string table: its bytes up to the first 0.
fn name_at(strings: &[u8], at: usize) -> Option<String> {
    let rest = strings.get(at..)?;
    let len = rest.iter().position(|&byte| byte == 0)?;
    Some(String::from_utf8_lossy(&rest[..len]).into_owned())
}

#[cfg(test)]
mod tests;
