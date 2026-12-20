# Releases

guitar-tabs uses Conventional Commits to choose SemVer increments. `feat` commits
bump the minor version, `fix` and `perf` bump the patch version, and breaking
changes bump the major version. `build`, `chore`, `ci`, `docs`, `refactor`, and
`test` commits do not create a release by themselves.

Once a day (03:00 UTC) and on demand (`gh workflow run release-pr.yml`), never on every merge,
`.github/workflows/release-pr.yml` computes the next version with
`git-cliff --bumped-version`, sets it in `Cargo.toml` and both lockfiles, adds the release to
`CHANGELOG.md`, and keeps the pull request `chore(release): vX.Y.Z` open with the release notes.
Merging it is the decision to publish: `release-tag.yml` tags the merge commit, and the tag
starts `release.yml`, which checks that the tag matches `Cargo.toml`, publishes the GitHub
Release and then the crate on [crates.io](https://crates.io/crates/guitar-tabs). Nobody bumps a
version or writes release notes by hand. An agent dispatches the workflow only when a release is due
(a security fix, a broken released version, a fix someone is waiting for, a deployment that needs the
version) and says why; only the owner merges the release pull request.

If a merged change broke the public API without a breaking marker, the release pull request's
`version matches the API change` check fails. Record the break with a follow-up breaking commit
(`!` in the type or a `BREAKING CHANGE:` footer) and dispatch `release-pr.yml` again; do not edit
the version or notes in the release branch, because the next run rewrites them from the commits.
