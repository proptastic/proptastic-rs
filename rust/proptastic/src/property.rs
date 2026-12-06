//! The chain: `for_all(domain)`, then `.example`, `.examples`, `.via`,
//! `.tries`, `.seed`, and `.check`, which runs the property now.
//!
//! Every function between `check` and the final `panic` is
//! `#[track_caller]`, with no closure or trait object on that path, so
//! libtest's `panicked at` names the user's `.check(` call.

use std::any::Any as Payload;
use std::cell::{Cell, RefCell};
use std::panic::{self, AssertUnwindSafe, Location};
use std::path::{Path, PathBuf};
use std::sync::Once;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use crate::names::{self, Names};
use crate::report::{self, Block, Fact, Kind, Style};
use crate::shrink::shrink;
use crate::source::{Choice, SplitMix64};
use crate::{Domain, IntoDomain, Source, SourceForm};

/// Random tries when `.tries(n)` doesn't say.
pub const DEFAULT_TRIES: u32 = 100;
const SHRINK_BUDGET: u32 = 5_000;

/// Starts a property over one domain, or over a tuple of them for several
/// draws: `for_all((integers::<i64>(), 1..=10))`.
pub fn for_all<T, D: IntoDomain<T>>(domain: D) -> Property<T, D::Domain> {
    Property {
        domain: domain.into_domain(),
        examples: Vec::new(),
        tries: DEFAULT_TRIES,
        seed: None,
    }
}

/// A property under construction. Nothing runs until `.check`.
#[must_use = "a property runs only when you call .check(…)"]
pub struct Property<T, D> {
    domain: D,
    examples: Vec<Example<T>>,
    tries: u32,
    seed: Option<u64>,
}

struct Example<T> {
    value: T,
    via: Option<String>,
}

/// How a run reports, read from the environment once per property.
#[derive(Clone, Debug)]
struct Settings {
    style: Style,
    agent: bool,
    statistics: bool,
    shrink: bool,
    /// Whether a failure saves its event under `target/proptastic/`.
    /// mutastic turns this off with `PROPTASTIC_EVENTS=0`, so a mutant's run
    /// doesn't overwrite the person's events.
    events: bool,
    seed: Option<String>,
}

impl Settings {
    fn from_env() -> Self {
        Self {
            style: Style::from_env(),
            agent: report::agent_on(),
            statistics: matches!(
                report::env("PROPTASTIC_STATISTICS").as_deref(),
                Some("on" | "1" | "true")
            ),
            shrink: switched_on(report::env("PROPTASTIC_SHRINK").as_deref()),
            events: switched_on(report::env("PROPTASTIC_EVENTS").as_deref()),
            seed: report::env("PROPTASTIC_SEED"),
        }
    }
}

impl<T, D: Domain<T>> Property<T, D> {
    /// Pins one input. Examples run first, in order, don't count towards
    /// the tries and never shrink. Several draws pin a tuple: `.example((0, 1))`.
    pub fn example(mut self, value: T) -> Self {
        self.examples.push(Example { value, via: None });
        self
    }

    /// Pins each input in `values`, as `.example` does.
    pub fn examples(mut self, values: impl IntoIterator<Item = T>) -> Self {
        let pinned = values.into_iter().map(|value| Example { value, via: None });
        self.examples.extend(pinned);
        self
    }

    /// Says where the last example came from. It changes nothing at run
    /// time; a failure names it. The `mutastic:` prefix is reserved.
    pub fn via(mut self, provenance: impl Into<String>) -> Self {
        let last = self
            .examples
            .last_mut()
            .expect(".via(…) follows an .example(…)");
        last.via = Some(provenance.into());
        self
    }

    /// Random tries to run, after the examples. The default is 100.
    pub fn tries(self, n: u32) -> Self {
        Self { tries: n, ..self }
    }

    /// The seed, written in the code. It beats `PROPTASTIC_SEED`.
    pub fn seed(self, n: u64) -> Self {
        Self {
            seed: Some(n),
            ..self
        }
    }

    /// Runs the property now: the examples, then the random tries. On a
    /// failure it shrinks the input and panics with the user's own message,
    /// a blank line, and the report.
    #[track_caller]
    pub fn check(self, test: impl Fn(T))
    where
        T: SourceForm,
    {
        self.check_with(Settings::from_env(), test);
    }

    #[track_caller]
    fn check_with(self, settings: Settings, test: impl Fn(T))
    where
        T: SourceForm,
    {
        install_quiet_hook();
        let location = Location::caller();
        let host = Host::detect(location);
        let seed = match (self.seed, &settings.seed) {
            (Some(seed), _) => seed,
            (None, Some(text)) => match parse_seed(text) {
                Some(seed) => seed,
                None => panic!("{}", report::bad_seed(text.trim(), &host.command())),
            },
            (None, None) => fresh_seed(),
        };
        let run = Run {
            name: test_name(),
            host,
            location,
            seed,
            seed_in_code: self.seed.is_some(),
            settings,
            started: Instant::now(),
        };
        run.examples(self.examples, &test);
        run.tries(&self.domain, self.tries, &test);
    }
}

/// Where the test lives, for the `rerun` command and the `saved` file.
#[derive(Clone, Debug)]
struct Host {
    /// libtest's path for the test: `tests::sort_keeps_size`.
    path: String,
    /// `--test showcase`, or `-p demo --lib`.
    target: Option<String>,
    /// The folder under `target/proptastic/`: the test target's name.
    folder: String,
}

impl Host {
    fn detect(location: &Location<'_>) -> Self {
        let path = std::thread::current()
            .name()
            .filter(|n| *n != "main")
            .unwrap_or("property")
            .to_string();
        let file = Path::new(location.file());
        let parts: Vec<&str> = file.iter().filter_map(|p| p.to_str()).collect();
        let package = report::env("CARGO_PKG_NAME");
        let (target, folder) = match parts.iter().rposition(|p| *p == "tests") {
            Some(i) if i + 1 < parts.len() => {
                let name = if i + 2 == parts.len() {
                    file.file_stem().and_then(|s| s.to_str()).unwrap_or("tests")
                } else {
                    parts[i + 1]
                };
                (Some(format!("--test {name}")), name.to_string())
            }
            _ if parts.contains(&"src") => {
                let package = package.unwrap_or_else(|| "lib".into());
                (Some(format!("-p {package} --lib")), package)
            }
            _ => (None, package.unwrap_or_else(|| "tests".into())),
        };
        Self {
            path,
            target,
            folder,
        }
    }

    /// `cargo test --test showcase sort_keeps_size`.
    fn command(&self) -> String {
        match &self.target {
            Some(target) => format!("cargo test {target} {}", self.path),
            None => format!("cargo test {}", self.path),
        }
    }

    /// `target/proptastic/<target>/<test path>.json`, and how to show it.
    fn saved(&self) -> (PathBuf, String) {
        let file = format!("{}/{}.json", self.folder, self.path.replace("::", "/"));
        if let Some(dir) = report::env("CARGO_TARGET_DIR") {
            let path = Path::new(&dir).join("proptastic").join(&file);
            let shown = path.display().to_string();
            return (path, shown);
        }
        let target = std::env::current_exe()
            .ok()
            .and_then(|exe| {
                exe.ancestors()
                    .find(|a| a.file_name().is_some_and(|n| n == "target"))
                    .map(Path::to_path_buf)
            })
            .unwrap_or_else(|| PathBuf::from("target"));
        (
            target.join("proptastic").join(&file),
            format!("target/proptastic/{file}"),
        )
    }
}

/// The user's panic in a try: its message and where it was raised.
#[derive(Clone, Debug, Default)]
struct Failure {
    message: String,
    at: Option<(String, u32, u32)>,
}

impl Failure {
    fn at(&self) -> Option<String> {
        self.at.as_ref().map(|(f, l, c)| format!("{f}:{l}:{c}"))
    }
}

/// The counterexample as text, for the line, the stacked layout and the
/// event: `(name, value)` per draw.
struct Shown {
    line: String,
    stacked: String,
    values: Vec<(Option<String>, String)>,
}

struct Run {
    name: String,
    host: Host,
    location: &'static Location<'static>,
    seed: u64,
    seed_in_code: bool,
    settings: Settings,
    started: Instant,
}

/// What kind of failure the block reports.
enum Verdict {
    Example { index: usize, count: usize },
    Tries { tries: u32, shrunk: bool },
    Flaky { at: u32 },
}

impl Run {
    #[track_caller]
    fn examples<T: SourceForm>(&self, examples: Vec<Example<T>>, test: &impl Fn(T)) {
        let count = examples.len();
        for (index, Example { value, via }) in examples.into_iter().enumerate() {
            let shown = self.describe(&value);
            match run_once(|| test(value)) {
                Outcome::Fail(failure) => {
                    let context = via.map(|via| format!("(via {via:?})"));
                    let verdict = Verdict::Example {
                        index: index + 1,
                        count,
                    };
                    self.finish(verdict, context, &shown, None, &failure, &[], 0, 0);
                }
                Outcome::Error(message) => panic!("{message}"),
                Outcome::Pass(_) | Outcome::Discard => {}
            }
        }
    }

    #[track_caller]
    fn tries<T: SourceForm>(&self, domain: &impl Domain<T>, tries: u32, test: &impl Fn(T)) {
        let mut stream = SplitMix64::new(self.seed ^ fnv1a(test_key(&self.name)));
        let (mut passed, mut discarded) = (0u32, 0u32);
        let mut labels: Vec<(String, u32)> = Vec::new();
        while passed < tries {
            let mut source = Source::random(stream.next_u64());
            match run_once(|| test(source.draw(domain))) {
                Outcome::Pass(seen) => {
                    passed += 1;
                    for label in seen {
                        match labels.iter_mut().find(|(l, _)| *l == label) {
                            Some((_, count)) => *count += 1,
                            None => labels.push((label, 1)),
                        }
                    }
                }
                Outcome::Discard => {
                    discarded += 1;
                    if discarded > tries.saturating_mul(10).max(100) {
                        panic!("{}", report::gave_up(&self.name, passed, discarded));
                    }
                }
                Outcome::Error(message) => panic!("{message}"),
                Outcome::Fail(first) => self.shrunk(
                    domain,
                    test,
                    passed + 1,
                    discarded,
                    &labels,
                    source.into_choices(),
                    first,
                ),
            }
        }
        if self.settings.statistics {
            let style = self.settings.style;
            println!(
                "{}",
                report::passed(&self.name, passed, discarded, &labels, style)
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    #[track_caller]
    fn shrunk<T: SourceForm>(
        &self,
        domain: &impl Domain<T>,
        test: &impl Fn(T),
        tries: u32,
        discarded: u32,
        labels: &[(String, u32)],
        first: Vec<Choice>,
        first_failure: Failure,
    ) -> ! {
        let replay = |values: &[u64]| {
            let mut source = Source::replay(values);
            let outcome = run_once(|| test(source.draw(domain)));
            (outcome, source.into_choices())
        };
        let first_values: Vec<u64> = first.iter().map(|c| c.value).collect();
        // A failure that passes on its own input chases noise: report it
        // as flaky, unshrunk.
        if !matches!(replay(&first_values).0, Outcome::Fail(_)) {
            let value = Source::replay(&first_values).draw(domain);
            let shown = self.describe(&value);
            let pin = pin_line(&value, self.seed);
            let verdict = Verdict::Flaky { at: tries };
            let context = Some(format!("(seed {:#x})", self.seed));
            self.finish(
                verdict,
                context,
                &shown,
                Some(pin),
                &first_failure,
                labels,
                discarded,
                0,
            );
        }
        let (choices, steps) = if self.settings.shrink {
            let shrunk = shrink(first, SHRINK_BUDGET, |candidate| match replay(candidate) {
                (Outcome::Fail(_), used) => Some(used),
                _ => None,
            });
            (shrunk.choices, shrunk.steps)
        } else {
            (first, 0)
        };
        let values: Vec<u64> = choices.iter().map(|c| c.value).collect();
        let value = Source::replay(&values).draw(domain);
        let failure = match replay(&values).0 {
            Outcome::Fail(failure) => failure,
            _ => first_failure,
        };
        let shown = self.describe(&value);
        let pin = pin_line(&value, self.seed);
        let verdict = Verdict::Tries {
            tries,
            shrunk: self.settings.shrink,
        };
        let context = Some(format!("(seed {:#x})", self.seed));
        self.finish(
            verdict,
            context,
            &shown,
            Some(pin),
            &failure,
            labels,
            discarded,
            steps,
        )
    }

    /// Builds the block, saves the event, and panics with the user's
    /// message, a blank line, and the block.
    #[allow(clippy::too_many_arguments)]
    #[track_caller]
    fn finish(
        &self,
        verdict: Verdict,
        context: Option<String>,
        shown: &Shown,
        pin: Option<String>,
        failure: &Failure,
        labels: &[(String, u32)],
        discarded: u32,
        steps: u32,
    ) -> ! {
        let (what, key, agent_verdict) = match verdict {
            Verdict::Example { index, count } => (
                format!(" on example {index} of {count}"),
                "counterexample",
                format!("a pinned example failed · example {index} of {count}"),
            ),
            Verdict::Tries { tries, shrunk } => (
                format!(" after {}", report::tries(tries)),
                if shrunk {
                    "shrunk counterexample"
                } else {
                    "counterexample"
                },
                format!(
                    "a property failed after {} · seed {:#x}",
                    report::tries(tries),
                    self.seed
                ),
            ),
            Verdict::Flaky { at } => (
                format!(" on try {at}, then passed when that input ran again"),
                "counterexample",
                format!(
                    "a property failed, then passed on the same input · seed {:#x}",
                    self.seed
                ),
            ),
        };
        let is_example = matches!(verdict, Verdict::Example { .. });
        let flaky = matches!(verdict, Verdict::Flaky { .. });
        let shrunk = matches!(verdict, Verdict::Tries { shrunk: true, .. });
        let tries = match verdict {
            Verdict::Tries { tries, .. } => tries,
            Verdict::Flaky { at } => at,
            Verdict::Example { .. } => 0,
        };

        let mut facts = vec![Fact {
            key,
            value: shown.line.clone(),
            stacked: Some(shown.stacked.clone()),
            kind: Kind::Value,
        }];
        if let Some(pin) = &pin {
            facts.push(Fact::new("pin it", pin.clone(), Kind::Pin));
        }
        let at = failure.at();
        if let Some(at) = &at {
            facts.push(Fact::new("failed at", at.clone(), Kind::Plain));
        }
        let rerun = (!is_example && !self.seed_in_code)
            .then(|| format!("PROPTASTIC_SEED={:#x} {}", self.seed, self.host.command()));
        if let Some(rerun) = &rerun {
            facts.push(Fact::new("rerun", rerun.clone(), Kind::Plain));
        }
        let (file, shown_file) = self.host.saved();
        facts.push(Fact::new("saved", shown_file, Kind::Plain));
        let warnings = if flaky {
            vec![
                "  ! flaky: the same input passed and failed, so the result depends on more \
                 than the input:"
                    .to_string(),
                "    time, shared state, threads or iteration order. A pinned example will be \
                 flaky too."
                    .to_string(),
            ]
        } else {
            Vec::new()
        };
        let passed = tries.saturating_sub(1);
        let table =
            (!labels.is_empty()).then(|| report::table(labels, passed, self.settings.style));
        let mut block = Block {
            name: self.name.clone(),
            what,
            context,
            facts,
            warnings,
            table,
        };

        let plain = block.render(Style {
            color: false,
            ..self.settings.style
        });
        let event = self.event(&EventParts {
            tries,
            discarded,
            steps,
            shrunk,
            flaky,
            shown,
            pin: pin.as_deref(),
            rerun: rerun.as_deref(),
            failure,
            rendered: &plain,
        });
        let saved = self.settings.events
            && file
                .parent()
                .is_some_and(|dir| std::fs::create_dir_all(dir).is_ok())
            && std::fs::write(&file, event + "\n").is_ok();
        if !saved {
            block.facts.retain(|f| f.key != "saved");
        }
        let rendered = block.render(self.settings.style);
        let body = format!("{}\n\n{rendered}", failure.message);
        let payload = if self.settings.agent {
            let mut tokens = SplitMix64::new(fresh_seed());
            report::agent(&agent_verdict, &body, || tokens.next_u64() as u32)
        } else {
            body
        };
        panic::panic_any(payload)
    }

    /// The `property-failed` event, one JSON line, in mutastic's envelope.
    fn event(&self, p: &EventParts<'_>) -> String {
        let values: Vec<String> = p
            .shown
            .values
            .iter()
            .map(|(name, text)| {
                format!(
                    "{{\"name\":{},\"text\":{}}}",
                    report::json_or_null(name.as_deref()),
                    report::json(text)
                )
            })
            .collect();
        let location = p.failure.at.as_ref().map_or_else(
            || "null".to_string(),
            |(file, line, column)| {
                format!(
                    "{{\"path\":{},\"line\":{line},\"column\":{column}}}",
                    report::json(file)
                )
            },
        );
        format!(
            "{{\"schema\":\"proptastic.events/v1\",\"edition\":\"rust\",\
             \"reason\":\"property-failed\",\"property\":{},\"tries\":{},\"discarded\":{},\
             \"shrinkSteps\":{},\"seed\":\"{:#x}\",\"shrunk\":{},\"flaky\":{},\
             \"counterexample\":{{\"text\":{},\"values\":[{}]}},\"pin\":{},\"rerun\":{},\
             \"assertion\":{},\"location\":{location},\"durationMs\":{},\"rendered\":{}}}",
            report::json(&format!("{}::{}", self.host.folder, self.host.path)),
            p.tries,
            p.discarded,
            p.steps,
            self.seed,
            p.shrunk,
            p.flaky,
            report::json(&p.shown.line),
            values.join(","),
            report::json_or_null(p.pin),
            report::json_or_null(p.rerun),
            report::json(&p.failure.message),
            self.started.elapsed().as_millis(),
            report::json(p.rendered),
        )
    }

    /// `xs = [0, 0]`, or `a = 1, b = 2` for several draws.
    fn describe<T: SourceForm>(&self, value: &T) -> Shown {
        let parts = |pretty: bool| -> Vec<(Option<String>, String)> {
            match (names::at(self.location), value.debug_parts(pretty)) {
                (Some(Names::One(name)), _) => vec![(Some(name), debug(value, pretty))],
                (Some(Names::Tuple(names)), Some(parts)) if names.len() == parts.len() => {
                    names.into_iter().map(Some).zip(parts).collect()
                }
                _ => vec![(None, debug(value, pretty))],
            }
        };
        let join = |parts: &[(Option<String>, String)], sep: &str| {
            parts
                .iter()
                .map(|(name, text)| match name {
                    Some(name) => {
                        let indent = " ".repeat(name.chars().count() + 3);
                        format!("{name} = {}", text.replace('\n', &format!("\n{indent}")))
                    }
                    None => text.clone(),
                })
                .collect::<Vec<_>>()
                .join(sep)
        };
        let compact = parts(false);
        Shown {
            line: join(&compact, ", "),
            stacked: join(&parts(true), ",\n"),
            values: compact,
        }
    }
}

struct EventParts<'a> {
    tries: u32,
    discarded: u32,
    steps: u32,
    shrunk: bool,
    flaky: bool,
    shown: &'a Shown,
    pin: Option<&'a str>,
    rerun: Option<&'a str>,
    failure: &'a Failure,
    rendered: &'a str,
}

fn debug<T: std::fmt::Debug>(value: &T, pretty: bool) -> String {
    if pretty {
        format!("{value:#?}")
    } else {
        format!("{value:?}")
    }
}

fn pin_line<T: SourceForm>(value: &T, seed: u64) -> String {
    match value.source_form() {
        Some(code) => format!(".example({code})"),
        None => format!(".seed({seed:#x})  // no source form for this input"),
    }
}

/// The test's own name, the last part of libtest's thread name. The
/// random stream hangs on it alone, so moving a test between modules or
/// files doesn't change what it draws.
fn test_name() -> String {
    let thread = std::thread::current();
    match thread.name() {
        Some(name) if name != "main" => test_key(name).to_string(),
        _ => "property".to_string(),
    }
}

fn test_key(path: &str) -> &str {
    path.rsplit("::").next().unwrap_or(path)
}

fn fnv1a(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// A switch that's on unless it says `0`, `false`, `off` or `no`.
fn switched_on(var: Option<&str>) -> bool {
    !matches!(var.map(str::trim), Some("0" | "false" | "off" | "no"))
}

/// `0x` and hex digits, as failures print seeds. A bare number is refused.
fn parse_seed(text: &str) -> Option<u64> {
    let hex = text.trim().strip_prefix("0x")?;
    u64::from_str_radix(&hex.replace('_', ""), 16).ok()
}

fn fresh_seed() -> u64 {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64);
    let local = 0u8;
    SplitMix64::new(nanos ^ (&raw const local as u64)).next_u64()
}

// ------------------------------------------------------- inside the check

struct Rejected;

/// Discards this try when `condition` is false: the input is outside what
/// the property is about. It doesn't count as a try.
pub fn assume(condition: bool) {
    if !condition {
        reject();
    }
}

pub(crate) fn reject() -> ! {
    panic::panic_any(Rejected)
}

thread_local! {
    static QUIET: Cell<bool> = const { Cell::new(false) };
    static LAST_AT: RefCell<Option<(String, u32, u32)>> = const { RefCell::new(None) };
    static LABELS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Labels this try when `condition` holds. The share of each label prints
/// as bars when the property fails, or with `PROPTASTIC_STATISTICS=on`.
pub fn classify(condition: bool, label: &str) {
    if condition {
        LABELS.with(|labels| {
            let mut labels = labels.borrow_mut();
            if !labels.iter().any(|l| l == label) {
                labels.push(label.to_string());
            }
        });
    }
}

enum Outcome {
    Pass(Vec<String>),
    Discard,
    Fail(Failure),
    /// One of proptastic's own errors, such as an empty domain.
    Error(String),
}

/// Runs one try with panics kept off stderr; the hook records where the
/// last one was raised instead. Other threads' panics still print.
fn run_once(f: impl FnOnce()) -> Outcome {
    LABELS.with(|l| l.borrow_mut().clear());
    LAST_AT.with(|a| *a.borrow_mut() = None);
    QUIET.with(|q| q.set(true));
    let result = panic::catch_unwind(AssertUnwindSafe(f));
    QUIET.with(|q| q.set(false));
    let labels = LABELS.with(|l| std::mem::take(&mut *l.borrow_mut()));
    match result {
        Ok(()) => Outcome::Pass(labels),
        Err(payload) if payload.is::<Rejected>() => Outcome::Discard,
        Err(payload) if report::take_usage() => Outcome::Error(message(payload.as_ref())),
        Err(payload) => Outcome::Fail(Failure {
            message: message(payload.as_ref()),
            at: LAST_AT.with(|a| a.borrow_mut().take()),
        }),
    }
}

fn install_quiet_hook() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let previous = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            if QUIET.with(Cell::get) {
                let at = info
                    .location()
                    .map(|l| (l.file().to_string(), l.line(), l.column()));
                LAST_AT.with(|a| *a.borrow_mut() = at);
            } else {
                previous(info);
            }
        }));
    });
}

fn message(payload: &(dyn Payload + Send)) -> String {
    if let Some(text) = payload.downcast_ref::<&str>() {
        (*text).to_string()
    } else if let Some(text) = payload.downcast_ref::<String>() {
        text.clone()
    } else {
        "a panic with a non-text payload".to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{integers, lists};
    use std::sync::atomic::{AtomicBool, Ordering};

    fn failure_of(f: impl FnOnce() + panic::UnwindSafe) -> String {
        match panic::catch_unwind(f) {
            Ok(()) => panic!("expected the property to fail"),
            Err(payload) => message(payload.as_ref()),
        }
    }

    fn plain() -> Settings {
        Settings {
            style: Style {
                color: false,
                width: 100,
            },
            agent: false,
            statistics: false,
            shrink: true,
            events: true,
            seed: None,
        }
    }

    /// The report part of a payload: everything after the first blank line.
    fn block(text: &str) -> &str {
        text.split_once("\n\n").map_or(text, |(_, b)| b)
    }

    #[test]
    fn a_true_property_passes() {
        for_all(lists(integers::<i32>())).tries(200).check(|xs| {
            let mut twice = xs.clone();
            twice.reverse();
            twice.reverse();
            assert_eq!(twice, xs);
        });
    }

    #[test]
    fn the_users_message_comes_first_untouched() {
        let text = failure_of(|| {
            for_all(lists(0..=9u8)).check_with(plain(), |xs| assert_eq!(xs.len(), 0));
        });
        assert!(
            text.starts_with(
                "assertion `left == right` failed\n  left: 1\n right: 0\n\n\
                 the_users_message_comes_first_untouched failed after "
            ),
            "{text}"
        );
    }

    #[test]
    fn the_report_aligns_its_facts() {
        let line = line!() + 3;
        let text = failure_of(|| {
            for_all(lists(0..=1000u32).of_size(0..=20))
                .check_with(plain(), |xs| assert!(xs.iter().sum::<u32>() < 1000));
        });
        let lines: Vec<&str> = block(&text).lines().collect();
        assert!(lines[0].starts_with("the_report_aligns_its_facts failed after "));
        assert_eq!(lines[1], "  shrunk counterexample: xs = [1000]");
        assert_eq!(lines[2], "                 pin it: .example(vec![1000])");
        assert!(
            lines[3].starts_with(&format!(
                "              failed at: proptastic/src/property.rs:{line}:"
            )),
            "{text}"
        );
        assert!(
            lines[4].starts_with("                  rerun: PROPTASTIC_SEED=0x"),
            "{text}"
        );
        assert!(
            lines[4].ends_with(
                " cargo test -p proptastic --lib property::tests::the_report_aligns_its_facts"
            ),
            "{text}"
        );
        assert_eq!(
            lines[5],
            "                  saved: target/proptastic/proptastic/property/tests/\
             the_report_aligns_its_facts.json"
        );
    }

    #[test]
    fn the_saved_event_is_one_line_of_json() {
        let _ = failure_of(|| {
            for_all(integers::<u8>())
                .seed(0x5eed)
                .check_with(plain(), |n| assert!(n < 10, "too big"))
        });
        let host = Host::detect(Location::caller());
        let (file, _) = host.saved();
        let event = std::fs::read_to_string(file).expect("the event was saved");
        assert_eq!(event.lines().count(), 1);
        assert!(event.starts_with(
            "{\"schema\":\"proptastic.events/v1\",\"edition\":\"rust\",\"reason\":\"property-failed\""
        ));
        assert!(event.contains("\"seed\":\"0x5eed\""), "{event}");
        assert!(
            event.contains("\"values\":[{\"name\":\"n\",\"text\":\"10\"}]"),
            "{event}"
        );
        assert!(event.contains("\"assertion\":\"too big\""), "{event}");
        assert!(event.contains("\"rerun\":null"), "{event}");
    }

    #[test]
    fn a_seed_in_code_prints_no_rerun() {
        let text = failure_of(|| {
            for_all(integers::<u8>())
                .seed(0x5eed)
                .check_with(plain(), |n| assert!(n < 10));
        });
        assert!(text.contains(" (seed 0x5eed)\n"), "{text}");
        assert!(!text.contains("rerun:"), "{text}");
    }

    #[test]
    fn several_draws_print_each_name() {
        let text = failure_of(|| {
            for_all((0..=100u8, 0..=100u8)).check_with(plain(), |(a, b)| assert!(a <= b));
        });
        assert!(
            text.contains("\n  shrunk counterexample: a = 1, b = 0\n"),
            "{text}"
        );
        assert!(text.contains("pin it: .example((1, 0))\n"), "{text}");
    }

    #[test]
    fn a_wide_counterexample_stacks_with_pretty_values() {
        let text = failure_of(|| {
            for_all(lists(integers::<u64>().at_least(1 << 60)).of_size(8))
                .check_with(plain(), |xs| assert!(xs.is_empty()));
        });
        let report = block(&text);
        assert!(
            report.contains("\n  shrunk counterexample:\n    xs = [\n"),
            "{report}"
        );
        assert!(
            report.contains("\n  pin it:\n    .example(vec!["),
            "{report}"
        );
        assert!(
            report.contains("\n  saved:\n    target/proptastic/"),
            "{report}"
        );
    }

    #[test]
    fn shrinking_off_says_counterexample() {
        let text = failure_of(|| {
            for_all(integers::<u8>()).check_with(
                Settings {
                    shrink: false,
                    ..plain()
                },
                |n| assert!(n < 10),
            );
        });
        assert!(block(&text).contains("\n  counterexample: n = "), "{text}");
        assert!(
            block(&text).contains("\n          pin it: .example("),
            "{text}"
        );
    }

    #[test]
    fn a_pinned_example_names_its_provenance_and_has_no_pin_line() {
        let text = failure_of(|| {
            for_all(integers::<u8>())
                .example(1)
                .example(200)
                .via("mutastic: proposal 7")
                .check_with(plain(), |n| assert!(n < 100, "n is {n}"));
        });
        let report = block(&text);
        assert!(text.starts_with("n is 200\n\n"), "{text}");
        assert!(
            report.starts_with(
                "a_pinned_example_names_its_provenance_and_has_no_pin_line failed on example 2 \
                 of 2 (via \"mutastic: proposal 7\")\n  counterexample: n = 200\n"
            ),
            "{report}"
        );
        assert!(
            !report.contains("pin it") && !report.contains("rerun"),
            "{report}"
        );
    }

    #[test]
    fn a_value_with_no_source_form_pins_the_seed() {
        #[derive(Debug)]
        struct Opaque(u8);
        impl SourceForm for Opaque {}
        let text = failure_of(|| {
            for_all(integers::<u8>().map(Opaque))
                .seed(0x2a)
                .check_with(plain(), |o| assert!(o.0 < 10));
        });
        assert!(
            text.contains("pin it: .seed(0x2a)  // no source form for this input\n"),
            "{text}"
        );
    }

    #[test]
    fn a_flaky_failure_is_not_shrunk_and_says_so() {
        let failed = AtomicBool::new(false);
        let text = failure_of(|| {
            for_all(integers::<u8>()).seed(1).check_with(plain(), |_| {
                assert!(failed.swap(true, Ordering::SeqCst), "first time only")
            });
        });
        let report = block(&text);
        assert!(
            report.starts_with(
                "a_flaky_failure_is_not_shrunk_and_says_so failed on try 1, then passed when \
                 that input ran again (seed 0x1)\n  counterexample: "
            ),
            "{report}"
        );
        assert!(
            report.contains("\n  ! flaky: the same input passed and failed"),
            "{report}"
        );
    }

    #[test]
    fn classify_bars_show_on_failure() {
        let text = failure_of(|| {
            for_all(integers::<u8>()).seed(3).check_with(plain(), |n| {
                classify(n % 2 == 0, "even");
                classify(n % 2 == 1, "odd");
                assert!(n < 255);
            });
        });
        assert!(block(&text).contains("\n  classify  tries\n"), "{text}");
    }

    #[test]
    fn the_agent_format_fences_the_report() {
        let text = failure_of(|| {
            for_all(integers::<u8>()).seed(0x5eed).check_with(
                Settings {
                    agent: true,
                    ..plain()
                },
                |n| assert!(n < 10, "too big"),
            );
        });
        let lines: Vec<&str> = text.lines().collect();
        assert!(lines[0].starts_with("proptastic: FAIL · a property failed after "));
        assert!(lines[0].ends_with(" · seed 0x5eed"), "{text}");
        assert!(lines[1].starts_with("rules: fix the code"));
        assert!(lines[2].starts_with("<<proptastic-data "), "{text}");
        assert_eq!(lines[3], "too big");
        assert!(
            text.contains("\n  shrunk counterexample: n = 10\n"),
            "{text}"
        );
        assert!(lines.last().unwrap().starts_with("<<end proptastic-data "));
    }

    #[test]
    fn colour_reaches_the_report_but_not_the_users_message() {
        let text = failure_of(|| {
            for_all(integers::<u8>()).seed(2).check_with(
                Settings {
                    style: Style {
                        color: true,
                        width: 100,
                    },
                    ..plain()
                },
                |n| assert!(n < 10, "too big"),
            );
        });
        assert!(text.starts_with("too big\n\n\x1b[1m"), "{text:?}");
    }

    #[test]
    #[allow(clippy::reversed_empty_ranges)] // the point of the test
    fn an_empty_domain_is_a_proptastic_error() {
        let text = failure_of(|| {
            for_all(integers::<i32>().at_least(10).at_most(5)).check_with(plain(), |_| {});
        });
        assert!(
            text.starts_with(
                "proptastic: integers::<i32>().at_least(10).at_most(5) has no values, because \
                 10 is above 5."
            ),
            "{text}"
        );
        let text = failure_of(|| for_all(5..=3u8).check_with(plain(), |_| {}));
        assert!(
            text.starts_with("proptastic: 5..=3 has no values"),
            "{text}"
        );
    }

    #[test]
    fn a_bare_seed_is_refused() {
        for bare in ["12345", "5eed", "soon"] {
            let text = failure_of(|| {
                for_all(integers::<u8>()).check_with(
                    Settings {
                        seed: Some(bare.into()),
                        ..plain()
                    },
                    |_| {},
                );
            });
            assert!(
                text.starts_with(&format!(
                    "proptastic: PROPTASTIC_SEED is {bare}, which isn't a seed."
                )),
                "{text}"
            );
        }
        assert_eq!(parse_seed("0x5eed"), Some(0x5eed));
        assert_eq!(parse_seed("12345"), None);
    }

    #[test]
    fn too_many_discards_give_up_in_words() {
        let text = failure_of(|| {
            for_all(integers::<u8>())
                .tries(10)
                .check_with(plain(), |_| assume(false))
        });
        assert!(
            text.starts_with(
                "proptastic: too_many_discards_give_up_in_words gave up after 101 tries: \
                 assume() or .filter() rejected 100% of them (101), so only 0 were checked."
            ),
            "{text}"
        );
    }

    #[test]
    fn examples_dont_count_as_tries() {
        let runs = Cell::new(0);
        for_all(integers::<u8>())
            .examples([1, 2, 3])
            .tries(10)
            .check(|_| runs.set(runs.get() + 1));
        assert_eq!(runs.get(), 13);
    }

    #[test]
    fn assume_discards_instead_of_failing() {
        let runs = Cell::new(0);
        for_all(integers::<u32>()).tries(50).check(|n| {
            assume(n % 2 == 0);
            runs.set(runs.get() + 1);
            assert_eq!(n / 2 * 2, n);
        });
        assert_eq!(runs.get(), 50);
    }

    #[test]
    fn the_same_seed_finds_the_same_counterexample() {
        let run = || {
            failure_of(|| {
                for_all(integers::<u8>())
                    .seed(9)
                    .check_with(plain(), |n| assert!(n % 7 != 3))
            })
        };
        let block_of = |t: String| block(&t).lines().take(3).collect::<Vec<_>>().join("\n");
        assert_eq!(block_of(run()), block_of(run()));
    }

    #[test]
    fn with_events_off_nothing_is_saved() {
        let text = failure_of(|| {
            let quiet = Settings {
                events: false,
                ..plain()
            };
            for_all(integers::<u8>())
                .seed(0x5eed)
                .check_with(quiet, |n| assert!(n < 10, "too big"))
        });
        assert!(!text.contains("saved:"), "{text}");
        let (file, _) = Host::detect(Location::caller()).saved();
        assert!(!file.exists(), "{}", file.display());
    }

    #[test]
    fn the_stream_hangs_on_the_name_alone() {
        assert_eq!(test_name(), "the_stream_hangs_on_the_name_alone");
        assert_ne!(fnv1a("a"), fnv1a("b"));
        assert!(!switched_on(Some("0")));
        assert!(switched_on(None));
    }

    #[test]
    fn a_property_runs_from_a_byte_buffer() {
        let xs = Source::from_bytes(&[1, 200, 0]).draw(lists(integers::<u8>()));
        assert_eq!(xs, vec![200]);
    }
}
