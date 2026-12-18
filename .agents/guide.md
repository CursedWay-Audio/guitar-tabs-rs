# AGENTS.md — guitar-tabs-rs

> Canonical instructions for this repository, read by Claude Code, Codex and other
> agents. Keep it short: no file tree and no symbol index, they rot. Use `ls`, `grep`
> and the module docs instead.

guitar-tabs-rs is tablature and deterministic music generation for Rust. Licence: MIT OR Apache-2.0. This repository is public: nothing private
(credentials, host names, internal paths, other people's licensed material) goes in.

## Using the library

To use guitar-tabs rather than change it, read `docs/src/agents.md` (published as
https://cursedway-audio.github.io/guitar-tabs-rs/agents.html) or the whole book as one file,
https://cursedway-audio.github.io/guitar-tabs-rs/llms-full.txt.

## Layout

- `src/model.rs`, `src/edits.rs`, `src/selection.rs` — the immutable document model and deterministic edits.
- `src/format/` — one adapter per format, each behind a Cargo feature; the core builds with `thiserror` only.
- `src/generation/`, `src/inspect/`, `src/evaluation.rs` — generation, analysis and assessment; AI connectors are optional features and off by default.
- `extras/` — supplementary crates; `docs/` — the mdBook; `examples/` — runnable examples.

## Rules worth knowing

- Everything is deterministic: the same input and seed give the same score. Do not read the clock, the environment or an unseeded RNG.
- The core must not depend on a format adapter (`just core-only` checks it).
- The `gp` writer must produce files Guitar Pro 8 opens. Before changing `src/format/gp/write.rs`, `instrument.rs` or the track templates, read [Guitar Pro compatibility](../docs/src/formats.md#guitar-pro-compatibility), and open a regenerated file in Guitar Pro after the change.
- Public repository: no private corpora, licensed tablature or MIDI, or links to private projects. Read [CONTENT-POLICY.md](../CONTENT-POLICY.md) before adding fixtures.

## Gate

Run this before opening a pull request. CI runs the same checks.

```sh
just check   # fmt, clippy --all-features, tests, rustdoc -D warnings, core-only, source gates, file size
```

## Testing

Every feature and fix starts with a failing test: write the test, run it and see it fail, then change the
code until it passes. CI (`scripts/require-tests.py`) fails a pull request that changes production code
without changing a test; for a change that cannot have one (a pure move, a comment), write
`[skip-tests: <reason>]` in the pull request description.

Each non-`mod.rs` module has a sibling `foo_test.rs` (`scripts/check-source-gates.py` enforces it for changed files; escape hatch: `[skip-tests: reason]` in a commit message). Changed files stay at or below 700 lines. Add or update tests with every behaviour change; say in the pull request why
something cannot be tested.

## Workflow

- Work in a git worktree on a branch, never on `main`. Fetch and base the branch on the latest `origin/main`.
- `main` is protected: every change is a pull request with green CI. Never push to `main`.
- A large pull request (more than 200 changed lines without lockfiles, or more than 10 files) links an issue:
  `Closes #N`. Open the issue yourself when there is none, and also for a problem you find during other
  work or a request made in chat. CI checks it (`scripts/require-issue.py`); Dependabot is exempt.
- Open the pull request first, without auto-merge: `gh pr create --title "fix: what changed" --body-file body.md`.
  Run `/code-review` on it and fix the confirmed findings and push. Then mark the review done with a
  comment that names the current head:
  `gh pr comment <url> --body "<!-- code-review: done --> head $(git rev-parse HEAD): findings fixed"` (run from the branch's checkout, after the push).
  Only then turn auto-merge on: `gh pr merge --auto --squash`. If a session ends before that, the scheduled
  `rearm` job of the shared library (`dependabot-automerge.yml`) arms a pull request whose owner's marker
  names its current head, or merges it at once when it is already mergeable; a new commit voids the marker.
  To hold a marked pull request, convert it to a draft (turning auto-merge off is not enough). Then follow
  `gh pr checks --watch`; the Kilo review bot may comment but does not gate the merge (resolve its threads with `gh-pr-threads`). Never merge by hand or with `--admin`. Small tasks of one subsystem go into one pull
  request (`Closes #A`, `Closes #B`). Dependabot's pull requests get auto-merge from
  `dependabot-automerge.yml`; the same workflow arms a marked pull request as the owner (`RELEASE_TOKEN`).
- The check `code-review` is green only when the author's marker comment names the current head; Dependabot and
  release pull requests pass at once. The CI workflows come from `ansromanov/ci-workflows@v1`.
- Commit messages and pull request titles are [Conventional Commits](https://www.conventionalcommits.org)
  (`feat:`, `fix:`, `docs:`, `refactor:`, `ci:`, `chore:`); the changelog and versions come from them.
- Files stay at or below 800 production lines (`scripts/check-file-size.py`). Split the module; never raise
  the limit or add to `scripts/file-size-baseline.txt` (it can only shrink).
- Update the documentation in the same pull request as the behaviour: `docs/src` (mdBook), rustdoc and README.md.
- Releases are automatic except the decision to publish: `release-pr.yml` keeps the pull
  request `chore(release): vX.Y.Z` up to date once a day (03:00 UTC) and on demand (`gh workflow run
  release-pr.yml`), never on every merge (the version and the notes come from the Conventional Commits).
  Dispatch it only when a release is due (a security fix, a broken released version, a fix someone is
  waiting for, a deployment that needs the version) and say why in the run's summary or a comment.
  Only the owner merges it to publish. Never bump the version or write release notes by hand.
  A release is also published to crates.io (`CARGO_REGISTRY_TOKEN`).
- Never commit secrets. CI scans for them; a finding is a blocker, not noise.
