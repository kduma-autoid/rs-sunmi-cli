#!/usr/bin/env bash
# Export Sunmi credentials/settings for later steps (used by the composite actions).
# Inputs: INPUT_APP_ID, INPUT_APP_KEY, INPUT_BASE_URL, INPUT_POND
set -euo pipefail

put() {
  local name="$1" value="$2"
  [[ -n "$value" ]] || return 0
  if [[ "$value" == *$'\n'* ]]; then
    echo "::error::$name must be a single line"; exit 1
  fi
  printf '%s=%s\n' "$name" "$value" >> "$GITHUB_ENV"
}

if [[ -n "${INPUT_APP_KEY:-}" ]]; then
  echo "::add-mask::${INPUT_APP_KEY}"
fi
put SUNMI_APP_ID "${INPUT_APP_ID:-}"
put SUNMI_APP_KEY "${INPUT_APP_KEY:-}"
put SUNMI_BASE_URL "${INPUT_BASE_URL:-}"
put SUNMI_POND "${INPUT_POND:-}"
