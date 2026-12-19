# Releasing AuiUpdater

AuiUpdater updates **itself** from the GitHub releases of this repository,
using the official `tauri-plugin-updater`. This document describes how
releases are produced and what must be configured once.

## How self-update works

- Each release built with `createUpdaterArtifacts` (enabled in
  `src-tauri/tauri.conf.json`) produces, next to the NSIS installer:
  - `<App>_<version>_x64-setup.exe.zip` — the updater package (it contains
    the NSIS installer, so updates re-run the same installer, including the
    custom `windows/installer-hooks.nsh` hooks),
  - `.sig` — the minisign signature of that package.
- The release workflow also publishes `latest.json`, which maps the current
  platform to the package URL and its signature.
- The app checks
  `https://github.com/Minchaka27/AuiAutoUpdater/releases/latest/download/latest.json`
  (configured as the updater `endpoints` in `tauri.conf.json`), compares the
  announced version with the running one, downloads the package and
  **verifies its signature with the public key embedded in the app**
  (`plugins.updater.pubkey`) before replacing anything. A tampered or
  unsigned package is refused.
- On Windows the verified package re-runs the NSIS installer in passive
  mode (`plugins.updater.windows.installMode: "passive"`), which updates the
  installation and restarts AuiUpdater.
- In the app, the whole flow lives in **Dashboard → Application update**:
  automatic check on display, manual re-check, explicit confirmation dialog,
  download progress, then install and restart.

## One-time setup (already done for this repository)

1. A minisign keypair was generated with `npx tauri signer generate`.
   - Public key: embedded in `src-tauri/tauri.conf.json`
     (`plugins.updater.pubkey`). It is not secret.
   - Private key: stored **outside the repository** on the maintainer's
     machine (`C:\Users\thoma\.auiupdater-keys\updater.key`). It must never
     be committed.
2. The private key content must be added as a GitHub repository secret
   named `TAURI_SIGNING_PRIVATE_KEY` (Settings → Secrets and variables →
   Actions). If the key ever gets a password, also add
   `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.
3. The release workflow (`.github/workflows/release.yml`) reads these
   secrets and uses `tauri-apps/tauri-action` to build, sign and publish.

> **If the private key is lost**, generate a new keypair, update
> `plugins.updater.pubkey`, and publish a new release: every user must then
> install that release manually once (old signatures no longer verify).
> Back the key up somewhere safe.

## Release procedure

1. Bump the version in **three** places, keeping them identical:
   - `src-tauri/tauri.conf.json` (`version`)
   - `src-tauri/Cargo.toml` (`version`)
   - `package.json` (`version`)
2. Commit the bump (the CI workflow runs on the push).
3. Tag the commit and push the tag — the tag must match the version:

   ```bash
   git tag v0.3.0
   git push origin v0.3.0
   ```

4. The `Release` workflow creates a **draft release immediately** (visible
   to maintainers while the build runs, invisible to users), then builds on
   Windows, signs the updater package with `TAURI_SIGNING_PRIVATE_KEY`,
   uploads the installer, the updater package, the signatures and
   `latest.json`, and **publishes the release** once everything succeeded.
   If the build fails, the draft stays unpublished and is marked as failed.
5. Verify the release contains `latest.json` and the `.sig` files, and that
   `latest.json` announces the new version.

Users running a version that already includes the updater see the new
version in **Dashboard → Application update** and install it from there.

## Notes and limits

- Versions published **before** the updater was integrated (0.2.1 and
  earlier) cannot self-update: the first updater-capable release must be
  installed manually once by every user.
- Local release builds (`npm run tauri:build`) **require** the signing key:
  with `createUpdaterArtifacts` enabled and a public key configured, the
  build fails with "A public key has been found, but no private key" when
  `TAURI_SIGNING_PRIVATE_KEY` is unset. Set both variables (Git Bash
  example):

  ```bash
  TAURI_SIGNING_PRIVATE_KEY="/c/Users/thoma/.auiupdater-keys/updater.key" \
  TAURI_SIGNING_PRIVATE_KEY_PASSWORD="" \
  npm run tauri:build
  ```

  `TAURI_SIGNING_PRIVATE_KEY` accepts the key file path or its content.
  Setting `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` (empty for the current
  passwordless key) skips the interactive password prompt; without it the
  CLI prompts for the password. `npm run tauri:dev` is unaffected (no
  bundling, no signing).
- `plugins.updater.requireSignedVersion` is **enabled**: the version is
  recorded in the signature's trusted comment by the Tauri CLI (verified
  with CLI 2.13.x) and the updater rejects an artifact whose signed version
  differs from the one announced by the endpoint, which blocks downgrade
  attacks via a crafted endpoint response. Keep building releases with a
  CLI that records the signed version (the pinned `@tauri-apps/cli` does);
  if the key is ever regenerated, re-publish every release users can still
  update from before relying on this flag.
- The updater only ever talks to the configured HTTPS endpoint; it never
  reads browser cookies or credentials, and it does not interact with
  atrocity.gg.
