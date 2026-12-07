//! Each profile's rules, as the contract's `paths.profiles` has them (decision 120): the separator
//! its paths are joined with, the other one, which it draws inside a name, the hostile names it
//! draws, simplest first, and its edges, the paths that broke real tools.

use super::PathProfile;
use super::hazards::Hazard::{
    self, Device, DotDot, GitCase, GitIgnorable, GitShort, Long, Normalization, Separators,
    Trailing,
};

/// A profile's rules.
#[derive(Debug)]
pub(super) struct Rules {
    /// What its paths are joined with.
    pub(super) separator: &'static str,
    /// The separator it doesn't join with, which it draws inside a name.
    pub(super) other: &'static str,
    /// The hostile names it draws, the first the simplest.
    pub(super) hazards: &'static [Hazard],
    /// Its edges, each a path its plain draw reaches.
    pub(super) edges: &'static [&'static str],
}

/// POSIX's rules: case and ignorable code points for macOS, whose file systems are POSIX's.
static POSIX: Rules = Rules {
    separator: "/",
    other: "\\",
    hazards: &[
        DotDot,
        GitCase,
        GitIgnorable,
        Normalization,
        Separators,
        Long,
    ],
    edges: &[
        "..",
        "../../etc/passwd",
        ".Git/config",
        ".GIT/config",
        ".g\u{200C}it/config",
        "\u{FEFF}.git/config",
        "cafe\u{301}",
    ],
};

/// Windows's rules: case, short names, devices and trailing dots and spaces, for NTFS.
static WINDOWS: Rules = Rules {
    separator: "\\",
    other: "/",
    hazards: &[
        DotDot,
        GitCase,
        GitShort,
        Device,
        Trailing,
        Normalization,
        Separators,
        Long,
    ],
    edges: &[
        "..",
        "..\\..\\windows\\win.ini",
        ".Git\\config",
        "git~1\\config",
        "GIT~1\\config",
        ".git.\\config",
        ".git \\config",
        "CON",
        "con.txt",
        "NUL",
        "COM1",
        "LPT1.txt",
    ],
};

/// Every hostile name either system has, joined as POSIX joins them.
static PORTABLE: Rules = Rules {
    separator: "/",
    other: "\\",
    hazards: &[
        DotDot,
        GitCase,
        GitIgnorable,
        GitShort,
        Device,
        Trailing,
        Normalization,
        Separators,
        Long,
    ],
    edges: &[
        "..",
        "../../etc/passwd",
        ".Git/config",
        ".g\u{200C}it/config",
        "git~1/config",
        ".git./config",
        "CON",
        "aux.txt",
        "COM1",
        "cafe\u{301}",
    ],
};

impl Rules {
    /// The rules of `profile`.
    pub(super) fn of(profile: PathProfile) -> &'static Self {
        match profile {
            PathProfile::Posix => &POSIX,
            PathProfile::Windows => &WINDOWS,
            PathProfile::Portable => &PORTABLE,
        }
    }
}
