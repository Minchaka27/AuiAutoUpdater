use std::{
    env,
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
};

fn main() {
    tauri_build::build();

    // Stage WebView2Loader.dll next to the produced binary.
    //
    // aui-updater.exe has a hard import dependency on WebView2Loader.dll
    // (through wry / webview2-com), and the NSIS installer hook
    // (windows/installer-hooks.nsh) packages it from
    // `${TAURIDIR}\target\WebView2Loader.dll`. The DLL itself is
    // extracted by the webview2-com-sys build script into its own OUT_DIR
    // (target/<profile>/build/webview2-com-sys/<hash>/out/<arch>/), which
    // is not where the hook looks: without this copy, bundling fails on
    // clean machines (CI runners) with "no files found".
    //
    // The DLL is staged both in the profile directory (target/<profile>) and
    // at the target root (target/), because the NSIS hook cannot know which
    // profile (debug or release) produced the binary: a single stable path
    // works for local debug builds and CI release builds alike.
    //
    // Known limit: with an explicit `--target <triple>`, the profile directory
    // becomes target/<triple>/<profile> and the target-root copy lands in
    // target/<triple>/, while the NSIS hook reads ${TAURIDIR}\target\
    // WebView2Loader.dll. Builds with --target therefore need the DLL copied
    // to target/ manually (or a hook generated per target) before bundling.
    if let Err(error) = stage_webview2_loader() {
        println!("cargo:warning=could not stage WebView2Loader.dll: {error}");
    }
}

fn stage_webview2_loader() -> Result<(), String> {
    let target = env::var("TARGET").map_err(|e| format!("TARGET is not set: {e}"))?;
    if !target.contains("windows") {
        return Ok(());
    }
    let arch = if target.starts_with("x86_64") || target.contains("arm64ec") {
        "x64"
    } else if target.starts_with("i686") || target.starts_with("i586") {
        "x86"
    } else if target.starts_with("aarch64") {
        "arm64"
    } else {
        return Err(format!("unsupported Windows target: {target}"));
    };

    // OUT_DIR looks like <target>/<profile>/build/<pkg>-<hash>/out (old
    // Cargo layout) or <target>/<profile>/build/<pkg>/<hash>/out (new
    // layout); walk up to the directory named "build" and take its parent
    // as the profile directory (target/release, target/debug, ...).
    let out_dir =
        PathBuf::from(env::var("OUT_DIR").map_err(|e| format!("OUT_DIR is not set: {e}"))?);
    let profile_dir = out_dir
        .ancestors()
        .find(|ancestor| ancestor.file_name() == Some(OsStr::new("build")))
        .and_then(|build_dir| build_dir.parent())
        .map(Path::to_path_buf)
        .ok_or_else(|| {
            format!(
                "could not locate the profile directory from {}",
                out_dir.display()
            )
        })?;

    let build_dir = profile_dir.join("build");
    let source = find_loader(&build_dir, arch).ok_or_else(|| {
        format!(
            "WebView2Loader.dll ({arch}) not found under {}",
            build_dir.display()
        )
    })?;
    let destination = profile_dir.join("WebView2Loader.dll");
    fs::copy(&source, &destination).map_err(|e| {
        format!(
            "could not copy {} to {}: {e}",
            source.display(),
            destination.display()
        )
    })?;
    // Also stage at the target root: the stable path used by the NSIS hook,
    // whatever the active profile (debug or release).
    if let Some(target_dir) = profile_dir.parent() {
        let root_destination = target_dir.join("WebView2Loader.dll");
        fs::copy(&source, &root_destination).map_err(|e| {
            format!(
                "could not copy {} to {}: {e}",
                source.display(),
                root_destination.display()
            )
        })?;
        println!(
            "staged WebView2Loader.dll: {} -> {}",
            source.display(),
            root_destination.display()
        );
    }
    println!(
        "staged WebView2Loader.dll: {} -> {}",
        source.display(),
        destination.display()
    );
    Ok(())
}

/// Finds `WebView2Loader.dll` extracted by the webview2-com-sys build
/// script, in either Cargo build-directory layout:
/// `<build>/webview2-com-sys-<hash>/out/<arch>/` (old) or
/// `<build>/webview2-com-sys/<hash>/out/<arch>/` (new).
fn find_loader(build_dir: &Path, arch: &str) -> Option<PathBuf> {
    let mut entries: Vec<PathBuf> = fs::read_dir(build_dir)
        .ok()?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| {
            path.file_name()
                .map(|name| name.to_string_lossy().starts_with("webview2-com-sys"))
                .unwrap_or(false)
        })
        .collect();
    entries.sort();

    for entry in entries {
        // Old layout: the hash is part of the directory name.
        let direct = entry.join("out").join(arch).join("WebView2Loader.dll");
        if direct.is_file() {
            return Some(direct);
        }
        // New layout: the hash is a subdirectory.
        if let Ok(sub_entries) = fs::read_dir(&entry) {
            let mut sub_dirs: Vec<PathBuf> = sub_entries
                .filter_map(|entry| entry.ok().map(|entry| entry.path()))
                .collect();
            sub_dirs.sort();
            for sub_dir in sub_dirs {
                let candidate = sub_dir.join("out").join(arch).join("WebView2Loader.dll");
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }
    None
}
