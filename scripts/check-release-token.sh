#!/usr/bin/env bash
# Tells the release workflows whether RELEASE_TOKEN can be used (#107). A token that is missing,
# expired, revoked or not valid for the organisation makes the release jobs skip with a warning
# instead of failing on main: the release workflows stay no-op and green without a working token.
#
# Reads GH_TOKEN (the RELEASE_TOKEN secret) and GITHUB_REPOSITORY; writes `ok=true` or `ok=false`
# to $GITHUB_OUTPUT (stdout when unset). Always exits 0. Needs gh.
set -uo pipefail

out=${GITHUB_OUTPUT:-/dev/stdout}
repo=${GITHUB_REPOSITORY:-}

if [[ -z "${GH_TOKEN:-}" ]]; then
  echo "::warning::RELEASE_TOKEN is not set; skipping the release step."
  echo "ok=false" >>"$out"
  exit 0
fi
if ! name=$(gh api "repos/$repo" -q .full_name 2>/dev/null) || [[ -z "$name" ]]; then
  echo "::warning::RELEASE_TOKEN cannot read $repo (expired, revoked or not valid for this organisation); skipping the release step."
  echo "ok=false" >>"$out"
  exit 0
fi
echo "ok=true" >>"$out"
