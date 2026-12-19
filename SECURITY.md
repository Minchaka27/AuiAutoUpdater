# Security

AuiUpdater modifies game folders and processes archives downloaded by the user. Vulnerability reports must be sent via GitHub's **Report a vulnerability** feature or through a private channel agreed with the maintainers. Do not post any atrocityUI pack, cookie, token or access code in a public issue.

## MVP scope

- Archives are inspected before extraction; absolute paths, `..` traversals, symbolic links and entries outside `Interface`/`Fonts` are not extracted.
- Downloads monitoring ignores files already present at startup, waits for two stable scans and only announces ZIPs containing `Interface` and `Fonts`. Clearing the monitored folder disables detection and clears pending prompts.
- Assisted mode only opens the public URL `https://atrocity.gg/perks` in the default browser. It reads neither cookies, nor credentials, nor history, and drives no click in the browser.
- Backups must be outside the WoW folder and must not contain it.
- The SHA-256 displayed during inspection is re-verified before analysis and after extraction, before any replacement.
- Available space is checked on the WoW and backup volumes before installation.
- Symbolic links and Windows reparse points are refused in copied folders.
- Installation uses an external backup and rollback for handled errors.
- Only one installation or restore runs at a time; a second request is refused instead of interleaving folder renames.
- A restore replaces only the folders recorded in the chosen backup: a folder created afterwards, such as `WTF`, is left untouched. A backup that contains no folder is refused.
- The version connector uses the official changelog or a custom HTTPS manifest, refuses credentials in URLs, re-checks each redirect and limits each response to 1 MB as well as the number of releases. It downloads no pack and bypasses no access.

## Limits to know

- A brutal Windows interruption or a power failure can leave a `.aui-updater-*` folder. AuiUpdater now **detects** these leftovers at startup (logged, with a warning in the interface), but never deletes or rolls back anything automatically: keep the backups and do not delete these folders without examining them.
- WoW detection uses `tasklist` and the names `Wow.exe`/`WowClassic.exe`; it is not specific to the selected path.
- Updater packages are minisign-signed and the signature is verified before installation, but the exe and the installer are **not yet Authenticode-signed**: SmartScreen shows an "unknown publisher" warning until a code-signing certificate is added (see docs/TESTING.md).
- Symbolic links, junctions and Windows reparse points are refused in copied folders — including an `Interface/AddOns` folder mounted as a junction by tools like WowUp or CurseForge. Installation fails with an explicit error rather than following the link.
- Backend error and status messages are in English only, whatever the interface language.
- Logs are persisted to `aui-updater.log` in the config folder and may contain local paths; do not share their content without rereading it.

## Best practices for contributors

- Never weaken path checks to let a pack through.
- Use synthetic archives in tests, never Atrocity's paid files.
- Never log secrets or cookies.
- Test failures and restoration, not just the nominal case.
