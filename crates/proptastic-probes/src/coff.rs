//! The bounds of the counters' and the PC table's sections on Windows MSVC, which link.exe doesn't
//! make. The instrumented code's constructors name `__start___sancov_cntrs` and its three
//! siblings, which ELF linkers and ld64 make for a section; link.exe makes none, and fails every
//! instrumented binary without them (RS2).
//!
//! It does sort a section's parts named `name$suffix` by their suffix. So, as compiler-rt's runtime
//! does, a marker goes before (`$A`) and after (`$Z`) the compiler's `$M` parts. LLVM skips the
//! start marker's 8 bytes, so each is a `u64`. The counters' markers are `static mut`, so their
//! section is writable, as the counters' is; nothing reads or writes either.

#![expect(
    non_upper_case_globals,
    reason = "the names are the symbols the instrumented code refers to"
)]
#![expect(
    unsafe_code,
    reason = "the markers are placed by symbol and section, which only the linker can check"
)]

#[unsafe(no_mangle)]
#[unsafe(link_section = ".SCOV$CA")]
static mut __start___sancov_cntrs: u64 = 0;

#[unsafe(no_mangle)]
#[unsafe(link_section = ".SCOV$CZ")]
static mut __stop___sancov_cntrs: u64 = 0;

#[unsafe(no_mangle)]
#[unsafe(link_section = ".SCOVP$A")]
static __start___sancov_pcs: u64 = 0;

#[unsafe(no_mangle)]
#[unsafe(link_section = ".SCOVP$Z")]
static __stop___sancov_pcs: u64 = 0;
