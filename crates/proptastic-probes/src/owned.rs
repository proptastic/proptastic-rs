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
//!
//! A search is guided by fewer: the branches that count, less those of core's checks of a
//! pointer's alignment, or of whether two ranges overlap, which a debug build compiles into the
//! crate under test ([`checks_addresses`]). They branch on where the process's memory falls, which
//! a path or a setting of another length moves, so guided by them the same seed would search
//! another way. proptastic's own code guides it no more than it counts.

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

/// Whether the function whose mangled name is `symbol` is one of core's checks of a pointer, its
/// alignment or whether two ranges overlap: `core::ub_checks`, and the `precondition_check` of an
/// unsafe function such as `slice::from_raw_parts`, which a debug build compiles into the crate
/// that calls it. They compare addresses, so they branch on where memory falls.
pub fn checks_addresses(symbol: &str) -> bool {
    symbol.contains("4core")
        && (symbol.contains("9ub_checks") || symbol.contains("18precondition_check"))
}

/// Which branches of the PC table count, and which of those guide a search.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Owned {
    pub(crate) counted: Vec<bool>,
    pub(crate) guides: Vec<bool>,
}

/// For each of `pcs`, whether its branch counts: not dropped by the linker, and not in a function
/// of proptastic's in `symbols`, the binary loaded `bias` past where its symbols say; and whether
/// it guides a search: it counts, and isn't in a check of an address.
pub(crate) fn counted(pcs: &[Pc], symbols: &Symbols, bias: u64) -> Owned {
    let (counted, guides) = pcs
        .iter()
        .map(|pc| {
            let address = (pc.address as u64).wrapping_sub(bias);
            let holder = symbols.holding(address);
            let counts = !pc.dropped() && !holder.is_some_and(is_proptastics);
            (counts, counts && !holder.is_some_and(checks_addresses))
        })
        .unzip();
    Owned { counted, guides }
}

/// For each entry of this process's PC table, whether its branch counts, and whether it guides a
/// search; none where the binary's symbols can't be read, and every probe counts and guides. Read
/// once, as the table is handed over before `main`.
fn read() -> Option<&'static Owned> {
    static OWNED: OnceLock<Option<Owned>> = OnceLock::new();
    OWNED
        .get_or_init(|| {
            let here = crate::callbacks::__sanitizer_cov_pcs_init as *const () as usize as u64;
            std::env::current_exe()
                .ok()
                .and_then(|binary| owned_in(&binary, &crate::pc_table(), here))
        })
        .as_ref()
}

/// For each entry of this process's PC table, whether its branch counts; none where every probe
/// counts.
pub(crate) fn owned() -> Option<&'static [bool]> {
    read().map(|owned| owned.counted.as_slice())
}

/// For each entry of this process's PC table, whether its branch guides a search; none where every
/// probe does.
pub(crate) fn guides() -> Option<&'static [bool]> {
    read().map(|owned| owned.guides.as_slice())
}

/// For each of `pcs`, whether its branch counts and guides, in the binary at `binary`, whose
/// callback [`ANCHOR`] is at `here`; none when its symbols can't be read, or don't have the
/// callback.
fn owned_in(binary: &Path, pcs: &[Pc], here: u64) -> Option<Owned> {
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
