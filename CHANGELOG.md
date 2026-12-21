# Changelog

All notable changes to AuiUpdater are documented in this file. The format is
based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the
project follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [1.1.0] - 2026-12-21

### Added

- Local Instrument Sans and IBM Plex Mono typography for a consistent offline interface.
- A product-focused archive manifest with file details, version, SHA-256 and folder checks.
- An accessible compact navigation menu for small screens.

### Changed

- Redesigned every view with a graphite and brass visual system, clearer spacing, quieter statuses and stronger contrast.
- Improved Dashboard installation summaries, the Settings layout, backup tables and log filtering.
- Refined English and French interface copy and removed seconds from displayed timestamps.

### Fixed

- Increased color contrast and replaced layout-animated progress indicators with transform-based motion.

## [0.5.0] - 2026-12-19

### Added

- Detection of temporary folders left behind by an installation or restore
  interrupted by a crash or power loss: logged at startup and surfaced in the
  interface with recovery guidance (detection only, nothing is deleted or
  rolled back automatically).
- Persistent log file (`aui-updater.log` in the config folder, JSON lines,
  capped size): logs survive a restart and can be attached to a support
  request; the Logs view shows the file path.
- Error boundary around the interface: a render exception now shows a clear
  message and a reload button instead of a blank window.
- Focus trap in the modal dialogs (ConfirmDialog, DownloadPrompt,
  CloseDialog): Tab / Shift+Tab stay inside the dialog.
- ESLint, Prettier, `npm run check:versions` (version consistency across
  package.json / Cargo.toml / tauri.conf.json), Dependabot, a pull request
  template and this changelog.
- CI gates: lint, format check, version consistency, `npm audit` and
  `cargo audit` (RustSec) now run on every push and pull request.
- The Release workflow now runs the full verification suite on the tagged
  commit before building, and leaves the release as a **draft published
  manually** by a maintainer (no more automatic publication to all users).
- Single-instance guard (tauri-plugin-single-instance): a second launch
  focuses the existing window instead of running two instances that could
  interleave folder renames on the same game folders.
- Settings migration from the previous application identifier folder
  (`gg.atrocity.auiupdater`): updating across the identifier change keeps
  existing paths and preferences instead of silently resetting them, and
  the migration is logged. Existing settings are never overwritten.
- Accessibility linting (eslint-plugin-jsx-a11y) alongside the focus trap
  work.

### Changed

- The application identifier changes from `gg.atrocity.auiupdater` to
  `io.github.minchaka27.auiupdater` (the project is not affiliated with
  Atrocity). The config folder moves with it, but settings are **migrated
  automatically** from the old folder on first launch (logged); previously
  created backups remain on disk at their old location.
- The production CSP no longer allows `localhost:1420`; the dev server
  origins moved to `devCsp` (used only by `tauri dev`).
- Settings and update-cache files are written atomically (temporary file +
  rename); a corrupted `settings.json` now falls back to defaults with a
  logged warning instead of silently resetting every path.
- Backup retention is also applied after a restore (the safety backup
  created by a restore is now pruned like installation backups).
- A manual "Check for updates" click no longer triggers a Windows
  notification; only the background scheduler notifies.
- WoW installation detection also scans the root of every existing drive
  (D:, E:, …), not only the C: drive. Only fixed drives are probed
  (GetDriveTypeW), so disconnected network mappings cannot stall the scan
  on an SMB timeout.
- Log file trimming is serialized with appends (same mutex), so a trim can
  no longer race an append and lose entries; stale `.tmp*` files from an
  interrupted atomic write are cleaned at startup.
- The interrupted-operations banner uses a warning style instead of the
  error style.
- The Release `verify` job also runs the production dependency audits
  (`npm audit --omit=dev`, `cargo audit`), so a vulnerable dependency
  blocks a release exactly like it blocks CI. cargo-audit is installed
  from a prebuilt binary instead of compiled on every run.
- The NSIS installer hook reads `WebView2Loader.dll` from a profile-independent
  path (`target\WebView2Loader.dll`), fixing local debug builds.
- The Cargo package description is now in English (project language rule).

### Fixed

- docs/RELEASING.md described a `<app>_<version>_x64-setup.exe.zip` updater
  package that the release does not contain; the documented artifacts now
  match what the workflow actually publishes.
- SECURITY.md claimed builds were not published via an automatic update
  mechanism, contradicting README and RELEASING.md.

## [0.4.1] - 2026-12-19

### Fixed

- Preserve existing addons and fonts during pack installation.

## [0.4.0] - 2026-12-19

### Added

- Improved update workflow and tray behavior.

## [0.3.1] - 2026-12-19

### Fixed

- Release process fixes.

## [0.3.0] - 2026-12-19

### Added

- Application self-update from signed GitHub releases (tauri-plugin-updater).

## [0.2.1] - 2026-12-19

### Fixed

- Initial stabilization release.

## [0.2.0] - 2026-12-19

### Added

- Backups and restore, downloads monitoring.

## [0.1.0] - 2026-12-19

### Added

- First working version: dashboard, Retail/Forever install flow, settings,
  logs.

[Unreleased]: https://github.com/Minchaka27/AuiAutoUpdater/compare/v1.1.0...HEAD
[1.1.0]: https://github.com/Minchaka27/AuiAutoUpdater/compare/v1.0.1...v1.1.0
[0.5.0]: https://github.com/Minchaka27/AuiAutoUpdater/compare/v0.4.1...v0.5.0
[0.4.1]: https://github.com/Minchaka27/AuiAutoUpdater/compare/v0.4.0...v0.4.1
[0.4.0]: https://github.com/Minchaka27/AuiAutoUpdater/compare/v0.3.1...v0.4.0
[0.3.1]: https://github.com/Minchaka27/AuiAutoUpdater/compare/v0.3.0...v0.3.1
[0.3.0]: https://github.com/Minchaka27/AuiAutoUpdater/compare/v0.2.1...v0.3.0
[0.2.1]: https://github.com/Minchaka27/AuiAutoUpdater/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/Minchaka27/AuiAutoUpdater/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/Minchaka27/AuiAutoUpdater/releases/tag/v0.1.0
