# proptastic's contract, pinned

proptastic's contract, `contract/v1.json` in
[proptastic/proptastic](https://github.com/proptastic/proptastic), states once what every edition
of the library and this CLI share: the words, the decisions, the manifest, the settings, and each
edition's bindings. The CLI is held to it by `crates/proptastic-cli/tests/contract.rs`.

proptastic/proptastic is private, and a workflow's token reads only its own repository, so the
contract is kept here as a copy:

- [`v1.json`](v1.json): the file, exactly as it is at the pinned commit. Never edit it.
- [`contract.mjs`](contract.mjs) and [`docs-check.mjs`](docs-check.mjs): the two scripts every
  edition runs against the contract, its adoption and release rule and the docs it asks of every
  edition, exactly as they are at the pinned commit. Never edit them either.
- [`serve/SHA256SUMS`](serve/SHA256SUMS): the release of
  [proptastic-contract](https://github.com/proptastic/proptastic-contract) this edition follows,
  the rules that are also programs. `scripts/fetch-serve.sh` fetches the one for your system, and
  `crates/proptastic/tests/bound_names.rs` compares with it. To follow another release, replace
  the file with that release's `SHA256SUMS`.
- [`pin.json`](pin.json): the commit, its date, and each copy's SHA-256, which the test checks.

```sh
just pin-contract            # proptastic main, as it is now
just pin-contract b927a6a    # a commit, or a branch
just contract                # the check
```

`just pin-contract` needs `gh`, signed in with access to proptastic/proptastic. A contract change
the CLI depends on merges first, then the pull request that moves the pin, back to back once it's
green, as mutastic's editions move theirs.
