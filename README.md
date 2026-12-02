# rs-sunmi-cli

`sunmi` is a command-line tool, written in Rust, for the [Sunmi OpenAPI](https://docs.sunmi.com/en-US/cdixeghjk491/faceghjk502).
It publishes Android apps to the **Sunmi App Store** and manages them from your terminal or CI.

- Covers the whole App Store OpenAPI. It wraps the categories, terminals and languages lists, APK and image uploads, app create/show/update/remove, version upgrade/list/deploy, and audit status/wait.
- `publish` reads a declarative `sunmi.toml`. It creates the app if it does not exist yet, otherwise it uploads the APK as a new version. It can wait for the audit result.
- Ships GitHub Actions to install the tool, publish, sync the listing and wait for audits.
- Ships as single static binaries for Linux, macOS and Windows.

The repository also contains two reusable crates: [`sunmi-openapi`](crates/sunmi-openapi) (signed HTTP client) and [`sunmi-appstore`](crates/sunmi-appstore) (typed App Store API).

## Installation

**GitHub Actions**: use [`setup`](#github-actions).

**Serverless Registry**:

```bash
sreg generic get tools/sunmi-cli latest --label os=macos --label arch=arm64 --sole --out sunmi.tar.gz
```

**GitHub releases**: download the archive for your platform from [Releases](https://github.com/kduma-autoid/rs-sunmi-cli/releases).

**From source**:

```bash
cargo install --git https://github.com/kduma-autoid/rs-sunmi-cli sunmi-cli
```

## Credentials

Get an App ID and App Key from the Sunmi developer portal. Pass them through environment variables:

```bash
export SUNMI_APP_ID=...
export SUNMI_APP_KEY=...
```

or store them in a profile in `~/.config/sunmi/config.toml` (written with `0600` permissions):

```bash
sunmi config set --app-id <ID>          # asks for the key on stdin
sunmi config set --name prod --app-id <ID> --pond private
sunmi --profile prod appstore dict terminals
```

Flags and environment variables override the profile:

| Setting | Flag | Environment variable |
|---|---|---|
| App ID | `--app-id` | `SUNMI_APP_ID` |
| App Key | `--app-key` | `SUNMI_APP_KEY` |
| Profile | `--profile` | `SUNMI_PROFILE` |
| API base URL | `--base-url` | `SUNMI_BASE_URL` |
| Config file | `--config` | `SUNMI_CONFIG` |
| Store pool | `--pond` | `SUNMI_POND` |

## Quick start

```bash
sunmi appstore init --package com.example.app   # writes sunmi.toml with reference lists
sunmi appstore validate                         # local checks, no network
sunmi appstore publish --dry-run                # shows the plan, uploads nothing
sunmi appstore publish --apk app-release.apk --update-content-file CHANGELOG-latest.md --wait
```

## The manifest

`sunmi.toml` lives in the app repository. Relative paths are resolved against its directory.
See [`examples/sunmi.toml`](examples/sunmi.toml) for a commented example.

| Key | Description |
|---|---|
| `package_name` | Android package name |
| `pond` | `public` (default) or `private` store |
| `category` | category name or `cf_id` (`dict categories`) |
| `terminals` | terminal model names (`dict terminals`) |
| `area` | `mainland`, `hk_mo_tw`, `overseas` (or 1/2/3) |
| `visibility` | `all` or `own_channel` |
| `notify_url` | audit callback URL (≤ 100 characters) |
| `[listing]` | `name`, `introduction` / `introduction_file`, `icon`, `screenshots_vertical`, `screenshots_horizontal` (≤ 5 each) |
| `[listing.translations.<code>]` | `name`, `introduction`; `<code>` is a language code (`en_US`) or a `lan_id` (`dict languages`) |
| `[release]` | `apk`, `remarks` (10–200), `update_content` / `update_content_file` (3–2500), `deployment` (`full`/`gray`), `key_uuid` |
| `[release.gray]` | `msn_list`, `msn_file`, `percent`, `entity_ids`, `start_time`, `time_zone`, `locations`, `release_mode` |

The matching command-line flags (`--apk`, `--update-content`, `--remarks`, `--deployment`, `--gray-*`, …) override every release field.

## Commands

All App Store commands are under `sunmi appstore` (alias `sunmi as`). Add `--json` for machine-readable output on stdout. Progress and status messages go to stderr.

| Command | API |
|---|---|
| `dict categories [--lang en\|zh]` / `dict terminals` / `dict languages` | getClassifyList / getTerminalList / getLanguageList |
| `upload apk <FILE>` / `upload image <FILE> --kind icon\|vscreenshot\|hscreenshot` | uploadApk / uploadImage |
| `app show <PKG>` | getAppDetail |
| `app create` | uploads + createApp |
| `app update` / `sync-listing` | uploads + updateAppDetail |
| `app remove <PKG> [--yes]` | removeApp |
| `version upgrade [--apk FILE \| --apk-uuid UUID] [--wait]` | uploadApk + upgradeAppVersion |
| `version list <PKG> [--history]` | getAppNewestVersionInfo |
| `version deploy <PKG> --version-code N --full\|--gray [--gray-status pause\|resume]` | updateAppVersionDetail |
| `audit status <PKG>...` | getAuditResult (split into batches of 100) |
| `audit wait <PKG> [--type upgrade] [--version-code N]` | polls getAuditResult |
| `publish` | create-or-upgrade from the manifest |
| `validate` | local manifest validation |
| `init` | manifest template |

Exit codes: `0` success, `1` error, `2` audit rejected, `3` timed out waiting for the audit.

`publish` with an existing app also does these checks:

- It verifies that the APK package name matches the manifest.
- It verifies that the new version code is higher than the live one.

`audit wait --version-code` reports approval only when that version is live.

## GitHub Actions

| Action | Purpose |
|---|---|
| `kduma-autoid/rs-sunmi-cli/setup@v0` | install `sunmi`, optionally export credentials |
| `kduma-autoid/rs-sunmi-cli/publish@v0` | `sunmi appstore publish` with outputs and a job summary |
| `kduma-autoid/rs-sunmi-cli/sync-listing@v0` | `sunmi appstore sync-listing` |
| `kduma-autoid/rs-sunmi-cli/audit@v0` | `audit status` / `audit wait` |

While the project is 0.x, `@v0` follows the newest 0.x release and minor releases may contain breaking changes. Pin an exact tag (e.g. `@v0.1.0`) for stability.

`publish`, `sync-listing` and `audit` install the CLI themselves when it is not on `PATH`.
By default they download it from GitHub releases. Set `registry` (plus `registry-token` or `registry-oidc: true`) to download from the Serverless Registry instead.

```yaml
name: Sunmi App Store
on:
  push:
    tags: ['v*']

jobs:
  publish:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: actions/setup-java@v4
        with: { distribution: temurin, java-version: 17 }
      - run: ./gradlew assembleRelease

      - id: sunmi
        uses: kduma-autoid/rs-sunmi-cli/publish@v0
        with:
          app-id: ${{ secrets.SUNMI_APP_ID }}
          app-key: ${{ secrets.SUNMI_APP_KEY }}
          apk: app/build/outputs/apk/release/app-release.apk
          update-content-file: CHANGELOG-latest.md
          wait: true
          wait-timeout: 4h

      - run: echo "Published ${{ steps.sunmi.outputs.version-name }} (${{ steps.sunmi.outputs.audit-status }})"
```

Publish outputs:

- `action`
- `package-name`
- `version-code`
- `version-name`
- `apk-uuid`
- `audit-status`
- `result` (the full JSON)

To install from the Serverless Registry and run custom commands:

```yaml
      - uses: kduma-autoid/rs-sunmi-cli/setup@v0
        with:
          version: ^0.1
          registry: ${{ vars.REGISTRY_URL }}
          registry-token: ${{ secrets.REGISTRY_TOKEN }}
          app-id: ${{ secrets.SUNMI_APP_ID }}
          app-key: ${{ secrets.SUNMI_APP_KEY }}
      - run: sunmi appstore version list com.example.app --history
```

## Development

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all
```

The API tests run against a mocked server (`wiremock`). The signature test uses a vector computed with the official Python SDK.

### Releasing

Run the **Release** workflow (Actions → Release → Run workflow) and pick `patch`, `minor`, `major`, `prerelease` or an explicit version. The workflow then does the following:

1. Bumps the workspace version, moves the `Unreleased` section of `CHANGELOG.md` under the new version, updates `Cargo.lock`, runs the tests, commits `chore(release): vX.Y.Z` and pushes the `vX.Y.Z` tag.
2. Builds binaries for these targets:
   - `x86_64`/`aarch64-unknown-linux-musl`
   - `x86_64`/`aarch64-apple-darwin`
   - `x86_64-pc-windows-msvc`
3. Publishes the binaries to the Serverless Registry as the generic package `tools/sunmi-cli`. Each archive gets the labels `os`, `arch`, `target` and `format`.
4. Creates a GitHub release with the archives and checksums. It also moves the major tag (`v0` while the project is 0.x) used by the actions.

Repository configuration:

| Name | Kind | Purpose |
|---|---|---|
| `REGISTRY_URL` | variable | registry base URL (required) |
| `REGISTRY_TOKEN` | secret | publish token; without it GitHub OIDC is used |
| `REGISTRY_PACKAGE` | variable | package name, default `tools/sunmi-cli` |
| `REGISTRY_OIDC_PROJECT` | variable | OIDC project, optional |

The release workflow pushes to `main`. If `main` is protected, allow GitHub Actions to bypass the protection.

## License

MIT
