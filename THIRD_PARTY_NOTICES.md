# Third-party components

AuiUpdater notably uses the following projects, subject to their own licenses:

- [Tauri](https://tauri.app/) and its plugins (dialog and updater) - Apache-2.0 or MIT depending on the components;
- [tauri-winrt-notification](https://github.com/tauri-apps/winrt-notification) - MIT or Apache-2.0;
- [React](https://react.dev/) - MIT;
- [Vite](https://vite.dev/) - MIT;
- [TypeScript](https://www.typescriptlang.org/) - Apache-2.0;
- [Lucide](https://lucide.dev/) - ISC;
- [serde](https://serde.rs/) and [serde_json](https://github.com/serde-rs/json) - MIT or Apache-2.0;
- [zip](https://github.com/zip-rs/zip) - MIT;
- [reqwest](https://reqwest.rs/) and [rustls](https://github.com/rustls/rustls) - licenses of their respective projects;
- [winreg](https://github.com/gents83/winreg) - MIT;
- [windows-sys](https://github.com/microsoft/windows-rs) - MIT or Apache-2.0;
- [tempfile](https://github.com/Stebalien/tempfile) - MIT or Apache-2.0;
- [webbrowser](https://github.com/amodm/webbrowser-rs) - MIT or Apache-2.0;
- [tiny_http](https://github.com/tiny-http/tiny-http) - MIT or Apache-2.0, used only for tests.

Exact versions are locked in `package-lock.json` and `src-tauri/Cargo.lock`. Full license texts are distributed by these projects' packages. This file modifies none of these licenses and does not cover atrocityUI or World of Warcraft.
