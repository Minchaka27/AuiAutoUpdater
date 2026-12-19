# Releasing AuiUpdater

AuiUpdater updates **itself** from the GitHub releases of this repository,
using the official `tauri-plugin-updater`. This document describes how
releases are produced and what must be configured once.

## How self-update works

- Each release built with `createUpdaterArtifacts` (enabled in
  `src-tauri/tauri.conf.json`) publishes, next to the NSIS installer:
  - `AuiUpdater_<version>_x64-setup.exe` — the NSIS installer. On Windows
    the updater downloads this same installer and re-runs it in passive
    mode, so updates go through the identical installer, including the
    custom `windows/installer-hooks.nsh` hooks,
  - `AuiUpdater_<version>_x64-setup.exe.sig` — the minisign signature of
    that installer, verified by the app before anything is replaced,
  - `latest.json` — the updater manifest mapping the platform to the
    package URL and its signature.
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

   Then run `npm run check:versions` to confirm they match (CI enforces it,
   and the Release workflow also checks that the tag matches the version).
   Update `CHANGELOG.md` at the same time.
2. Commit the bump (the CI workflow runs on the push).
3. Tag the commit and push the tag — the tag must match the version:

   ```bash
   git tag v0.3.0
   git push origin v0.3.0
   ```

4. The `Release` workflow first runs the **`verify` job** (full test suite,
   lint, format check, version consistency and tag match) on the tagged
   commit: a tag placed on a broken commit stops here and nothing is
   built or published. Then it creates a **draft release** (visible to
   maintainers while the build runs, invisible to users), builds on
   Windows, signs the installer with `TAURI_SIGNING_PRIVATE_KEY` and
   uploads the installer, the `.sig` signatures and `latest.json`.
   **The release stays a draft: publication is manual.**
5. Verify the draft contains `latest.json` and the `.sig` files, and that
   `latest.json` announces the new version, then publish manually:

   ```bash
   gh release edit v0.3.0 --draft=false --title "AuiUpdater v0.3.0"
   ```

Users running a version that already includes the updater see the new
version in **Dashboard → Application update** only once the release is
published: the updater endpoint reads the latest *published* release.

## Notes and limits

- **Authenticode signing is not configured yet.** The updater installer is
  minisign-signed, but the exe and the NSIS installer carry no
  code-signing certificate, so SmartScreen shows "unknown publisher".
  Add a certificate to the Release workflow (signtool step or the
  tauri-action signing support) before announcing the app to a wide
  audience. See docs/TESTING.md.
- **Withdrawing a bad version.** Publication is all-users at once (no
  progressive rollout), which is why the manual publish gate exists. To
  withdraw a published version, delete the release or its assets
  (`gh release delete <tag>`): the endpoint
  `releases/latest/download/latest.json` then serves the previous
  published release again. Note that the updater plugin ignores unknown
  fields in `latest.json`, so an `"immutable"` flag would have no effect —
  the protection comes from the draft gate and this withdrawal procedure.
- **Identifier change.** Versions up to 0.4.1 used the identifier
  `gg.atrocity.auiupdater`; newer versions use
  `io.github.minchaka27.auiupdater` (the project is not affiliated with
  Atrocity). The config folder moves with the identifier, but settings are
  migrated automatically from the old folder on first launch (logged).
  Previously created backups stay on disk at their old location.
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
