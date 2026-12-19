# Version sources

## Official changelog - default source

A new installation uses [https://atrocity.gg/changelog](https://atrocity.gg/changelog). Since the page is a React application, AuiUpdater queries the public endpoint it uses to obtain **only the latest version** (`versions=1&skip=0`), with no cookie, credential or account.

- one request on clicking **Check for updates**, then according to the configured interval (12 h by default, `0` to disable);
- response limited to 1 MB, 10 versions at most for the changelog, deduplicated entries and notes limited to 12,000 characters per game, suffix included;
- at most 10 redirects, each re-verified (HTTPS, credentials refused and official host enforced for the changelog); a loopback target requires an entirely loopback chain, unknown `game` values are refused;
- `[Midnight]` and `[Retail]` markers attached to Retail, `[Forever]` to Forever; the prefixes `WoW: Retail`, `WoW: Midnight` and `WoW: Forever` are also recognized;
- no ZIP, string, guide or paid file is downloaded, and no access control is bypassed.

If the site changes format or becomes unavailable, the error is displayed instead of simulating a version. Clearing **Version source** in Settings disables the checks, including at restart.

## Custom JSON manifest - optional

This format is an integration proposal, **not an existing atrocity.gg API**. The URL must be provided or validated by the pack's author. It must use HTTPS, except for a local test server.

```json
{
  "releases": [
    {
      "flavor": "retail",
      "version": "1.2.3",
      "releasedAt": "2026-12-14T20:52:12.370Z",
      "notes": "Fixes and compatibility.",
      "url": "https://example.org/official/retail-1.2.3.zip",
      "sha256": "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
    },
    {
      "flavor": "forever",
      "version": "1.2.3",
      "releasedAt": null,
      "notes": "Forever fixes.",
      "url": null,
      "sha256": null
    }
  ]
}
```

`releasedAt` is optional and must be an RFC 3339 date when present. A manifest is limited to 20 releases and duplicate `(flavor, version)` pairs are refused. Versions are normalized before validation, deduplication and counting; internal control characters remain forbidden. The MVP displays the releases without downloading their URL. During a future download integration, the SHA-256 will have to be compared to that of the file before installation. In the MVP, the hash displayed during local inspection is already re-verified before any replacement.

## Version marker in a ZIP

A pack may contain at its root (or at the root of its single parent folder):

```json
{
  "version": "1.2.3",
  "flavor": "retail"
}
```

File name: `aui-updater-version.json`.

Without a marker, the user can enter a version during installation. If the marker contains `flavor`, it must match the target folder. This marker is optional and must not be added to official packs without their author's agreement.

## Installed version read from the WoW folder

The dashboard reads the installed version **from the game folder itself**, never from a local cache (`state.json` is no longer used for versions). Two sources, in order:

1. **The pack's own `.toc` file** — `Interface/AddOns/atrocityUI/atrocityUI.toc`, tag `## Version:`. Since pack release 30.1 this tag is the release version shown on the official website, so it is the real pack version. It is present even for packs installed manually, outside AuiUpdater.
2. **The AuiUpdater marker** (fallback) — written at installation time into `<WoW folder>/Interface/aui-updater-version.json`, using the version detected in the ZIP or entered by the user:

```json
{
  "version": "1.2.3",
  "flavor": "retail"
}
```

If neither source yields a valid version, the folder is reported as valid but **no pack is detected as installed**. The marker lives inside `Interface/`, so it is swapped in atomically with the pack, covered by the same backup and rollback, and a restore brings back the marker of the restored state.
