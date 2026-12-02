#!/usr/bin/env bash
# Install the `sunmi` CLI inside a GitHub Actions job (used by the composite actions).
#
# Inputs (environment):
#   INPUT_VERSION         `latest` (default), an exact version (1.2.3) or, with a registry,
#                         a constraint such as ^1.2
#   INPUT_REGISTRY        Serverless Registry base URL; when empty, GitHub releases are used
#   INPUT_REGISTRY_TOKEN  registry read token (optional for public packages)
#   INPUT_OIDC            `true` to authenticate to the registry with GitHub OIDC
#   INPUT_OIDC_PROJECT    project for OIDC tokens (optional)
#   INPUT_PACKAGE         registry package name (default tools/sunmi-cli)
#   INPUT_REPOSITORY      GitHub repository with releases (default kduma-autoid/rs-sunmi-cli)
#   INPUT_BINARY_PATH     use this local binary instead of downloading (testing)
#   GH_TOKEN              token for `gh release download`
# Outputs: version, path (written to $GITHUB_OUTPUT); the binary directory is added to $GITHUB_PATH.
set -euo pipefail

version="${INPUT_VERSION:-latest}"
version="${version#v}"
package="${INPUT_PACKAGE:-tools/sunmi-cli}"
repository="${INPUT_REPOSITORY:-kduma-autoid/rs-sunmi-cli}"

case "${RUNNER_OS:-$(uname -s)}" in
  Linux) os=linux ;;
  macOS | Darwin) os=macos ;;
  Windows | MINGW* | MSYS* | CYGWIN*) os=windows ;;
  *) echo "::error::unsupported runner OS ${RUNNER_OS:-}"; exit 1 ;;
esac
case "${RUNNER_ARCH:-$(uname -m)}" in
  X64 | x86_64 | amd64) arch=x86_64 ;;
  ARM64 | arm64 | aarch64) arch=arm64 ;;
  *) echo "::error::unsupported runner architecture ${RUNNER_ARCH:-}"; exit 1 ;;
esac
case "$os/$arch" in
  linux/x86_64) target=x86_64-unknown-linux-musl ;;
  linux/arm64) target=aarch64-unknown-linux-musl ;;
  macos/x86_64) target=x86_64-apple-darwin ;;
  macos/arm64) target=aarch64-apple-darwin ;;
  windows/x86_64) target=x86_64-pc-windows-msvc ;;
  windows/arm64) target=x86_64-pc-windows-msvc ;; # runs under emulation
esac
exe=sunmi
[[ "$os" == windows ]] && exe=sunmi.exe

work="${RUNNER_TEMP:-/tmp}/sunmi-install-$$"
rm -rf "$work"
mkdir -p "$work"

if [[ -n "${INPUT_BINARY_PATH:-}" ]]; then
  src="$INPUT_BINARY_PATH"
  resolved="$("$src" --version | awk '{print $2}')"
elif [[ -n "${INPUT_REGISTRY:-}" ]]; then
  command -v sreg >/dev/null || { echo "::error::sreg is not installed"; exit 1; }
  export REGISTRY_URL="$INPUT_REGISTRY"
  export REGISTRY_TOKEN="${INPUT_REGISTRY_TOKEN:-}"
  auth=()
  if [[ "${INPUT_OIDC:-false}" == "true" ]]; then
    auth=(--oidc)
    [[ -n "${INPUT_OIDC_PROJECT:-}" ]] && auth+=(--oidc-project "$INPUT_OIDC_PROJECT")
  fi
  label_arch="$arch"
  [[ "$os/$arch" == windows/arm64 ]] && label_arch=x86_64
  sreg generic get "$package" "$version" \
    --label "os=$os" --label "arch=$label_arch" --sole --out "$work/" ${auth[@]+"${auth[@]}"}
  archive="$(find "$work" -maxdepth 1 -type f -name 'sunmi-v*' | head -n1)"
  [[ -n "$archive" ]] || { echo "::error::no archive downloaded from the registry"; exit 1; }
else
  command -v gh >/dev/null || { echo "::error::the GitHub CLI (gh) is required to download releases"; exit 1; }
  tag=()
  [[ "$version" != latest ]] && tag=("v$version")
  gh release download ${tag[@]+"${tag[@]}"} --repo "$repository" --dir "$work" \
    --pattern "sunmi-v*-${target}.tar.gz" --pattern "sunmi-v*-${target}.zip" --pattern "sunmi-v*-${target}.*.sha256"
  archive="$(find "$work" -maxdepth 1 -type f \( -name '*.tar.gz' -o -name '*.zip' \) | head -n1)"
  [[ -n "$archive" ]] || { echo "::error::no release archive for ${target}"; exit 1; }
  if [[ -f "${archive}.sha256" ]]; then
    expected="$(awk '{print $1}' "${archive}.sha256")"
    if command -v sha256sum >/dev/null; then actual="$(sha256sum "$archive" | awk '{print $1}')"; else actual="$(shasum -a 256 "$archive" | awk '{print $1}')"; fi
    [[ "$expected" == "$actual" ]] || { echo "::error::checksum mismatch for $(basename "$archive")"; exit 1; }
  fi
fi

if [[ -z "${src:-}" ]]; then
  name="$(basename "$archive")"
  resolved="$(sed -E 's/^sunmi-v(.+)-'"$target"'\.(tar\.gz|zip)$/\1/' <<<"$name")"
  [[ "$resolved" != "$name" ]] || resolved="$(sed -E 's/^sunmi-v([^-]+(-[A-Za-z]+\.[0-9]+)?)-.*/\1/' <<<"$name")"
  case "$archive" in
    *.zip) (cd "$work" && (unzip -q "$archive" 2>/dev/null || 7z x -y "$archive" >/dev/null)) ;;
    *) tar -xzf "$archive" -C "$work" ;;
  esac
  src="$(find "$work" -type f -name "$exe" | head -n1)"
  [[ -n "$src" ]] || { echo "::error::$exe not found in $(basename "$archive")"; exit 1; }
fi

dest="${RUNNER_TOOL_CACHE:-$HOME/.local/share}/sunmi/${resolved}/${arch}"
mkdir -p "$dest"
cp "$src" "$dest/$exe"
chmod +x "$dest/$exe"
rm -rf "$work"

echo "$dest" >> "${GITHUB_PATH:-/dev/null}"
{
  echo "version=${resolved}"
  echo "path=${dest}/${exe}"
} >> "${GITHUB_OUTPUT:-/dev/null}"
echo "Installed sunmi ${resolved} to ${dest}"
