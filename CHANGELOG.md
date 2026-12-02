# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added
- `sunmi appstore` commands covering the whole Sunmi App Store OpenAPI: dictionaries,
  APK/image upload, create/show/update/remove app, version upgrade/list/deploy,
  audit status/wait.
- `sunmi appstore publish` (create-or-upgrade from `sunmi.toml`), `sync-listing`,
  `validate`, `init`.
- Composite GitHub Actions: `setup`, `publish`, `sync-listing`, `audit`.
- Release workflow publishing binaries to the Serverless Registry as a generic package.
