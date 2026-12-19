# Project Instructions

## Language rule (mandatory)

**All public-facing text of this project MUST be written in English.** This applies to, without limitation:

- User interface (labels, buttons, messages, tooltips, error messages, dialogs)
- Documentation (README, docs/, CONTRIBUTING, SECURITY, etc.)
- Release notes, changelogs, tags and GitHub releases
- Comments and text visible in distributed artifacts (dist/, installers, notifications)
- Any content intended for users, contributors, or the public

Internal code identifiers, commit messages, and private working notes may be in French if preferred, but anything a user or the public can see must be English.

When creating or editing any file, always verify that user-visible strings comply with this rule.

---

## Project overview

**AuiUpdater** is an unofficial, free and open-source Windows desktop companion for locally installing **atrocityUI** packs on two World of Warcraft installations:

- **Retail / main game**: `World of Warcraft\_retail_`
- **WoW Forever**: `World of Warcraft\_forever_`

The app contains no atrocityUI pack and does not bypass the official site's subscription. Users download packs manually from [atrocity.gg/perks](https://atrocity.gg/perks); AuiUpdater detects the ZIP in Downloads, inspects it, and assists with installation.

**Key constraints:**
- Not affiliated with or endorsed by Atrocity or Blizzard.
- MIT license (does not cover atrocityUI files/trademark).
- Never bypass access controls, read cookies/credentials, or automate downloads from atrocity.gg.
- Never commit any pack, profile, string, or Atrocity credential.

---

## Tech stack

| Layer | Technology |
|-------|-----------|
| Frontend | React 19 + TypeScript + Vite 5 |
| Backend | Rust (Tauri 2) |
| Desktop | Tauri 2 (Windows, NSIS installer, tray icon, WebView2) |
| Tests (front) | Vitest |
| Tests (back) | `cargo test` (built-in) |
| Linting (back) | `cargo clippy` + `cargo fmt` |
| Icons | lucide-react |
| HTTP client (Rust) | reqwest (rustls-tls) |
| Archive handling | zip crate (deflate), SHA-256 via sha2 |

**Prerequisites:** Windows 10/11, Node.js 22, stable Rust, WebView2.

---

## Project structure

```
AuiUpdater/
├── src/                          # React frontend
│   ├── App.tsx                   # Root component, view routing, download prompt
│   ├── main.tsx                  # Entry point
│   ├── types.ts                  # TS types mirroring Rust serde contracts (camelCase)
│   ├── styles.css                # Global styles
│   ├── components/               # Shared UI (Button, Sidebar, Toast, ConfirmDialog, DownloadPrompt, ui)
│   ├── views/                    # Page views
│   │   ├── DashboardView.tsx     # Overview, update check
│   │   ├── GameView.tsx          # Retail/Forever install flow (shared for both flavors)
│   │   ├── BackupsView.tsx       # Backup list & restore
│   │   ├── SettingsView.tsx      # Paths, backup root, downloads monitoring, version source
│   │   └── LogsView.tsx          # Session logs
│   ├── i18n/                     # Internationalization (en.ts, fr.ts, index.ts)
│   └── lib/                      # Utilities
│       ├── tauri.ts              # Tauri invoke wrappers + web preview mode
│       ├── format.ts             # Formatting & error helpers
│       └── url.ts                # URL helpers
├── src-tauri/                    # Rust backend (Tauri)
│   ├── src/
│   │   ├── lib.rs                # Tauri commands, AppState, background watchers, tray
│   │   ├── main.rs               # Binary entry point
│   │   ├── model.rs              # Shared types (Flavor, Settings, GameStatus, etc.)
│   │   ├── archive.rs            # ZIP inspection, SHA-256, path validation, extraction
│   │   ├── installer.rs          # Install/restore/backup logic, rollback, transaction journal
│   │   ├── fsutil.rs             # Filesystem helpers (canonicalize, copy, link detection)
│   │   ├── downloads.rs          # Downloads folder watcher (stable scan detection)
│   │   ├── updates.rs            # Version check (official changelog / custom manifest)
│   │   └── error.rs              # CoreError / CoreResult types
│   ├── Cargo.toml
│   ├── tauri.conf.json           # Window, CSP, bundle (NSIS) config
│   ├── capabilities/default.json # Tauri permissions
│   └── icons/                    # App icons
├── docs/
│   ├── MANIFEST.md               # Version sources (changelog API, custom manifest, ZIP marker)
│   ├── RELEASING.md              # Signed release process & app self-update
│   └── TESTING.md                # Test strategy & validation checklist
├── public/                       # Static assets
├── dist/                         # Frontend build output (gitignored)
├── index.html
├── package.json
├── vite.config.ts
├── tsconfig.json / tsconfig.node.json
├── README.md
├── CONTRIBUTING.md
├── SECURITY.md
├── THIRD_PARTY_NOTICES.md
└── LICENSE                       # MIT
```

---

## Architecture & key concepts

### Flavors
Two game installations are supported, defined by the `Flavor` enum (Rust) / `'retail' | 'forever'` (TS):
- `Retail` → folder `_retail_`
- `Forever` → folder `_forever_`

### Tauri command contract
Frontend `src/types.ts` mirrors Rust serde structs. **Serde uses `camelCase`** — JS keys must match serialized Rust field names exactly. Commands are defined in `src-tauri/src/lib.rs` via `#[tauri::command]` and registered in `invoke_handler!`.

Key commands: `load_settings`, `save_settings`, `detect_installations`, `validate_game_folder`, `inspect_archive`, `install_archive`, `list_backups`, `restore_backup`, `read_logs`, `check_for_updates`, `is_wow_running`, `pending_downloads`, `dismiss_download`, `open_download_page`.

### Background tasks (spawned in `lib.rs` `setup`)
- **Download watcher** (`start_download_watcher`): scans the configured Downloads folder every 3s, requires 2 stable scans, inspects ZIPs for `Interface/` + `Fonts/`, notifies via Windows toast.
- **Update scheduler** (`start_update_scheduler`): periodic version checks against the official changelog or custom manifest (default 12h interval, `0` disables).

### Web preview mode
When running outside Tauri (e.g. `npm run dev` in a browser), `src/lib/tauri.ts` provides a **preview mode**: reads return fake data clearly marked as such; real actions (install, restore) fail explicitly. **Never fake a success.**

### i18n
Two locales: `en` (default) and `fr`. Detected from OS/WebView language, with a manual override (Auto / English / Français) in Settings → Preferences, persisted in localStorage (`aui-updater-locale`). Translation files: `src/i18n/en.ts`, `src/i18n/fr.ts`. Use the `t()` function from `src/i18n/index.ts`.

---

## Build & run commands

```bash
# Install dependencies
npm install

# Frontend dev server only (browser preview mode)
npm run dev

# Full Tauri app in dev mode
npm run tauri:dev

# Production build
npm run build          # Frontend (tsc + vite build)
npm run tauri:build    # Full Tauri bundle (NSIS installer)
```

## Verification commands (run before any PR)

```bash
npm run test              # Frontend tests (Vitest)
npm run build             # TypeScript + Vite build (checks contracts)
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo test --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
```

---

## Coding conventions & rules

### General
- **All user-visible strings in English** (see Language rule above).
- Keep explicit error messages and confirmation dialogs before any destructive operation.
- Never weaken path checks, SHA-256 verification, or safety guardrails to let a pack through.

### Frontend (React/TS)
- Types in `src/types.ts` must mirror Rust serde contracts exactly (camelCase).
- Use the `t()` function from i18n for all user-facing text — never hardcode strings in components.
- Tauri calls go through `src/lib/tauri.ts` wrappers, not direct `invoke` calls in components.
- Preview mode must never fake a successful action.

### Backend (Rust)
- Changes to the file engine (`archive.rs`, `installer.rs`, `fsutil.rs`) **must** be accompanied by tests using synthetic folders and ZIPs.
- Use `CoreError`/`CoreResult` from `error.rs` for error handling.
- Never log secrets, cookies, or credentials.
- Test failure and restoration paths, not just the nominal case.
- SHA-256 buffers must be heap-allocated (a 1 MiB stack buffer caused a Windows stack overflow — regression test exists).

### Security guardrails (do not weaken)
- ZIP inspection refuses absolute paths, `..` traversals, symbolic links, and entries outside `Interface/`/`Fonts/`.
- Backups must be outside the WoW folder.
- SHA-256 is re-verified before replacement.
- Disk space is checked on WoW and backup volumes before installation.
- Windows reparse points / symbolic links are refused in copied folders.
- WoW must be closed before install/restore (detected via `tasklist`).
- Version manifest URLs must be HTTPS (except loopback for tests), no credentials in URLs, max 10 redirects, 1 MB response limit.
- Installation uses external backup + rollback on handled errors.

### Testing
- Rust tests use only temporary folders and synthetic ZIPs — **never** use real Atrocity paid files.
- Frontend tests cover formatting and error helpers.
- See `docs/TESTING.md` for the full validation checklist before release.

---

## What not to do

- Do not commit any atrocityUI pack, profile, string, or credential.
- Do not bypass atrocity.gg access controls or automate downloads.
- Do not read cookies, credentials, or browser history.
- Do not drive clicks in the browser.
- Do not add the `aui-updater-version.json` marker to official packs without the author's agreement.
- Do not weaken security checks (path validation, hash verification, link/refuse rules).
- Do not hardcode user-facing strings — use i18n.
- Do not fake success in preview mode.

---

## Key files reference

| File | Purpose |
|------|---------|
| `src-tauri/src/lib.rs` | Tauri commands, AppState, background tasks, tray icon |
| `src-tauri/src/installer.rs` | Install/restore/backup engine with rollback |
| `src-tauri/src/archive.rs` | ZIP inspection, extraction, SHA-256 |
| `src-tauri/src/fsutil.rs` | Filesystem safety (canonicalize, link detection, copy) |
| `src-tauri/src/downloads.rs` | Downloads folder watcher |
| `src-tauri/src/updates.rs` | Version check (changelog / manifest) |
| `src-tauri/src/model.rs` | Shared types, Flavor enum, constants |
| `src/types.ts` | Frontend types mirroring Rust contracts |
| `src/lib/tauri.ts` | Tauri invoke wrappers + preview mode |
| `src/i18n/` | Translations (en, fr) |
| `src-tauri/tauri.conf.json` | Window, CSP, NSIS bundle config |
| `docs/MANIFEST.md` | Version source formats |
| `docs/RELEASING.md` | Signed release process & app self-update (tauri-plugin-updater) |
| `docs/TESTING.md` | Test strategy & release checklist |
| `SECURITY.md` | Security scope, limits, contributor guidelines |
