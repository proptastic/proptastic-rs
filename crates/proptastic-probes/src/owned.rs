//! Which probes are of code the person can act on (decision 165): a branch count is never of
//! proptastic's own code.
//!
//! The wrapper leaves proptastic's crates out of the build's coverage, but the engine is generic,
//! so it's compiled into the crate under test once for each property, and instrumented with it;
//! so is std's code compiled for proptastic's types, as the drop glue of its futures. Stable rustc
//! can't leave either out at build time, so each entry of the PC table is told apart by the
//! function that holds it, read from the binary's symbol table ([`Symbols`]): the entry is
//! proptastic's when the function's mangled path names one of proptastic's crates anywhere, as
//! its own path or in the types it was compiled for. std's code compiled for the crate's own
//! types, or std's, still counts.
//!
//! Where the binary's symbols can't be read, a Windows binary among them, every probe counts,
//! and [`attributable`] says so, so the count is said to be the test binary's.

use std::path::Path;
use std::sync::OnceLock;

use crate::counters::Pc;
use crate::symbols::Symbols;
use crate::wrapper;

/// A function every instrumented binary has, as it links these callbacks, by its symbol's name:
/// where it is now, less where the symbol table says, is where the binary was loaded.
const ANCHOR: &str = "__sanitizer_cov_pcs_init";

/// Whether the function whose mangled name is `symbol` is proptastic's, in the v0 mangling the
/// wrapper builds with: its path, or a type it was compiled for, is in one of proptastic's crates.
/// A name in the legacy mangling is proptastic's when its path starts in one, as it names no
/// types.
pub fn is_proptastics(symbol: &str) -> bool {
    if let Some(v0) = symbol.strip_prefix("_R") {
        return v0
            .match_indices('C')
            .filter_map(|(at, _)| crate_root(&v0[at + 1..]))
            .any(wrapper::is_proptastic);
    }
    symbol
        .strip_prefix("_ZN")
        .and_then(identifier)
        .is_some_and(wrapper::is_proptastic)
}

/// The crate's name in a v0 crate root, `C`, then a disambiguator, `s` and base-62 digits up to
/// `_`, if there is one, then its name; none when what follows the `C` isn't one.
fn crate_root(after_c: &str) -> Option<&str> {
    let name = match after_c.strip_prefix('s') {
        Some(disambiguated) => disambiguated.split_once('_')?.1,
        None => after_c,
    };
    identifier(name)
}

/// The identifier at the start of `text`: its length in decimal, then that many bytes. One that
/// starts with a digit or `_` has a `_` before it, which is kept, as no crate of proptastic's
/// starts so.
fn identifier(text: &str) -> Option<&str> {
    let digits = text.bytes().take_while(u8::is_ascii_digit).count();
    let len: usize = text[..digits].parse().ok()?;
    text[digits..].get(..len)
}

/// For each of `pcs`, whether its branch counts: not dropped by the linker, and not in a function
/// of proptastic's in `symbols`, the binary loaded `bias` past where its symbols say.
pub(crate) fn counted(pcs: &[Pc], symbols: &Symbols, bias: u64) -> Vec<bool> {
    pcs.iter()
        .map(|pc| {
            let address = (pc.address as u64).wrapping_sub(bias);
            !pc.dropped() && !symbols.holding(address).is_some_and(is_proptastics)
        })
        .collect()
}

/// For each entry of this process's PC table, whether its branch counts; none where the binary's
/// symbols can't be read, and every probe counts. Read once, as the table is handed over before
/// `main`.
pub(crate) fn owned() -> Option<&'static [bool]> {
    static OWNED: OnceLock<Option<Vec<bool>>> = OnceLock::new();
    OWNED
        .get_or_init(|| {
            let here = crate::callbacks::__sanitizer_cov_pcs_init as *const () as usize as u64;
            std::env::current_exe()
                .ok()
                .and_then(|binary| owned_in(&binary, &crate::pc_table(), here))
        })
        .as_deref()
}

/// For each of `pcs`, whether its branch counts, in the binary at `binary`, whose callback
/// [`ANCHOR`] is at `here`; none when its symbols can't be read, or don't have the callback.
fn owned_in(binary: &Path, pcs: &[Pc], here: u64) -> Option<Vec<bool>> {
    let symbols = Symbols::read(binary)?;
    let bias = here.wrapping_sub(symbols.address(ANCHOR)?);
    Some(counted(pcs, &symbols, bias))
}

/// Whether the test binary at `binary` can tell its branches from proptastic's: whether its
/// symbol table can be read, and has the probes' callbacks to place it by. Where it can't, a
/// count of its branches is every probe's, and is said to be the test binary's.
pub fn attributable(binary: &Path) -> bool {
    Symbols::read(binary).is_some_and(|symbols| symbols.address(ANCHOR).is_some())
}

#[cfg(test)]
mod tests;
