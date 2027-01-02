//! proptastic's commands, options, environment and exit codes, declared once, through the family's
//! [`Declaring`]: the parser takes an option only as it's declared here, on the commands it names;
//! `--help` and `commands.json` are written from the same lists. Each is held to the contract's
//! CLI section (`commands`, `options`, `environment`, `exitCodes`) by `tests/contract.rs`.

use tastic_cli::commands::{CliOption, Command, Declaring, Entry, Kind};

/// proptastic's declarations, through the family's [`Declaring`].
pub struct Proptastic;

impl Declaring for Proptastic {
    const TOOL: &'static str = "proptastic";
    const TAGLINE: &'static str = "finds the inputs your code gets wrong.";
    const SCHEMA: &'static str = "proptastic.commands/v1";
    /// The docs site, as the contract's `reference` says: each command's page is under it at
    /// `reference/<command>/`.
    const DOCS: &'static str = "https://docs.proptastic.io/";
    /// A counterexample's id: `c` and eight hex digits.
    const EXAMPLE_ID: &'static str = "c4f1a2b9e";
    const TAKES_ID_KEY: &'static str = "takesCounterexampleId";
    /// `example --prune` drops every stale counterexample and proposal, so its example names none.
    const WITHOUT_ID: &'static [&'static str] = &["prune"];
    const COMMANDS: &'static [Command] = COMMANDS;
    const OPTIONS: &'static [CliOption] = OPTIONS;
    const ENVIRONMENT: &'static [Entry] = ENVIRONMENT;
    const EXIT_CODES: &'static [Entry] = EXIT_CODES;
    const RUNNERS: &'static [(&'static str, &'static str)] = &[];
    const WORDS: &'static [&'static str] = &[
        "run", "fuzz", "explain", "example", "corpus", "doctor", "help",
    ];
    const EXAMPLES: &'static [&'static str] = &[
        "proptastic run",
        "proptastic run --seed=0x5eed --only=SortTest#sortKeepsSize",
        "proptastic fuzz --for=30m",
        "proptastic example c4f1a2b9e",
        "proptastic explain sortKeepsSize",
    ];
    const PAGE_HEAD: &'static str = "Written from the `proptastic` command's own declarations, as \
         its `--help` is.\n\n";
}

/// The commands, in the order the contract lists them.
const COMMANDS: &[Command] = &[
    Command {
        name: "run",
        page: "run",
        synopsis: "proptastic run [DIR] [OPTIONS] [-- BUILD-ARGUMENTS]",
        summary: "Run the properties with the build's own test runner, with the settings asked \
                  for, and summarise them",
        detail: "Each option that is a setting reaches the tests as its PROPTASTIC_ variable, and \
                 every PROPTASTIC_ variable already set passes through. Words after -- go to the \
                 build as they are.",
        exits: "0 when every property passed; 1 when a property has a counterexample, or \
                failed without one; 2 for a mistake in the command, the environment or a file, or \
                a build proptastic couldn't read; 3 when the build, or a test that isn't a \
                property, failed and no property did; 4 when proptastic itself went wrong; 130 when stopped with Ctrl-C: \
                the build was stopped, and nothing it left is reported.",
        takes_id: false,
        examples: &[
            "proptastic run",
            "proptastic run --replay",
            "proptastic run --at=src/test/java/shop/SortTest.java:31 -- --offline",
        ],
    },
    Command {
        name: "fuzz",
        page: "fuzz",
        synopsis: "proptastic fuzz [DIR] [OPTIONS]",
        summary: "Search for a counterexample for as long as you allow, the corpus first: \
                  coverage-guided when its worker runs, else rounds of the build, and it says \
                  which",
        detail: "Coverage-guided, its worker runs on the tests' own class path with the agent \
                 counting the branches --cover's packages reach, and says how many of those \
                 loaded were reached; without a worker it can start, it runs the build in \
                 rounds, and says why on its first line. Every search's seed comes from \
                 --seed, or one drawn at random, which the first line and the summary say. It \
                 stops when --for runs out, after --tries searches each property once, or on \
                 Ctrl-C. A counterexample ends its own property's search and the others go on; \
                 with neither --for nor --tries, the first one ends them all. Each goes into its \
                 property's corpus, so every run fails on it until it's fixed, unless \
                 PROPTASTIC_CORPUS_RECORD is false. A property that already fails is said and \
                 not searched. It never says a property passed.",
        exits: "0 when the search ended and found nothing; 1 for a new counterexample, whatever \
                else it met; 2 for a mistake in the command, the environment or a file, or a \
                build proptastic couldn't read; 3 when it found nothing new, but a property \
                already fails, on a pinned example, its saved counterexample or an input in its \
                corpus, or an input hung; 4 when proptastic itself went wrong; 130 when stopped \
                with Ctrl-C and nothing new found.",
        takes_id: false,
        examples: &[
            "proptastic fuzz --for=30m",
            "proptastic fuzz --for=2h --only=sortKeepsSize",
            "proptastic fuzz --for=30m --only='*RoundTrip*' --skip='*Slow*'",
            "proptastic fuzz --seed=0x5eed --tries=100000 --workers=1",
        ],
    },
    Command {
        name: "explain",
        page: "explain",
        synopsis: "proptastic explain [PROPERTY [OUTCOME]] [DIR]",
        summary: "Everything known of one property, or of one of its outcomes, from the last \
                  run; with none, every property known",
        detail: "It reads the manifest, the events, a saved counterexample, the proposals \
                 and the corpus, and runs the property once only when there's no last run \
                 for it.",
        exits: "0 whatever it finds: it explains, it doesn't judge; 2 when there's no such \
                property or outcome, or no project; 4 when proptastic itself went wrong.",
        takes_id: false,
        examples: &[
            "proptastic explain",
            "proptastic explain sortKeepsSize",
            "proptastic explain --at=src/test/java/shop/SortTest.java:31",
        ],
    },
    Command {
        name: "example",
        page: "example",
        synopsis: "proptastic example [ID] [DIR] [OPTIONS]",
        summary: "Pin a saved counterexample as an example in the property's code, or propose it \
                  for a person to accept; with no ID, list what's waiting",
        detail: "A pinned line is checked by running the property again, and taken out if it \
                 doesn't compile. With CI set, it proposes but never pins.",
        exits: "0 when pinned, proposed, accepted, removed or pruned, or the list shown; 1 for a \
                refusal that did nothing, or a pinned line that didn't compile, which was taken \
                out again; 2 for a mistake in the command, the environment or a file; 4 when \
                proptastic itself went wrong.",
        takes_id: true,
        examples: &[
            "proptastic example",
            "proptastic example c4f1a2b9e",
            "proptastic example c4f1a2b9e --propose --reason=\"empty carts\"",
        ],
    },
    Command {
        name: "corpus",
        page: "corpus",
        synopsis: "proptastic corpus [DIR] [OPTIONS]",
        summary: "Show the inputs kept for each property; --merge or --prune them",
        detail: "The corpus is a cache of inputs worth trying first, which a fuzz run rebuilds: \
                 what it finds goes in, and every run replays it. Its count is of inputs kept, never coverage.",
        exits: "0 when done; 2 for a mistake in the command, the environment or a file; 4 when \
                proptastic itself went wrong.",
        takes_id: false,
        examples: &["proptastic corpus", "proptastic corpus --merge=ci-corpus"],
    },
    Command {
        name: "doctor",
        page: "doctor",
        synopsis: "proptastic doctor [DIR] [OPTIONS]",
        summary: "Say what's wrong with how a project uses proptastic, and how to fix it",
        detail: "It reads the settings, the test sources and what the last run left, and \
                 builds, runs and writes nothing. What stops proptastic doing what the project \
                 asks is broken, and alone fails the command; the rest is to improve. A check \
                 with no run to go by waits, and says so.",
        exits: "0 when nothing is broken, whatever there is to improve; 1 when something is \
                broken; 2 for a mistake in the command, the environment or a file, or a build \
                proptastic couldn't read; 4 when proptastic itself went wrong.",
        takes_id: false,
        examples: &[
            "proptastic doctor",
            "proptastic doctor shop",
            "proptastic doctor --format=agent",
        ],
    },
];

/// Every command takes these: how it answers, and which edition and host read the directory.
const EVERY: &[&str] = &["run", "fuzz", "explain", "example", "corpus", "doctor"];

/// The options, grouped as `--help` lists them.
const OPTIONS: &[CliOption] = &[
    CliOption {
        name: "only",
        value: "PROPERTY",
        kind: Kind::Repeated,
        group: "Which properties",
        choices: &[],
        help: "Only this property, by its id as the manifest has it, or by a name when exactly \
               one property has it: from its outermost class or module, its innermost one's, its \
               method's alone, or the name its test framework shows. A * matches any characters, \
               '*RoundTrip*', and chooses every property with an id or a name it matches; quote \
               it, as a shell reads * itself",
        commands: &["run", "fuzz", "corpus"],
        environment: "",
        example: "--only='*RoundTrip*'",
    },
    CliOption {
        name: "at",
        value: "PATH:LINE",
        kind: Kind::Repeated,
        group: "Which properties",
        choices: &[],
        help: "Only the property whose forAll is on this line",
        commands: &["run", "fuzz", "explain"],
        environment: "",
        example: "--at=src/test/java/shop/SortTest.java:31",
    },
    CliOption {
        name: "skip",
        value: "PROPERTY",
        kind: Kind::Repeated,
        group: "Which properties",
        choices: &[],
        help: "Leave this property out, named or matched as --only takes it, whatever --only and \
               --at choose",
        commands: &["run", "fuzz", "corpus"],
        environment: "",
        example: "--skip='*Slow*'",
    },
    CliOption {
        name: "edition",
        value: "EDITION",
        kind: Kind::Value,
        group: "Which properties",
        choices: &["java", "rust", "swift", "csharp"],
        help: "Which edition's build to run, when DIR's build files could be either's",
        commands: EVERY,
        environment: "",
        example: "--edition=java",
    },
    CliOption {
        name: "host",
        value: "HOST",
        kind: Kind::Value,
        group: "Which properties",
        choices: &[
            "gradle", "maven", "cargo", "nextest", "swiftpm", "xcode", "dotnet",
        ],
        help: "Which host runs the tests, one of the edition's, where proptastic would choose \
               another, and whose files are read: cargo where nextest is installed, so a Rust \
               project's doctests run, maven beside a Gradle build, or xcode beside a Swift \
               package; dotnet runs a C# solution or project",
        commands: EVERY,
        environment: "",
        example: "--host=cargo",
    },
    CliOption {
        name: "profile",
        value: "PROFILE",
        kind: Kind::Value,
        group: "Settings",
        choices: &["local", "pr", "nightly"],
        help: "Sets PROPTASTIC_PROFILE: how hard to search, local when not given",
        commands: &["run"],
        environment: "",
        example: "proptastic run --profile=nightly",
    },
    CliOption {
        name: "seed",
        value: "SEED",
        kind: Kind::Value,
        group: "Settings",
        choices: &[],
        help: "Start from this seed, 0x and hex digits, as a failure prints it; for fuzz, the \
               seed every search's seed is drawn from. Sets PROPTASTIC_SEED",
        commands: &["run", "fuzz"],
        environment: "",
        example: "proptastic fuzz --seed=0x5eed",
    },
    CliOption {
        name: "tries",
        value: "N",
        kind: Kind::Value,
        group: "Settings",
        choices: &[],
        help: "Tries per property, in place of the profile's; fuzz searches each property once, \
               for that many. Sets PROPTASTIC_TRIES",
        commands: &["run", "fuzz"],
        environment: "",
        example: "--tries=10000",
    },
    CliOption {
        name: "for",
        value: "DURATION",
        kind: Kind::Value,
        group: "Settings",
        choices: &[],
        help: "How long fuzz searches, such as 30m, 2h or PT30M, shared among the properties and \
               used in full whatever it finds; when not given, until the first counterexample or \
               Ctrl-C",
        commands: &["fuzz"],
        environment: "",
        example: "proptastic fuzz --for=30m",
    },
    CliOption {
        name: "cover",
        value: "PACKAGES",
        kind: Kind::Value,
        group: "Settings",
        choices: &[],
        help: "The packages coverage-guided fuzz counts branches in, comma-separated, or on \
               C# the assemblies; the properties' test classes' packages when not given, or on \
               C# the projects the tests reference",
        commands: &["fuzz"],
        environment: "",
        example: "proptastic fuzz --for=30m --cover=com/example/codec",
    },
    CliOption {
        name: "workers",
        value: "N",
        kind: Kind::Value,
        group: "Settings",
        choices: &[],
        help: "How many workers search at once, each on its own properties; 1 when not given",
        commands: &["fuzz"],
        environment: "",
        example: "proptastic fuzz --for=1h --workers=4",
    },
    CliOption {
        name: "replay",
        value: "",
        kind: Kind::Flag,
        group: "Settings",
        choices: &[],
        help: "No new tries: the pinned examples, the saved counterexample and the corpus only. \
               Sets PROPTASTIC_TRIES=0. With a failure's replay token, --replay=TOKEN, the one \
               input it holds and nothing else, of the property --only or --at names. Sets \
               PROPTASTIC_REPLAY",
        commands: &["run"],
        environment: "",
        example: "proptastic run --replay",
    },
    CliOption {
        name: "no-shrink",
        value: "",
        kind: Kind::Flag,
        group: "Settings",
        choices: &[],
        help: "Report the first counterexample as found. Sets PROPTASTIC_SHRINK=false",
        commands: &["run"],
        environment: "",
        example: "proptastic run --no-shrink",
    },
    CliOption {
        name: "statistics",
        value: "",
        kind: Kind::Flag,
        group: "Settings",
        choices: &[],
        help: "Print what classify counted for each property, pass or fail. Sets \
               PROPTASTIC_STATISTICS=on",
        commands: &["run"],
        environment: "",
        example: "proptastic run --statistics",
    },
    CliOption {
        name: "tokens",
        value: "",
        kind: Kind::Flag,
        group: "Settings",
        choices: &[],
        help: "Print a replay token on every failure, not only where no pin or seed brings the \
               input back. Sets PROPTASTIC_TOKENS=on",
        commands: &["run"],
        environment: "",
        example: "proptastic run --tokens",
    },
    CliOption {
        name: "propose",
        value: "",
        kind: Kind::Flag,
        group: "Examples and the corpus",
        choices: &[],
        help: "Propose the example for a person to accept, rather than pin it: a coding \
               agent's way",
        commands: &["example"],
        environment: "",
        example: "--propose --reason=\"empty carts\"",
    },
    CliOption {
        name: "reason",
        value: "WHY",
        kind: Kind::Value,
        group: "Examples and the corpus",
        choices: &[],
        help: "Why this input belongs in the spec, kept with the proposal; --propose needs one",
        commands: &["example"],
        environment: "",
        example: "--propose --reason=\"empty carts\"",
    },
    CliOption {
        name: "accept",
        value: "",
        kind: Kind::Flag,
        group: "Examples and the corpus",
        choices: &[],
        help: "Accept a proposed example: pin it as proposed, and check it",
        commands: &["example"],
        environment: "",
        example: "--accept",
    },
    CliOption {
        name: "remove",
        value: "",
        kind: Kind::Flag,
        group: "Examples and the corpus",
        choices: &[],
        help: "Take back a proposal, or an example proptastic pinned if its line hasn't changed",
        commands: &["example"],
        environment: "",
        example: "--remove",
    },
    CliOption {
        name: "prune",
        value: "",
        kind: Kind::Flag,
        group: "Examples and the corpus",
        choices: &[],
        help: "Example: drop the counterexamples and proposals whose property has gone or whose \
               line changed; corpus: drop the folders no property uses and the inputs that no \
               longer decode, and keep at most 16 a property, those that catch the most mutants \
               first",
        commands: &["example", "corpus"],
        environment: "",
        example: "--prune",
    },
    CliOption {
        name: "merge",
        value: "DIR",
        kind: Kind::Value,
        group: "Examples and the corpus",
        choices: &[],
        help: "Copy another corpus's entries in, such as CI's",
        commands: &["corpus"],
        environment: "",
        example: "proptastic corpus --merge=ci-corpus",
    },
    CliOption {
        name: "report",
        value: "KIND[:PATH]",
        kind: Kind::Repeated,
        group: "Output",
        choices: &["json", "html", "sarif", "none"],
        help: "proptastic's own report of the run, beside the build's test report: json, html \
               or sarif, each into report/ in proptastic's directory unless a path follows the \
               kind, or none; json and html when not given",
        commands: &["run", "fuzz"],
        environment: "",
        example: "--report=json",
    },
    CliOption {
        name: "format",
        value: "FORMAT",
        kind: Kind::Value,
        group: "Output",
        choices: &["full", "concise", "agent", "jsonl"],
        help: "How proptastic answers: agent for coding agents, jsonl for tools; full on a \
               terminal, concise elsewhere",
        commands: EVERY,
        environment: "PROPTASTIC_FORMAT, PROPTASTIC_AGENT",
        example: "--format=agent",
    },
    CliOption {
        name: "color",
        value: "WHEN",
        kind: Kind::Value,
        group: "Output",
        choices: &["auto", "always", "never"],
        help: "Sets PROPTASTIC_COLOR: whether what proptastic and the properties print is in \
               colour, auto when not given",
        commands: EVERY,
        environment: "PROPTASTIC_COLOR, NO_COLOR, FORCE_COLOR",
        example: "--color=never",
    },
    CliOption {
        name: "progress",
        value: "STYLE",
        kind: Kind::Value,
        group: "Output",
        choices: &["auto", "bar", "counter", "none"],
        help: "How fuzz shows it's searching; auto when not given",
        commands: &["fuzz"],
        environment: "PROPTASTIC_PROGRESS",
        example: "proptastic fuzz --for=30m --progress=counter",
    },
];

/// The CLI's own variables, apart from the library's settings, which pass through as they are.
const ENVIRONMENT: &[Entry] = &[
    Entry {
        name: "PROPTASTIC_FORMAT",
        meaning: "Stands in for --format when it isn't given: full, concise, agent or jsonl",
        detail: "",
    },
    Entry {
        name: "PROPTASTIC_PROGRESS",
        meaning: "Stands in for --progress when it isn't given: auto, bar, counter or none",
        detail: "",
    },
    Entry {
        name: "PROPTASTIC_HEARTBEAT",
        meaning: "How often fuzz says it's still searching where there's no terminal: a \
                  duration, such as 30s or PT30S, or 0 for none; 30s when not set",
        detail: "",
    },
    Entry {
        name: "NO_COLOR",
        meaning: "No colour, unless --color says otherwise",
        detail: "",
    },
    Entry {
        name: "FORCE_COLOR",
        meaning: "Colour where auto wouldn't",
        detail: "",
    },
    Entry {
        name: "TERM",
        meaning: "dumb means no colour and no live block",
        detail: "",
    },
    Entry {
        name: "CI",
        meaning: "A model that can't start fails the run; example refuses to pin or accept",
        detail: "",
    },
    Entry {
        name: "PROPTASTIC_TERM_PROGRESS",
        meaning: "Whether fuzz shows its progress in the terminal's tab, true or false, over what \
                  the terminal says of itself",
        detail: "",
    },
];

/// The exit codes, as the contract words them (`exitCodes`): mutastic's meanings, and fuzz's 130.
const EXIT_CODES: &[Entry] = &[
    Entry {
        name: "0",
        meaning: "Every property passed; fuzz searched for the time given and found nothing; \
                  explain, example and corpus did what was asked; doctor found nothing broken",
        detail: "",
    },
    Entry {
        name: "1",
        meaning: "A property failed, for fuzz with a new counterexample, or a refusal that did \
                  nothing, or a pinned line that didn't compile; for doctor, something is broken",
        detail: "",
    },
    Entry {
        name: "2",
        meaning: "A mistake in the command, a file or the environment, or a build proptastic \
                  couldn't read",
        detail: "",
    },
    Entry {
        name: "3",
        meaning: "The build, or a test that isn't a property, failed and no property did; \
                  for fuzz, it found nothing new, and a property already fails, on a pinned \
                  example, its saved counterexample or an input in its corpus, or an input hung",
        detail: "",
    },
    Entry {
        name: "4",
        meaning: "proptastic itself went wrong",
        detail: "",
    },
    Entry {
        name: "130",
        meaning: "fuzz or run was stopped with Ctrl-C: fuzz stops its search, says what it \
                  searched and keeps the corpus; run stops the build",
        detail: "",
    },
];
