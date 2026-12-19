# AuiUpdater

> [!IMPORTANT]
> **AuiUpdater does not provide, include, or distribute any atrocityUI pack.**
> Packs are subject to purchase/subscription on the official site: [atrocity.gg/perks](https://atrocity.gg/perks).
> This project is unofficial, is not affiliated with or endorsed by Atrocity or Blizzard, and does not bypass any subscription or access control.

Unofficial, free and open source Windows companion for locally installing atrocityUI packs on two World of Warcraft installations:

- **Retail / main game**: `World of Warcraft\_retail_`
- **WoW Forever**: `World of Warcraft\_forever_`

AuiUpdater contains no atrocityUI pack and does not bypass the official site's subscription. To use a pack, download it from your account at [atrocity.gg/perks](https://atrocity.gg/perks). The application can open this page in your usual browser and then detect the ZIP in Downloads; the download click and the installation confirmation remain manual.

## How it works

AuiUpdater assists you through the whole installation flow — from detecting the downloaded pack to backing up your current addons and installing the new ones safely.

### 1. Dashboard — overview of your installations

The Dashboard shows the status of both WoW installations (Retail and Forever), the detected pack versions, and the latest official changelog entries.

![Dashboard](docs/screenshots/01-dashboard.png)

### 2. Install — guided 3-step flow

The Retail / Forever views guide you through three steps:

1. **Game folder** — select and validate your `_retail_` or `_forever_` folder.
2. **Addon ZIP archive** — pick the ZIP downloaded from atrocity.gg (or let the Downloads watcher detect it automatically). The archive is inspected: SHA-256 fingerprint, path safety, link detection.
3. **Installation** — confirm the installation. AuiUpdater backs up your current `Interface`, `Fonts` and `WTF` folders first, then replaces `Interface` and `Fonts` with the new pack. Rollback is automatic on handled errors.

![Retail install flow](docs/screenshots/02-retail.png)

### 3. Backups — one-click restore

Every installation creates a timestamped backup stored **outside** the WoW folder. The Backups view lists all backups with their size, version and origin, and lets you restore any of them with a single click (a safety backup of the current state is taken first).

![Backups](docs/screenshots/03-backups.png)

### Workflow at a glance

```mermaid
flowchart LR
    A[Download ZIP from atrocity.gg/perks] --> B[AuiUpdater detects it in Downloads]
    B --> C{Choose Retail or Forever}
    C --> D[Inspect ZIP: SHA-256, paths, links]
    D --> E[Backup Interface, Fonts, WTF]
    E --> F[Install pack with rollback on error]
    F --> G[Launch WoW and type /aui install]
```

## Prerequisites

### End users (running the installer)

- **Windows 10 or later** (64-bit).
- **Microsoft Edge WebView2 Runtime** — required to display the application interface. It is already installed on most Windows 10/11 machines (shipped with Microsoft Edge and delivered through Windows Update). The AuiUpdater installer detects a missing runtime and tries to install it automatically (internet connection required during installation), and shows an explicit warning if the runtime is still missing once the installation finishes.

If the runtime is missing, or the app fails to start with a WebView2 error, install it manually and then relaunch AuiUpdater (reinstalling the app is not needed):

- Download the **Evergreen Standalone Installer** from the [official WebView2 page](https://developer.microsoft.com/en-us/microsoft-edge/webview2/#download-section), or
- run `winget install Microsoft.EdgeWebView2Runtime` in a terminal.

### Development (building from source)

- Windows 10/11, [Node.js 22](https://nodejs.org/), stable [Rust](https://rustup.rs/) and the WebView2 Runtime (see above).

## MVP status

This working version provides:

- a React/Tauri interface with dashboard, Retail/Forever views, settings, backups and logs;
- opening of the official Perks page and configurable monitoring of Downloads: new stable ZIPs are inspected then offered with a Retail/Forever choice and pre-filling of the installation view;
- an icon in the Windows notification area;
- detection of WoW folders and path validation;
- inspection of a ZIP with SHA-256, checking of paths, links and sizes, then re-verification of the hash before installation;
- an external backup of `Interface`, `Fonts` and `WTF`, preceded by a disk space check;
- replacement of `Interface` and `Fonts` with rollback on handled errors;
- restoration of a backup, with a safety backup of the current state;
- checking for new versions via the **official changelog by default** or a custom HTTPS manifest, with Retail/Forever-filtered notes, manual/periodic checks and native Windows notifications, without downloading any pack;
- the launch-at-Windows-startup setting via the user session's Run key;
- self-updating of the application from the signed GitHub releases (**Dashboard → Application update**): signature verification before installation, explicit confirmation, then automatic restart. See [docs/RELEASING.md](docs/RELEASING.md).

**Important limits:** a manual click on **Download** is still required on atrocity.gg. AuiUpdater reads no cookie or credential, does not drive the browser and bypasses no subscription control; a 100% automatic download would require an official API/authorization. Profile finalization happens in WoW with the appropriate `/aui` commands. See [SECURITY.md](SECURITY.md) for the full list.

Known limits to be aware of:

- **Symbolic links and junctions are refused.** If `Interface`, `Interface/AddOns` or `Fonts` is a junction or symlink — common with WowUp or CurseForge setups — the installation fails with an explicit error instead of following the link. Point AuiUpdater at a real folder, or move the addons out of the linked folder.
- **Backend messages are in English only**, whatever the interface language (project rule: all public-facing text is English).
- **Crash recovery is detection-only.** After a brutal crash or power loss during an installation or restore, AuiUpdater detects the leftover `.aui-updater-*` folders at startup, logs them and shows a warning with guidance. It never deletes or rolls back anything automatically: check the **Backups** view and your game folders first.
- **Logs are persisted** in `aui-updater.log` inside the config folder (the Logs view shows the exact path) and can be attached to a support request.
- **Identifier change when upgrading from 0.4.1 or earlier**: the app identifier moved from `gg.atrocity.auiupdater` to `io.github.minchaka27.auiupdater`, and the config folder moves with it. Settings are migrated automatically from the old folder on first launch (the migration is logged); previously created backups stay on disk at their old location.

## Installation for development

See [Prerequisites](#prerequisites): development requires Windows 10/11, Node.js 22, stable Rust and the WebView2 Runtime.

```bash
npm install
npm run tauri:dev
```

To produce the build:

```bash
npm run build
npm run tauri:build
```

Verification commands:

```bash
npm run test
npm run build
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo test --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
```

## MVP usage

1. In **Settings**, choose the `_retail_` and/or `_forever_` folder, a backup folder **outside WoW** and the Downloads folder to monitor. Clearing that last field disables monitoring.
2. Click **Open atrocity.gg/perks**, then click **Download** once in your usual browser for the pack matching your subscription.
3. After two stable scans, the valid ZIP is offered. Choose **Retail** or **Forever**: the game view is opened with the folder and the ZIP pre-filled, then inspected. **Ignore** removes the ZIP from the queue without installing it. Manual selection remains available.
4. Verify the folder, the pack name, its optional version and its SHA-256 fingerprint. No installation takes place at this stage.
5. Completely close WoW, then confirm the installation. The application refuses to modify folders while the game is detected as open.
6. Launch WoW and follow the atrocityUI installer. On the main character, `/aui install` is used for a full installation; `/aui load` loads the profiles on the other characters. After an update, `/aui update` may offer the newer profiles.

To know the latest version without downloading a pack, click **Check for updates** in the Dashboard. The official changelog is used by default; you can disable it or choose a JSON manifest in **Settings -> Version source**.

The application does not silently merge old addons with the pack: like the official procedure, it replaces `Interface` and `Fonts`. Therefore check the personal addons displayed in the warning and keep the backups.

## Accepted archive format

The ZIP must contain files in `Interface/` and `Fonts/`, either at its root or in a single parent folder. Other entries are not extracted. An optional `aui-updater-version.json` marker can indicate:

```json
{ "version": "1.2.3", "flavor": "retail" }
```

See [docs/MANIFEST.md](docs/MANIFEST.md) for the official changelog, the optional custom manifest format and the version marker in ZIPs.

## Security and license

The code is available under the MIT license; this license does not cover atrocityUI files and trademark. The project is neither affiliated with nor endorsed by Atrocity or Blizzard. The official site's terms notably prohibit sharing packs and bypassing their access controls.

Recommended reading: [official guide](https://atrocity.gg/guide), [official commands](https://atrocity.gg/commands) and [official terms](https://atrocity.gg/terms).

Additional documentation: [tests and validation](docs/TESTING.md), [version sources](docs/MANIFEST.md), [release process](docs/RELEASING.md), [security](SECURITY.md), [changelog](CHANGELOG.md) and [third-party components](THIRD_PARTY_NOTICES.md).
