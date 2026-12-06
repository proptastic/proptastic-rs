//! `PROPTASTIC_LOG`: a tab-separated line appended to a file for each property run, for a measuring
//! run to read, as Java's `Runner` writes it. A line that can't be written never fails a test.

use std::io::Write;
use std::path::Path;

/// One property's run, as its line says it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Line<'a> {
    /// The property's class and signature, as its manifest's line says them.
    pub class: &'a str,
    pub signature: &'a str,
    /// Whether failing inputs are added to the corpus, as on a mutant's run.
    pub recording: bool,
    /// `passed`, `budget` for a pass whose budget ran out first, or `failed`.
    pub outcome: &'a str,
    /// The tries that passed, or the tries up to the one that failed, that one included.
    pub tries: u64,
    /// How many of them were corpus entries.
    pub from_corpus: u32,
    /// Where the failing try came from, `corpus:<entry>`, `every`, `targeted` or `random`; `-` for
    /// a pass.
    pub by: &'a str,
    pub micros: u64,
    /// The corpus's key, how many entries it had, and how many of them were stale.
    pub key: &'a str,
    pub entries: usize,
    pub stale: usize,
}

impl Line<'_> {
    /// The line, its fields between tabs, with its line break.
    pub(crate) fn text(&self) -> String {
        let fields = [
            self.class.to_string(),
            self.signature.to_string(),
            (if self.recording { "recording" } else { "-" }).to_string(),
            self.outcome.to_string(),
            self.tries.to_string(),
            self.from_corpus.to_string(),
            self.by.to_string(),
            self.micros.to_string(),
            self.key.to_string(),
            self.entries.to_string(),
            self.stale.to_string(),
        ];
        format!("{}\n", fields.join("\t"))
    }
}

/// Appends `line` to `file`, made if it isn't there; whether it was written.
pub(crate) fn append(file: &Path, line: &Line<'_>) -> bool {
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(file)
        .and_then(|mut opened| opened.write_all(line.text().as_bytes()))
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line() -> Line<'static> {
        Line {
            class: "shop cart::tests",
            signature: "total",
            recording: false,
            outcome: "passed",
            tries: 100,
            from_corpus: 2,
            by: "-",
            micros: 1234,
            key: "shop cart::tests::total",
            entries: 3,
            stale: 1,
        }
    }

    #[test]
    fn a_line_is_its_fields_between_tabs() {
        assert_eq!(
            line().text(),
            "shop cart::tests\ttotal\t-\tpassed\t100\t2\t-\t1234\tshop cart::tests::total\t3\t1\n"
        );
        let failed = Line {
            recording: true,
            outcome: "failed",
            by: "corpus:0123456789abcdef",
            ..line()
        };
        assert_eq!(
            failed.text(),
            "shop cart::tests\ttotal\trecording\tfailed\t100\t2\tcorpus:0123456789abcdef\t1234\t\
             shop cart::tests::total\t3\t1\n"
        );
    }

    #[test]
    fn each_run_appends_its_line() {
        let dir = std::env::temp_dir().join(format!("proptastic-log-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("runs.tsv");
        assert!(append(&file, &line()));
        assert!(append(&file, &line()));
        let written = std::fs::read_to_string(&file).unwrap();
        assert_eq!(written, line().text().repeat(2));
        assert!(!append(&dir.join("missing").join("runs.tsv"), &line()));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
