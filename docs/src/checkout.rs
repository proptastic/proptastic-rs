//! "Formats": a checkout that refuses to write into `.git`, comparing names exactly, as Git did
//! before CVE-2014-9390.

// snippet: checkout-accepts
/// Whether a checkout writes `path`: anywhere but into `.git`.
pub fn accepts(path: &str) -> bool {
    path.split('/').all(|name| name != ".git")
}
// end snippet
