#!/usr/bin/env bash
# Print the CHANGELOG.md section of a version. Usage: scripts/release-notes.sh <version>
set -euo pipefail
version="$1"
awk -v v="$version" '
  $0 ~ "^## \\[" v "\\]" { found = 1; next }
  found && /^## \[/ { exit }
  found { print }
' CHANGELOG.md | sed -e '/./,$!d'
