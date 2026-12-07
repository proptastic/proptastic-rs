//! Writes each input a property is given, one hex line each, to the file `CODEC_TRACE` names: a
//! crate apart from the one searched, so a search's coverage never counts it.

use std::fmt::Write as _;
use std::io::Write as _;
use std::sync::{Mutex, OnceLock};

/// Writes `bytes` to the trace, when there is one.
pub fn traced(bytes: &[u8]) {
    static TRACE: OnceLock<Option<Mutex<std::fs::File>>> = OnceLock::new();
    let trace = TRACE.get_or_init(|| {
        let path = std::env::var_os("CODEC_TRACE")?;
        Some(Mutex::new(std::fs::File::create(path).ok()?))
    });
    if let Some(file) = trace {
        let mut line = String::with_capacity(bytes.len() * 2 + 1);
        for byte in bytes {
            let _ = write!(line, "{byte:02x}");
        }
        line.push('\n');
        let _ = file.lock().map(|mut file| file.write_all(line.as_bytes()));
    }
}
