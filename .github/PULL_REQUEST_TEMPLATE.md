## What and why

<!-- What this changes, and why: what was wrong or missing. -->

## Checked

- [ ] `just check` passes
- [ ] A test that fails without the change
- [ ] A file in `changes/` if someone using proptastic would notice, not an edit to `CHANGELOG.md`
- [ ] Linux-only if it can be: code that needs macOS says why, and was run on one by hand
      (`gh workflow run ci.yml` or `xcode.yml`, `--ref <branch>`), as only that and the nightly use a Mac
