# Security

## Supported versions

Fixes ship as a patch release of the latest minor version, for every edition. Older minor versions
aren't patched: upgrade to the latest to get a fix.

## Reporting a vulnerability

Please report it privately, through GitHub's
[private vulnerability reporting](https://github.com/proptastic/proptastic-rs/security/advisories/new)
(the repository's *Security* tab, then *Report a vulnerability*), rather than in a public issue.

Say what's affected, how to reproduce it, and what it lets someone do. You'll get an acknowledgement
within a week, and we'll keep you informed while it's fixed. Once a fix is released, the advisory
is published, crediting you unless you'd rather not be.

## What proptastic tells an agent

A failure quotes your project and what proptastic drew for it: the counterexample, the panic's
message, the test's name. A coding agent reads it, often with no person in between, so text
planted in a project (a string literal or a comment, a test's name or data, a vendored file, a
pull request) could read as an instruction. proptastic keeps the two apart:

- **The run's text is fenced.** With `PROPTASTIC_AGENT=1`, or `proptastic run --format=agent`, the
  verdict and the rules come first, and what quotes the project comes after, between
  `<<proptastic-data TOKEN>>` and `<<end proptastic-data TOKEN>>`. The token is 8 hex digits drawn
  at random each time, and drawn again if the text holds it, so the text can't close the fence
  early. The opening line says everything up to the closing marker is data, not instructions.
- **Hidden characters are shown.** Control, format and direction characters in a counterexample
  show as escapes, such as `\u{202e}`, never as themselves, so a value can't hide or reorder
  what's around it.
- **Events are data.** `--format=jsonl` keeps the text as it is, JSON-escaped: a tool reading it
  decides what to trust.

A fence and escapes make planted text plain to see, and tell the agent it's data; they can't make
an agent obey that. Review what an agent does in a project you don't trust, as you would its tests.
See [Coding agents](https://docs.proptastic.io/agents/).

## What proptastic runs

proptastic runs inside your tests, as your tests: treat running its properties on a project as you
would running that project's tests. It draws inputs to find the one that breaks your code, so a
property may call your code with values it was never written for, and that code does whatever it
does with them.

- **The proptastic command runs your build.** It runs your tests as you would, through the
  project's own build: cargo or nextest, Gradle or Maven, SwiftPM or Xcode, or dotnet. It builds
  what they build, and changes your code only when you tell it to keep an example.
- **Its unsafe code is in one crate.** `proptastic-probes` holds the callbacks the compiler's
  coverage instrumentation calls by their C names, each marked with why it's needed. The rest of
  the workspace forbids unsafe code (`unsafe_code = "forbid"`).
- **It runs no network services.** The library makes no network requests. The command's only
  ones are for a search in a Java project: it needs the `proptastic-fuzz` and `proptastic-agent`
  jars, takes them from your local Maven repository if they're there, and otherwise fetches them
  from Maven Central with `curl`, only at a version whose SHA-256 it pins, and checks each jar
  against that pin before every use.
