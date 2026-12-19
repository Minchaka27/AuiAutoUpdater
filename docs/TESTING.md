# Tests and validation

## Automated checks

```bash
npm test
npm run build
npm run lint
npm run format:check
npm run check:versions
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo test --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
npm run tauri:build
```

CI also runs a full `npm audit --audit-level=high` (all dependency scopes,
blocking — dev tooling is on vite 8 / vitest 5, which cleared the previous
dev-only advisories) and `cargo audit` (RustSec, blocking) on every push and
pull request; the Release workflow's `verify` job runs the production
dependency audits (`npm audit --omit=dev`, `cargo audit`) before any build.
Dependabot opens weekly dependency update pull requests.

The Rust tests use only temporary folders and synthetic ZIPs. They notably cover:

- ZIP structures at the root and in a parent folder;
- Downloads detection: baseline, two stable scans, partial files, prompt removal and reactivation;
- the `dismiss_download`, `inspect_archive` and `validate_game_folder` commands going through the Tauri IPC wrapper;
- inspection on a thread with a 1 MiB stack, regression of the Windows stack overflow;
- `..` traversals, symbolic links and incorrect game markers;
- a correct SHA-256 hash and a different hash;
- installation preserving `WTF`;
- rollback when a second folder fails;
- restoration and its safety backup;
- a restore leaving untouched a folder that the backup does not contain, and refusing a backup with no folder;
- backup sizes read from the `backup.json` manifest instead of rescanning the files;
- refusal of a second installation or restore while one is running;
- independent Retail and Forever retention;
- refusal in case of insufficient disk space;
- version comparison and reading of a manifest on a loopback `tiny_http` server, with timeout;
- parsing of the official changelog: deduplication, dates, summary-only refused, Midnight/Retail/Forever markers and profile prefixes;
- review cases: redirect chains and real limit of 10 hops, credentials refused, unknown `game`, IPv4/IPv6 loopback, version/release ceilings, duplicates, normalized versions, strict notes limit and normalized empty source;
- the official changelog as default source and preservation of a disabled source after serialization.

The frontend tests cover the formatting and error helpers. The TypeScript/Vite build checks the contracts and the views.

## Runtime testing performed

The Tauri debug mode was launched with a disposable WebView profile, synthetic `_retail_`/`_forever_` folders and test ZIPs. Via the local WebView debugging protocol, the following scenarios were verified:

- a ZIP already present at startup is ignored and a ZIP without pack structure is filtered;
- a new valid ZIP displays the prompt with its name, size and path;
- "Ignore" removes the prompt without installation;
- the Retail and Forever choices open the correct view, pre-fill the folder and the ZIP, then display the inspection and the detected version;
- the direct IPC call `inspect_archive` succeeds in the real WebView.

This walkthrough revealed a stack overflow caused by a 1 MiB SHA-256 buffer allocated on the Windows main thread's stack. The buffer is now allocated on the heap and a regression test with a stack limited to 1 MiB covers this case.

No installation was confirmed during these tests: the synthetic files' fingerprints remained identical and no backup was created. Detection correctly reported the already-open `Wow.exe` session; this session was neither closed nor modified.

The real check of the official changelog was then performed in the WebView with notifications and the scheduler disabled. Version 31.1 and its date were displayed for Retail and Forever. The Retail notes contain the Midnight/Retail changes without the excluded Forever changes; the Forever notes contain the Forever changes and profiles without the excluded Retail changes. No file was downloaded.

Production builds and NSIS installers were also generated. The release executables passed the Retail choice and the "Ignore" button, then the final build validated the real check of the official changelog in the WebView, without crash or installation. A transient TLS error appeared during the trials; the "Retry" button and the following check confirmed that it was not a persistent failure.

## Runtime validation on a real installation

The maintainer has exercised the destructive path end-to-end on their own
real World of Warcraft installation, with a legally obtained official pack,
and reports it working:

- installation of the pack through AuiUpdater;
- update over an existing pack;
- rollback / restore of the backup created before the installation.

## Still blocking before a public release

The CI workflow and the Release workflow's `verify` job run every automated
check on each push and on the tagged commit, but **they do not replace the
following manual checks, which remain blocking before any public release**:

1. Use two disposable `_retail_` and `_forever_` copies for any further destructive testing, never the user's only installation.
2. Completely close WoW and verify the blocking if the game remains open.
3. Check the personal addons moved with `Interface`, as well as the `/aui` profiles in game.
4. Test a network outage, a nearly full disk, a corrupted archive and a write-protected folder.
5. Interrupt an installation mid-way (kill the process or power off between the two folder renames), relaunch AuiUpdater and verify the startup detection logs the leftover `.aui-updater-*` folders and shows the warning banner.
6. Test notifications and automatic startup on a test Windows account.
7. **Sign the executable and the installer with an Authenticode certificate** (not configured yet), then verify SmartScreen and the AuiUpdater application self-update across two successive versions.

No paid official archive is needed in CI.
