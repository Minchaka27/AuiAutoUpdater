## Summary

<!-- What does this PR change, and why? Link the related issue if any. -->

## Checks

- [ ] `npm test` passes
- [ ] `npm run build` passes
- [ ] `npm run lint` and `npm run format:check` pass
- [ ] `cargo fmt --check`, `cargo test` and `cargo clippy -- -D warnings` pass
- [ ] `npm run check:versions` passes (version identical in package.json, Cargo.toml, tauri.conf.json)

## Project rules

- [ ] All user-visible strings are in English and go through the i18n `t()` function (no hardcoded strings in components)
- [ ] Security guardrails are unchanged or strengthened (path validation, SHA-256 verification, link/reparse-point refusal, backup separation)
- [ ] File-engine changes (archive.rs, installer.rs, fsutil.rs) come with tests using synthetic folders and ZIPs — never real atrocityUI files
- [ ] No pack, profile, credential or cookie is committed; no access control is bypassed
- [ ] Web preview mode still never fakes a successful action

## Testing notes

<!-- How did you verify the change? Mention manual tests on real WoW copies if the install/restore path changed. -->
