//! How fuzz shows it's searching, on stderr: a line drawn again in place on a terminal, a counter
//! or a bar when `--for` gives an end; a heartbeat line now and then where there's no terminal,
//! so a CI log shows the job is alive; or nothing, with `--progress=none`.

use std::io::Write as _;
use std::time::{Duration, Instant};

use tastic_output::{glyphs, progress};

use crate::Environment;
use crate::summary::thousands;

/// How the search shows it's going.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    /// A line drawn again in place, with a bar when there's an end.
    Bar,
    /// A line drawn again in place.
    Counter,
    /// A line every so often, for a log.
    Heartbeat(Duration),
    None,
}

impl Style {
    /// The style `--progress` or `PROPTASTIC_PROGRESS` asks for, `auto` by default: on a terminal
    /// that isn't `dumb`, a bar; elsewhere, a heartbeat every `PROPTASTIC_HEARTBEAT`, 30s unless
    /// it's set, or none for `0`.
    pub fn asked(given: Option<&str>, environment: &Environment) -> Style {
        let asked = given.or_else(|| environment.get("PROPTASTIC_PROGRESS"));
        let terminal = stderr_is_terminal() && environment.get("TERM") != Some("dumb");
        let heartbeat = match environment.get("PROPTASTIC_HEARTBEAT") {
            Some("0") => None,
            Some(every) => Some(super::duration(every)),
            None => Some(progress::HEARTBEAT),
        };
        match (asked, terminal) {
            (Some("none"), _) => Style::None,
            (Some("bar"), true) => Style::Bar,
            (Some("counter"), true) => Style::Counter,
            (_, true) => Style::Bar,
            (_, false) => heartbeat.map_or(Style::None, Style::Heartbeat),
        }
    }
}

fn stderr_is_terminal() -> bool {
    use std::io::IsTerminal as _;
    std::io::stderr().is_terminal()
}

/// What the line says: how long, how many tries, the branches reached of loaded when the search
/// is guided, and what's searched now.
#[derive(Debug, Clone, Default)]
pub struct Now {
    pub tries: u64,
    pub branches: Option<(u64, u64)>,
    pub kept: u64,
    pub searching: String,
}

/// The line on stderr, drawn as the style says.
pub struct Live {
    style: Style,
    /// Whether the terminal's tab shows the progress too (OSC 9;4).
    tab: bool,
    began: Instant,
    budget: Option<Duration>,
    last: Instant,
    frame: usize,
    drawn: bool,
    /// Where it's drawn: stderr, unless a test says.
    out: Box<dyn std::io::Write + Send>,
}

impl Live {
    pub fn new(style: Style, budget: Option<Duration>) -> Live {
        let now = Instant::now();
        Live {
            style,
            tab: false,
            began: now,
            budget,
            last: now,
            frame: 0,
            drawn: false,
            out: Box::new(std::io::stderr()),
        }
    }

    /// The same, drawn to `out`.
    pub fn drawn_to(self, out: Box<dyn std::io::Write + Send>) -> Live {
        Live { out, ..self }
    }

    /// Says `line` on a line of its own, the live line taken away first.
    pub fn say(&mut self, line: &str) {
        self.clear();
        let _ = writeln!(self.out, "{line}");
    }

    /// The progress shown in the terminal's tab too, where `tab` says the terminal draws it and
    /// the line is drawn in place.
    pub fn with_tab(mut self, tab: bool) -> Live {
        self.tab = tab && matches!(self.style, Style::Bar | Style::Counter);
        self
    }

    /// How long since the search began.
    pub fn elapsed(&self) -> Duration {
        self.began.elapsed()
    }

    /// Shows `now`, as often as the style draws.
    pub fn show(&mut self, now: &Now) {
        let line = self.line(now);
        match self.style {
            Style::None => {}
            Style::Heartbeat(every) => {
                if self.last.elapsed() >= every {
                    self.last = Instant::now();
                    let _ = writeln!(self.out, "fuzz: {line}");
                }
            }
            Style::Bar | Style::Counter => {
                self.frame = (self.frame + 1) % glyphs::SPINNER.len();
                let bar = match (self.style, self.budget) {
                    (Style::Bar, Some(budget)) => {
                        let done = self.elapsed().as_secs_f64() / budget.as_secs_f64().max(0.001);
                        format!("{} ", progress::bar(done, 20, false))
                    }
                    _ => String::new(),
                };
                let drawn = progress::fit(
                    &format!("{} {bar}{line}", glyphs::SPINNER[self.frame]),
                    columns(),
                );
                let tab = self.tab_drawn();
                let _ = write!(self.out, "\r\x1b[2K{drawn}{tab}");
                self.drawn = true;
            }
        }
    }

    /// Takes the line away, before the answer, and the tab's progress.
    pub fn clear(&mut self) {
        if self.drawn {
            let cleared = if self.tab {
                tastic_terminal::TAB_CLEARED
            } else {
                ""
            };
            let _ = write!(self.out, "\r\x1b[2K{cleared}");
            tastic_terminal::tab_shown(false);
            self.drawn = false;
        }
    }

    /// The tab's progress now: how much of `--for` has gone, or busy without an end.
    fn tab_drawn(&self) -> String {
        if !self.tab {
            return String::new();
        }
        tastic_terminal::tab_shown(true);
        match self.budget {
            Some(budget) => {
                let done = self.elapsed().as_secs_f64() / budget.as_secs_f64().max(0.001);
                #[expect(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "a share clamped to 0..=100 fits a byte"
                )]
                let percent = (done.clamp(0.0, 1.0) * 100.0).round() as u8;
                format!("\x1b]9;4;1;{percent}\x1b\\")
            }
            None => "\x1b]9;4;3;0\x1b\\".to_string(),
        }
    }

    fn line(&self, now: &Now) -> String {
        let mut parts = vec![
            format!("searching {}", elapsed(self.elapsed())),
            format!("{} tries", count(now.tries)),
        ];
        if let Some((reached, loaded)) = now.branches {
            parts.push(format!(
                "{} of {} branches",
                thousands(reached),
                thousands(loaded)
            ));
            parts.push(format!("{} kept", count(now.kept)));
        }
        if !now.searching.is_empty() {
            parts.push(now.searching.clone());
        }
        parts.join(" · ")
    }
}

/// Whether the terminal's tab draws progress: as `PROPTASTIC_TERM_PROGRESS` says, else Cargo's
/// variable, else what the terminal says of itself.
pub fn tab(environment: &Environment) -> bool {
    tastic_terminal::tab_progress_for("PROPTASTIC_TERM_PROGRESS", |name| {
        environment.get(name).map(str::to_string)
    })
}

/// The terminal's width, `COLUMNS`', else 100.
fn columns() -> usize {
    std::env::var("COLUMNS")
        .ok()
        .and_then(|columns| columns.parse().ok())
        .filter(|columns| *columns > 20)
        .unwrap_or(100)
}

/// `31m`, `1h12m`, `45s`, `2.5s`: how long, as a person says it.
pub fn elapsed(took: Duration) -> String {
    let seconds = took.as_secs();
    match seconds {
        0..10 => {
            let tenths = took.as_millis() / 100;
            format!("{}.{}s", tenths / 10, tenths % 10)
        }
        10..60 => format!("{seconds}s"),
        60..3600 => format!("{}m{}", seconds / 60, unit(seconds % 60, "s")),
        _ => format!("{}h{}", seconds / 3600, unit(seconds % 3600 / 60, "m")),
    }
}

fn unit(amount: u64, unit: &str) -> String {
    if amount == 0 {
        String::new()
    } else {
        format!("{amount:02}{unit}")
    }
}

/// A count as a person reads it at a glance: `1,204`, and from a million `2.1M`.
pub fn count(n: u64) -> String {
    if n < 1_000_000 {
        return thousands(n);
    }
    #[expect(
        clippy::cast_precision_loss,
        reason = "a glance at a count past a million needs one decimal, not every digit"
    )]
    let millions = n as f64 / 1_000_000.0;
    format!("{millions:.1}M")
}

/// What a [`Live`] drew, for a test to read.
#[cfg(test)]
#[derive(Clone, Default)]
pub(crate) struct Captured(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);

#[cfg(test)]
impl Captured {
    pub(crate) fn text(&self) -> String {
        let held = self.0.lock().map(|held| held.clone()).unwrap_or_default();
        String::from_utf8_lossy(&held).into_owned()
    }
}

#[cfg(test)]
impl std::io::Write for Captured {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if let Ok(mut held) = self.0.lock() {
            held.extend_from_slice(bytes);
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_is_said_as_a_person_says_it() {
        assert_eq!(elapsed(Duration::from_millis(2_540)), "2.5s");
        assert_eq!(elapsed(Duration::from_secs(45)), "45s");
        assert_eq!(elapsed(Duration::from_secs(31 * 60)), "31m");
        assert_eq!(elapsed(Duration::from_secs(61)), "1m01s");
        assert_eq!(elapsed(Duration::from_secs(3600 + 12 * 60)), "1h12m");
        assert_eq!(elapsed(Duration::from_secs(7200)), "2h");
    }

    #[test]
    fn a_count_past_a_million_is_short() {
        assert_eq!(count(1_204), "1,204");
        assert_eq!(count(2_100_000), "2.1M");
    }

    #[test]
    fn the_style_is_what_was_asked_where_it_can_be_drawn() {
        let quiet = Environment::with(&[]);
        assert_eq!(Style::asked(Some("none"), &quiet), Style::None);
        assert_eq!(
            Style::asked(None, &quiet),
            Style::Heartbeat(progress::HEARTBEAT)
        );
        let never = Environment::with(&[("PROPTASTIC_HEARTBEAT", "0")]);
        assert_eq!(Style::asked(Some("bar"), &never), Style::None);
        let often = Environment::with(&[("PROPTASTIC_HEARTBEAT", "5s")]);
        assert_eq!(
            Style::asked(None, &often),
            Style::Heartbeat(Duration::from_secs(5))
        );
        let iso = Environment::with(&[("PROPTASTIC_HEARTBEAT", "PT1M30S")]);
        assert_eq!(
            Style::asked(None, &iso),
            Style::Heartbeat(Duration::from_secs(90))
        );
    }

    #[test]
    fn the_line_says_tries_and_branches() {
        let live = Live::new(Style::None, None);
        let line = live.line(&Now {
            tries: 4_400,
            branches: Some((6, 9)),
            kept: 12,
            searching: "HeaderTest#reads".into(),
        });
        assert!(
            line.ends_with("4,400 tries · 6 of 9 branches · 12 kept · HeaderTest#reads"),
            "{line}"
        );
        let mut beat = Live::new(Style::Heartbeat(Duration::ZERO), None);
        beat.show(&Now::default());
        beat.clear();
        for (style, budget) in [
            (Style::Bar, Some(Duration::from_secs(10))),
            (Style::Bar, None),
            (Style::Counter, None),
        ] {
            let mut drawn = Live::new(style, budget).with_tab(true);
            drawn.show(&Now::default());
            assert!(drawn.drawn);
            drawn.clear();
            assert!(!drawn.drawn);
        }
        assert!(columns() > 20);
        assert!(tab(&Environment::with(&[(
            "PROPTASTIC_TERM_PROGRESS",
            "true"
        )])));
        assert!(!tab(&Environment::with(&[
            ("PROPTASTIC_TERM_PROGRESS", "false"),
            ("WT_SESSION", "1")
        ])));
        assert_eq!(
            Live::new(Style::Bar, Some(Duration::from_secs(1)))
                .with_tab(true)
                .tab_drawn(),
            "\x1b]9;4;1;0\x1b\\"
        );
        assert_eq!(Live::new(Style::None, None).with_tab(true).tab_drawn(), "");
    }

    #[test]
    fn the_line_is_drawn_where_its_told_and_a_line_said_on_its_own() {
        let beats = Captured::default();
        let mut beat =
            Live::new(Style::Heartbeat(Duration::ZERO), None).drawn_to(Box::new(beats.clone()));
        beat.show(&Now {
            tries: 3,
            ..Now::default()
        });
        beat.say("fuzz: first");
        assert!(
            beats.text().starts_with("fuzz: searching "),
            "{}",
            beats.text()
        );
        assert!(
            beats.text().ends_with(" · 3 tries\nfuzz: first\n"),
            "{}",
            beats.text()
        );
        let lines = Captured::default();
        let mut drawn = Live::new(Style::Counter, None).drawn_to(Box::new(lines.clone()));
        drawn.say("before");
        drawn.show(&Now::default());
        drawn.say("after");
        let text = lines.text();
        assert!(text.starts_with("before\n\r\x1b[2K"), "{text:?}");
        assert!(text.ends_with(" · 0 tries\r\x1b[2Kafter\n"), "{text:?}");
    }
}
