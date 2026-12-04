# Releases

guitar-tabs uses Conventional Commits to choose SemVer increments. `feat` commits
bump the minor version, `fix` and `perf` bump the patch version, and breaking
changes bump the major version. `build`, `chore`, `ci`, `docs`, `refactor`, and
`test` commits do not create a release by themselves.

After every merge to `main`, `.github/workflows/release-pr.yml` computes the next version with
`git-cliff --bumped-version`, sets it in `Cargo.toml` and both lockfiles, adds the release to
`CHANGELOG.md`, and keeps the pull request `chore(release): vX.Y.Z` open with the release notes.
Merging it is the decision to publish: `release-tag.yml` tags the merge commit, and the tag
starts `release.yml`, which checks that the tag matches `Cargo.toml`, publishes the GitHub
Release and then the crate on [crates.io](https://crates.io/crates/guitar-tabs). Nobody bumps a
version or writes release notes by hand.
