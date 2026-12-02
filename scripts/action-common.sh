#!/usr/bin/env bash
# Helpers sourced by the composite actions' run steps.

# Credentials given as action inputs take precedence over the environment.
if [[ -n "${SUNMI_APP_ID_INPUT:-}" ]]; then export SUNMI_APP_ID="$SUNMI_APP_ID_INPUT"; fi
if [[ -n "${SUNMI_APP_KEY_INPUT:-}" ]]; then
  echo "::add-mask::${SUNMI_APP_KEY_INPUT}"
  export SUNMI_APP_KEY="$SUNMI_APP_KEY_INPUT"
fi

# Split a comma/newline separated list, trimming blanks.
split_list() {
  tr ',' '\n' <<<"$1" | sed -e 's/^[[:space:]]*//' -e 's/[[:space:]]*$//' | sed '/^$/d'
}

# Write a (possibly multi-line) step output.
set_output() {
  local name="$1" value="$2" delim
  delim="EOF_$(od -An -N8 -tx1 /dev/urandom | tr -d ' \n')"
  {
    echo "${name}<<${delim}"
    echo "$value"
    echo "$delim"
  } >> "$GITHUB_OUTPUT"
}
