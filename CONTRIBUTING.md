# Contributing to AuiUpdater

Thank you for your interest. The project is an unofficial companion and distributes no atrocityUI files.

## Preparation

- Windows 10/11 for the Tauri application.
- Node.js 22 and stable Rust.
- WebView2 to run the Tauri build.

```bash
npm install
npm run dev
cargo test --manifest-path src-tauri/Cargo.toml
```

To launch the full application:

```bash
npm run tauri:dev
```

## Rules

- Changes to the file engine must be accompanied by tests with synthetic folders and ZIPs.
- Do not commit any pack, profile, string or Atrocity credential.
- Keep explicit error messages and confirmations before any destructive operation.
- Do not bypass the official site's access controls or limits.
- Run `cargo fmt --manifest-path src-tauri/Cargo.toml -- --check`, the Rust tests, `npm test` and `npm run build` before a pull request.

Decisions regarding an API or an automated download from the official site must be documented with its author's authorization.
