#!/usr/bin/env bash
# Compute the next version and write it to the workspace Cargo.toml and CHANGELOG.md.
# Usage: scripts/bump-version.sh <major|minor|patch|prerelease|X.Y.Z[-pre]> [preid]
# Prints the new version on stdout.
set -euo pipefail

bump="$1"
preid="${2:-rc}"

current="$(sed -n '/^\[workspace.package\]/,/^\[/{s/^version = "\(.*\)"/\1/p;}' Cargo.toml | head -n1)"
if [[ -z "$current" ]]; then
  echo "cannot read [workspace.package] version from Cargo.toml" >&2
  exit 1
fi

re='^([0-9]+)\.([0-9]+)\.([0-9]+)(-([0-9A-Za-z-]+)\.([0-9]+))?$'
if [[ ! "$current" =~ $re ]]; then
  echo "unsupported current version: $current" >&2
  exit 1
fi
major="${BASH_REMATCH[1]}"; minor="${BASH_REMATCH[2]}"; patch="${BASH_REMATCH[3]}"
cur_pre="${BASH_REMATCH[5]:-}"; cur_pre_n="${BASH_REMATCH[6]:-}"

case "$bump" in
  major) next="$((major + 1)).0.0" ;;
  minor) next="${major}.$((minor + 1)).0" ;;
  patch)
    if [[ -n "$cur_pre" ]]; then next="${major}.${minor}.${patch}"; else next="${major}.${minor}.$((patch + 1))"; fi ;;
  prerelease)
    if [[ -n "$cur_pre" && "$cur_pre" == "$preid" ]]; then
      next="${major}.${minor}.${patch}-${preid}.$((cur_pre_n + 1))"
    elif [[ -n "$cur_pre" ]]; then
      next="${major}.${minor}.${patch}-${preid}.1"
    else
      next="${major}.${minor}.$((patch + 1))-${preid}.1"
    fi ;;
  *)
    if [[ "$bump" =~ $re ]]; then next="$bump"; else echo "invalid bump: $bump" >&2; exit 1; fi ;;
esac

# Workspace version and the versions of internal path dependencies.
sed -i.bak -E \
  -e "/^\[workspace.package\]/,/^\[/ s/^version = \".*\"/version = \"${next}\"/" \
  -e "s/^(sunmi-(openapi|appstore) = \{ path = \"[^\"]+\", version = )\"[^\"]+\"/\1\"${next}\"/" \
  Cargo.toml
rm -f Cargo.toml.bak

if [[ -f CHANGELOG.md ]] && grep -q '^## \[Unreleased\]' CHANGELOG.md; then
  today="$(date -u +%Y-%m-%d)"
  sed -i.bak -E "s/^## \[Unreleased\]/## [Unreleased]\n\n## [${next}] - ${today}/" CHANGELOG.md
  rm -f CHANGELOG.md.bak
fi

echo "$next"
