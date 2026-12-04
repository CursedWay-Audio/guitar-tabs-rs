#!/usr/bin/env bash
# Writes the release version X.Y.Z into the version files; scripts/release-pr.sh calls it.
set -euo pipefail
v="${1:?usage: set-version.sh X.Y.Z}"
perl -0pi -e 's/^version = "[^"]+"/version = "'"$v"'"/m' Cargo.toml
cargo update --workspace --quiet
# extras/ depends on the crate by path and has its own lockfile.
(cd extras && cargo update -p guitar-tabs --quiet)
