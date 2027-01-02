# Commands

Written from the `proptastic` command's own declarations, as its `--help` is.

- [`proptastic run`](#run): Run the properties with the build's own test runner, with the settings asked for, and summarise them
- [`proptastic fuzz`](#fuzz): Search for a counterexample for as long as you allow, the corpus first: coverage-guided when its worker runs, else rounds of the build, and it says which
- [`proptastic explain`](#explain): Everything known of one property, or of one of its outcomes, from the last run; with none, every property known
- [`proptastic example`](#example): Pin a saved counterexample as an example in the property's code, or propose it for a person to accept; with no ID, list what's waiting
- [`proptastic corpus`](#corpus): Show the inputs kept for each property; --merge or --prune them
- [`proptastic doctor`](#doctor): Say what's wrong with how a project uses proptastic, and how to fix it
- [Environment](#environment) and [exit codes](#exit-codes)

## run

`proptastic run [DIR] [OPTIONS] [-- BUILD-ARGUMENTS]`

Run the properties with the build's own test runner, with the settings asked for, and summarise them. Each option that is a setting reaches the tests as its PROPTASTIC_ variable, and every PROPTASTIC_ variable already set passes through. Words after -- go to the build as they are.

```sh
proptastic run
proptastic run --replay
proptastic run --at=src/test/java/shop/SortTest.java:31 -- --offline
```

**Options:** [`--only=PROPERTY`](#--only), [`--at=PATH:LINE`](#--at), [`--skip=PROPERTY`](#--skip), [`--edition=EDITION`](#--edition), [`--host=HOST`](#--host), [`--profile=PROFILE`](#--profile), [`--seed=SEED`](#--seed), [`--tries=N`](#--tries), [`--replay`](#--replay), [`--no-shrink`](#--no-shrink), [`--statistics`](#--statistics), [`--tokens`](#--tokens), [`--report=KIND[:PATH]`](#--report), [`--format=FORMAT`](#--format), [`--color=WHEN`](#--color).

**Exit status:** 0 when every property passed; 1 when a property has a counterexample, or failed without one; 2 for a mistake in the command, the environment or a file, or a build proptastic couldn't read; 3 when the build, or a test that isn't a property, failed and no property did; 4 when proptastic itself went wrong; 130 when stopped with Ctrl-C: the build was stopped, and nothing it left is reported.

## fuzz

`proptastic fuzz [DIR] [OPTIONS]`

Search for a counterexample for as long as you allow, the corpus first: coverage-guided when its worker runs, else rounds of the build, and it says which. Coverage-guided, its worker runs on the tests' own class path with the agent counting the branches --cover's packages reach, and says how many of those loaded were reached; without a worker it can start, it runs the build in rounds, and says why on its first line. Every search's seed comes from --seed, or one drawn at random, which the first line and the summary say. It stops when --for runs out, after --tries searches each property once, or on Ctrl-C. A counterexample ends its own property's search and the others go on; with neither --for nor --tries, the first one ends them all. Each goes into its property's corpus, so every run fails on it until it's fixed, unless PROPTASTIC_CORPUS_RECORD is false. A property that already fails is said and not searched. It never says a property passed.

```sh
proptastic fuzz --for=30m
proptastic fuzz --for=2h --only=sortKeepsSize
proptastic fuzz --for=30m --only='*RoundTrip*' --skip='*Slow*'
proptastic fuzz --seed=0x5eed --tries=100000 --workers=1
```

**Options:** [`--only=PROPERTY`](#--only), [`--at=PATH:LINE`](#--at), [`--skip=PROPERTY`](#--skip), [`--edition=EDITION`](#--edition), [`--host=HOST`](#--host), [`--seed=SEED`](#--seed), [`--tries=N`](#--tries), [`--for=DURATION`](#--for), [`--cover=PACKAGES`](#--cover), [`--workers=N`](#--workers), [`--report=KIND[:PATH]`](#--report), [`--format=FORMAT`](#--format), [`--color=WHEN`](#--color), [`--progress=STYLE`](#--progress).

**Exit status:** 0 when the search ended and found nothing; 1 for a new counterexample, whatever else it met; 2 for a mistake in the command, the environment or a file, or a build proptastic couldn't read; 3 when it found nothing new, but a property already fails, on a pinned example, its saved counterexample or an input in its corpus, or an input hung; 4 when proptastic itself went wrong; 130 when stopped with Ctrl-C and nothing new found.

## explain

`proptastic explain [PROPERTY [OUTCOME]] [DIR]`

Everything known of one property, or of one of its outcomes, from the last run; with none, every property known. It reads the manifest, the events, a saved counterexample, the proposals and the corpus, and runs the property once only when there's no last run for it.

```sh
proptastic explain
proptastic explain sortKeepsSize
proptastic explain --at=src/test/java/shop/SortTest.java:31
```

**Options:** [`--at=PATH:LINE`](#--at), [`--edition=EDITION`](#--edition), [`--host=HOST`](#--host), [`--format=FORMAT`](#--format), [`--color=WHEN`](#--color).

**Exit status:** 0 whatever it finds: it explains, it doesn't judge; 2 when there's no such property or outcome, or no project; 4 when proptastic itself went wrong.

## example

`proptastic example [ID] [DIR] [OPTIONS]`

Pin a saved counterexample as an example in the property's code, or propose it for a person to accept; with no ID, list what's waiting. A pinned line is checked by running the property again, and taken out if it doesn't compile. With CI set, it proposes but never pins.

```sh
proptastic example
proptastic example c4f1a2b9e
proptastic example c4f1a2b9e --propose --reason="empty carts"
```

**Options:** [`--edition=EDITION`](#--edition), [`--host=HOST`](#--host), [`--propose`](#--propose), [`--reason=WHY`](#--reason), [`--accept`](#--accept), [`--remove`](#--remove), [`--prune`](#--prune), [`--format=FORMAT`](#--format), [`--color=WHEN`](#--color).

**Exit status:** 0 when pinned, proposed, accepted, removed or pruned, or the list shown; 1 for a refusal that did nothing, or a pinned line that didn't compile, which was taken out again; 2 for a mistake in the command, the environment or a file; 4 when proptastic itself went wrong.

## corpus

`proptastic corpus [DIR] [OPTIONS]`

Show the inputs kept for each property; --merge or --prune them. The corpus is a cache of inputs worth trying first, which a fuzz run rebuilds: what it finds goes in, and every run replays it. Its count is of inputs kept, never coverage.

```sh
proptastic corpus
proptastic corpus --merge=ci-corpus
```

**Options:** [`--only=PROPERTY`](#--only), [`--skip=PROPERTY`](#--skip), [`--edition=EDITION`](#--edition), [`--host=HOST`](#--host), [`--prune`](#--prune), [`--merge=DIR`](#--merge), [`--format=FORMAT`](#--format), [`--color=WHEN`](#--color).

**Exit status:** 0 when done; 2 for a mistake in the command, the environment or a file; 4 when proptastic itself went wrong.

## doctor

`proptastic doctor [DIR] [OPTIONS]`

Say what's wrong with how a project uses proptastic, and how to fix it. It reads the settings, the test sources and what the last run left, and builds, runs and writes nothing. What stops proptastic doing what the project asks is broken, and alone fails the command; the rest is to improve. A check with no run to go by waits, and says so.

```sh
proptastic doctor
proptastic doctor shop
proptastic doctor --format=agent
```

**Options:** [`--edition=EDITION`](#--edition), [`--host=HOST`](#--host), [`--format=FORMAT`](#--format), [`--color=WHEN`](#--color).

**Exit status:** 0 when nothing is broken, whatever there is to improve; 1 when something is broken; 2 for a mistake in the command, the environment or a file, or a build proptastic couldn't read; 4 when proptastic itself went wrong.

## Options

### `--only`

`--only=PROPERTY`, for [`corpus`](#corpus), [`fuzz`](#fuzz), [`run`](#run). Only this property, by its id as the manifest has it, or by a name when exactly one property has it: from its outermost class or module, its innermost one's, its method's alone, or the name its test framework shows. A * matches any characters, '*RoundTrip*', and chooses every property with an id or a name it matches; quote it, as a shell reads * itself.

```sh
proptastic corpus --only='*RoundTrip*'
proptastic fuzz --only='*RoundTrip*'
proptastic run --only='*RoundTrip*'
```

### `--at`

`--at=PATH:LINE`, for [`explain`](#explain), [`fuzz`](#fuzz), [`run`](#run). Only the property whose forAll is on this line.

```sh
proptastic explain --at=src/test/java/shop/SortTest.java:31
proptastic fuzz --at=src/test/java/shop/SortTest.java:31
proptastic run --at=src/test/java/shop/SortTest.java:31
```

### `--skip`

`--skip=PROPERTY`, for [`corpus`](#corpus), [`fuzz`](#fuzz), [`run`](#run). Leave this property out, named or matched as --only takes it, whatever --only and --at choose.

```sh
proptastic corpus --skip='*Slow*'
proptastic fuzz --skip='*Slow*'
proptastic run --skip='*Slow*'
```

### `--edition`

`--edition=EDITION`, for [`corpus`](#corpus), [`doctor`](#doctor), [`example`](#example), [`explain`](#explain), [`fuzz`](#fuzz), [`run`](#run). Which edition's build to run, when DIR's build files could be either's. One of `java`, `rust`, `swift`, `csharp`.

```sh
proptastic corpus --edition=java
proptastic doctor --edition=java
proptastic example c4f1a2b9e --edition=java
proptastic explain --edition=java
proptastic fuzz --edition=java
proptastic run --edition=java
```

### `--host`

`--host=HOST`, for [`corpus`](#corpus), [`doctor`](#doctor), [`example`](#example), [`explain`](#explain), [`fuzz`](#fuzz), [`run`](#run). Which host runs the tests, one of the edition's, where proptastic would choose another, and whose files are read: cargo where nextest is installed, so a Rust project's doctests run, maven beside a Gradle build, or xcode beside a Swift package; dotnet runs a C# solution or project. One of `gradle`, `maven`, `cargo`, `nextest`, `swiftpm`, `xcode`, `dotnet`.

```sh
proptastic corpus --host=cargo
proptastic doctor --host=cargo
proptastic example c4f1a2b9e --host=cargo
proptastic explain --host=cargo
proptastic fuzz --host=cargo
proptastic run --host=cargo
```

### `--profile`

`--profile=PROFILE`, for [`run`](#run). Sets PROPTASTIC_PROFILE: how hard to search, local when not given. One of `local`, `pr`, `nightly`.

```sh
proptastic run --profile=nightly
```

### `--seed`

`--seed=SEED`, for [`fuzz`](#fuzz), [`run`](#run). Start from this seed, 0x and hex digits, as a failure prints it; for fuzz, the seed every search's seed is drawn from. Sets PROPTASTIC_SEED.

```sh
proptastic fuzz --seed=0x5eed
proptastic fuzz --seed=0x5eed
```

### `--tries`

`--tries=N`, for [`fuzz`](#fuzz), [`run`](#run). Tries per property, in place of the profile's; fuzz searches each property once, for that many. Sets PROPTASTIC_TRIES.

```sh
proptastic fuzz --tries=10000
proptastic run --tries=10000
```

### `--for`

`--for=DURATION`, for [`fuzz`](#fuzz). How long fuzz searches, such as 30m, 2h or PT30M, shared among the properties and used in full whatever it finds; when not given, until the first counterexample or Ctrl-C.

```sh
proptastic fuzz --for=30m
```

### `--cover`

`--cover=PACKAGES`, for [`fuzz`](#fuzz). The packages coverage-guided fuzz counts branches in, comma-separated, or on C# the assemblies; the properties' test classes' packages when not given, or on C# the projects the tests reference.

```sh
proptastic fuzz --for=30m --cover=com/example/codec
```

### `--workers`

`--workers=N`, for [`fuzz`](#fuzz). How many workers search at once, each on its own properties; 1 when not given.

```sh
proptastic fuzz --for=1h --workers=4
```

### `--replay`

`--replay`, for [`run`](#run). No new tries: the pinned examples, the saved counterexample and the corpus only. Sets PROPTASTIC_TRIES=0. With a failure's replay token, --replay=TOKEN, the one input it holds and nothing else, of the property --only or --at names. Sets PROPTASTIC_REPLAY.

```sh
proptastic run --replay
```

### `--no-shrink`

`--no-shrink`, for [`run`](#run). Report the first counterexample as found. Sets PROPTASTIC_SHRINK=false.

```sh
proptastic run --no-shrink
```

### `--statistics`

`--statistics`, for [`run`](#run). Print what classify counted for each property, pass or fail. Sets PROPTASTIC_STATISTICS=on.

```sh
proptastic run --statistics
```

### `--tokens`

`--tokens`, for [`run`](#run). Print a replay token on every failure, not only where no pin or seed brings the input back. Sets PROPTASTIC_TOKENS=on.

```sh
proptastic run --tokens
```

### `--propose`

`--propose`, for [`example`](#example). Propose the example for a person to accept, rather than pin it: a coding agent's way.

```sh
proptastic example c4f1a2b9e --propose --reason="empty carts"
```

### `--reason`

`--reason=WHY`, for [`example`](#example). Why this input belongs in the spec, kept with the proposal; --propose needs one.

```sh
proptastic example c4f1a2b9e --propose --reason="empty carts"
```

### `--accept`

`--accept`, for [`example`](#example). Accept a proposed example: pin it as proposed, and check it.

```sh
proptastic example c4f1a2b9e --accept
```

### `--remove`

`--remove`, for [`example`](#example). Take back a proposal, or an example proptastic pinned if its line hasn't changed.

```sh
proptastic example c4f1a2b9e --remove
```

### `--prune`

`--prune`, for [`corpus`](#corpus), [`example`](#example). Example: drop the counterexamples and proposals whose property has gone or whose line changed; corpus: drop the folders no property uses and the inputs that no longer decode, and keep at most 16 a property, those that catch the most mutants first.

```sh
proptastic corpus --prune
proptastic example --prune
```

### `--merge`

`--merge=DIR`, for [`corpus`](#corpus). Copy another corpus's entries in, such as CI's.

```sh
proptastic corpus --merge=ci-corpus
```

### `--report`

`--report=KIND[:PATH]`, for [`fuzz`](#fuzz), [`run`](#run). proptastic's own report of the run, beside the build's test report: json, html or sarif, each into report/ in proptastic's directory unless a path follows the kind, or none; json and html when not given. One of `json`, `html`, `sarif`, `none`.

```sh
proptastic fuzz --report=json
proptastic run --report=json
```

### `--format`

`--format=FORMAT`, for [`corpus`](#corpus), [`doctor`](#doctor), [`example`](#example), [`explain`](#explain), [`fuzz`](#fuzz), [`run`](#run). How proptastic answers: agent for coding agents, jsonl for tools; full on a terminal, concise elsewhere. One of `full`, `concise`, `agent`, `jsonl`. Also set by `PROPTASTIC_FORMAT` or `PROPTASTIC_AGENT`.

```sh
proptastic corpus --format=agent
proptastic doctor --format=agent
proptastic example c4f1a2b9e --format=agent
proptastic explain --format=agent
proptastic fuzz --format=agent
proptastic run --format=agent
```

### `--color`

`--color=WHEN`, for [`corpus`](#corpus), [`doctor`](#doctor), [`example`](#example), [`explain`](#explain), [`fuzz`](#fuzz), [`run`](#run). Sets PROPTASTIC_COLOR: whether what proptastic and the properties print is in colour, auto when not given. One of `auto`, `always`, `never`. Also set by `PROPTASTIC_COLOR` or `NO_COLOR` or `FORCE_COLOR`.

```sh
proptastic corpus --color=never
proptastic doctor --color=never
proptastic example c4f1a2b9e --color=never
proptastic explain --color=never
proptastic fuzz --color=never
proptastic run --color=never
```

### `--progress`

`--progress=STYLE`, for [`fuzz`](#fuzz). How fuzz shows it's searching; auto when not given. One of `auto`, `bar`, `counter`, `none`. Also set by `PROPTASTIC_PROGRESS`.

```sh
proptastic fuzz --for=30m --progress=counter
```

## Environment

- `PROPTASTIC_FORMAT`: Stands in for --format when it isn't given: full, concise, agent or jsonl.
- `PROPTASTIC_PROGRESS`: Stands in for --progress when it isn't given: auto, bar, counter or none.
- `PROPTASTIC_HEARTBEAT`: How often fuzz says it's still searching where there's no terminal: a duration, such as 30s or PT30S, or 0 for none; 30s when not set.
- `NO_COLOR`: No colour, unless --color says otherwise.
- `FORCE_COLOR`: Colour where auto wouldn't.
- `TERM`: dumb means no colour and no live block.
- `CI`: A model that can't start fails the run; example refuses to pin or accept.
- `PROPTASTIC_TERM_PROGRESS`: Whether fuzz shows its progress in the terminal's tab, true or false, over what the terminal says of itself.

## Exit codes

- **0**: Every property passed; fuzz searched for the time given and found nothing; explain, example and corpus did what was asked; doctor found nothing broken.
- **1**: A property failed, for fuzz with a new counterexample, or a refusal that did nothing, or a pinned line that didn't compile; for doctor, something is broken.
- **2**: A mistake in the command, a file or the environment, or a build proptastic couldn't read.
- **3**: The build, or a test that isn't a property, failed and no property did; for fuzz, it found nothing new, and a property already fails, on a pinned example, its saved counterexample or an input in its corpus, or an input hung.
- **4**: proptastic itself went wrong.
- **130**: fuzz or run was stopped with Ctrl-C: fuzz stops its search, says what it searched and keeps the corpus; run stops the build.
