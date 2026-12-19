pub mod archive;
pub mod downloads;
pub mod error;
pub mod fsutil;
pub mod installer;
pub mod model;
pub mod updates;

use crate::error::CoreResult;
use model::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::{AppHandle, Manager, State};

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PersistentState {
    #[serde(default)]
    versions: HashMap<Flavor, String>,
}

pub struct AppState {
    config_dir: PathBuf,
    settings: Mutex<Settings>,
    versions: Mutex<HashMap<Flavor, String>>,
    logs: Mutex<Vec<LogEntry>>,
    download_tracker: Mutex<downloads::DownloadTracker>,
}

fn default_downloads_path() -> Option<String> {
    let user_profile = std::env::var_os("USERPROFILE").map(PathBuf::from)?;
    [
        user_profile.join("Downloads"),
        user_profile.join("OneDrive").join("Downloads"),
    ]
    .into_iter()
    .find(|path| path.is_dir())
    .map(|path| path.to_string_lossy().to_string())
}

impl AppState {
    fn new(config_dir: PathBuf) -> Result<Self, Box<dyn std::error::Error>> {
        fs::create_dir_all(&config_dir)?;
        let settings_path = config_dir.join("settings.json");
        let mut settings = fs::read(&settings_path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Settings>(&bytes).ok())
            .unwrap_or_default();
        settings.normalize();
        if settings.backup_root.trim().is_empty() {
            settings.backup_root = config_dir.join("backups").to_string_lossy().to_string();
        }
        if settings.downloads_path.is_none() {
            settings.downloads_path = default_downloads_path();
        }

        let state_path = config_dir.join("state.json");
        let persistent = fs::read(&state_path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<PersistentState>(&bytes).ok())
            .unwrap_or_default();

        Ok(Self {
            config_dir,
            settings: Mutex::new(settings),
            versions: Mutex::new(persistent.versions),
            logs: Mutex::new(Vec::new()),
            download_tracker: Mutex::new(downloads::DownloadTracker::default()),
        })
    }

    fn settings(&self) -> Settings {
        self.settings
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    fn version(&self, flavor: Flavor) -> Option<String> {
        self.versions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .get(&flavor)
            .cloned()
    }

    fn set_version(&self, flavor: Flavor, version: Option<String>) -> Result<(), String> {
        let mut versions = self
            .versions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut next = versions.clone();
        if let Some(version) = version {
            next.insert(flavor, version);
        } else {
            next.remove(&flavor);
        }
        let persistent = PersistentState {
            versions: next.clone(),
        };
        let bytes = serde_json::to_vec_pretty(&persistent).map_err(|error| error.to_string())?;
        fs::write(self.config_dir.join("state.json"), bytes).map_err(|error| error.to_string())?;
        *versions = next;
        Ok(())
    }

    fn log(&self, level: &str, message: impl Into<String>) {
        let entry = LogEntry {
            timestamp: chrono::Utc::now().to_rfc3339(),
            level: level.to_string(),
            message: message.into(),
        };
        let mut logs = self
            .logs
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        logs.push(entry);
        if logs.len() > 500 {
            let excess = logs.len() - 500;
            logs.drain(0..excess);
        }
    }

    fn logs(&self) -> Vec<LogEntry> {
        self.logs
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    fn pending_downloads(&self) -> Vec<DetectedDownload> {
        self.download_tracker
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .pending()
    }

    fn dismiss_download(&self, path: &str) {
        self.download_tracker
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .dismiss(path);
    }
}

#[tauri::command]
fn load_settings(state: State<'_, AppState>) -> Result<Settings, String> {
    Ok(state.settings())
}

const OFFICIAL_PERKS_URL: &str = "https://atrocity.gg/perks";

#[tauri::command]
fn open_download_page(state: State<'_, AppState>) -> Result<(), String> {
    webbrowser::open(OFFICIAL_PERKS_URL)
        .map_err(|error| format!("Unable to open the browser: {error}"))?;
    state.log(
        "info",
        "Opening the official atrocity.gg/perks page requested.",
    );
    Ok(())
}

#[tauri::command]
fn pending_downloads(state: State<'_, AppState>) -> Result<Vec<DetectedDownload>, String> {
    Ok(state.pending_downloads())
}

#[tauri::command]
fn dismiss_download(path: String, state: State<'_, AppState>) -> Result<(), String> {
    if path.trim().is_empty() || path.len() > 4096 {
        return Err("The download path to dismiss is invalid.".into());
    }
    state.dismiss_download(&path);
    Ok(())
}

#[tauri::command]
fn save_settings(mut settings: Settings, state: State<'_, AppState>) -> Result<Settings, String> {
    settings.normalize();
    settings.validate()?;
    if let Some(path) = settings
        .downloads_path
        .as_deref()
        .map(str::trim)
        .filter(|path| !path.is_empty())
    {
        downloads::validate_root(Path::new(path)).map_err(|error| error.to_string())?;
    }
    let previous = state.settings();
    let bytes = serde_json::to_vec_pretty(&settings).map_err(|error| error.to_string())?;
    apply_launch_on_startup(settings.launch_on_startup)?;
    if let Err(error) = fs::write(state.config_dir.join("settings.json"), bytes) {
        let _ = apply_launch_on_startup(previous.launch_on_startup);
        return Err(error.to_string());
    }
    let mut current = state
        .settings
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    *current = settings.clone();
    drop(current);
    state.log("info", "Settings saved.");
    Ok(settings)
}

#[cfg(windows)]
fn apply_launch_on_startup(enabled: bool) -> Result<(), String> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const VALUE_NAME: &str = "AuiUpdater";
    let current_user = RegKey::predef(HKEY_CURRENT_USER);
    let (run_key, _) = current_user
        .create_subkey(RUN_KEY)
        .map_err(|error| format!("Unable to open the Windows startup key: {error}"))?;

    if enabled {
        let executable = std::env::current_exe()
            .map_err(|error| format!("Unable to locate AuiUpdater: {error}"))?;
        let command = format!("\"{}\"", executable.to_string_lossy());
        run_key
            .set_value(VALUE_NAME, &command)
            .map_err(|error| format!("Unable to enable automatic startup: {error}"))?;
    } else {
        match run_key.delete_value(VALUE_NAME) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(format!(
                    "Unable to disable automatic startup: {error}"
                ));
            }
        }
    }
    Ok(())
}

#[cfg(not(windows))]
fn apply_launch_on_startup(_enabled: bool) -> Result<(), String> {
    Ok(())
}

#[tauri::command]
fn detect_installations(state: State<'_, AppState>) -> Result<Vec<GameStatus>, String> {
    let settings = state.settings();
    let mut statuses = Vec::new();
    for flavor in Flavor::ALL {
        let configured = settings.path_for(flavor).map(PathBuf::from);
        let path = configured
            .map(|path| resolve_flavor_path(path, flavor))
            .or_else(|| discover_common_install(flavor))
            .unwrap_or_default();
        let path_string = path.to_string_lossy().to_string();
        statuses.push(installer::game_status(
            &path_string,
            flavor,
            state.version(flavor),
        ));
    }
    Ok(statuses)
}

#[tauri::command]
fn validate_game_folder(
    path: String,
    flavor: Flavor,
    state: State<'_, AppState>,
) -> Result<GameStatus, String> {
    Ok(installer::game_status(&path, flavor, state.version(flavor)))
}

#[tauri::command]
fn inspect_archive(path: String, state: State<'_, AppState>) -> Result<ArchiveInspection, String> {
    let result = archive::inspect_archive(Path::new(&path)).map_err(|error| error.to_string());
    match &result {
        Ok(inspection) => state.log(
            "info",
            format!(
                "Archive inspected: {} ({} files).",
                inspection.file_name, inspection.file_count
            ),
        ),
        Err(error) => state.log("error", format!("ZIP inspection refused: {error}")),
    }
    result
}

#[tauri::command]
fn install_archive(
    archive_path: String,
    flavor: Flavor,
    game_dir: String,
    backup_root: String,
    version: Option<String>,
    expected_sha256: Option<String>,
    state: State<'_, AppState>,
) -> Result<InstallResult, String> {
    ensure_wow_closed()?;
    let settings = state.settings();
    let game_dir = if game_dir.trim().is_empty() {
        settings.path_for(flavor).unwrap_or_default().to_string()
    } else {
        game_dir
    };
    let backup_root = if backup_root.trim().is_empty() {
        settings.backup_root.clone()
    } else {
        backup_root
    };
    let previous_version = state.version(flavor);
    state.log(
        "info",
        format!("Installation requested for {}: {}", flavor, archive_path),
    );
    let mut result = installer::install_archive_checked(
        Path::new(&archive_path),
        flavor,
        Path::new(&game_dir),
        Path::new(&backup_root),
        version,
        previous_version,
        expected_sha256.as_deref(),
    )
    .map_err(|error| {
        state.log("error", format!("Installation {flavor} failed: {error}"));
        error.to_string()
    })?;

    if let Err(error) = state.set_version(flavor, result.version.clone()) {
        result.warnings.push(format!(
            "Files are installed, but the local version could not be saved: {error}"
        ));
        state.log(
            "warning",
            format!("Version state not saved: {error}"),
        );
    }
    if let Err(error) =
        installer::prune_backups(Path::new(&backup_root), settings.retain_backups, flavor)
    {
        result
            .warnings
            .push(format!("Backup cleanup failed: {error}"));
        state.log(
            "warning",
            format!("Backup cleanup failed: {error}"),
        );
    }
    state.log(
        "info",
        format!("Installation {} completed: {}", flavor, result.message),
    );
    Ok(result)
}

#[tauri::command]
fn list_backups(
    backup_root: String,
    state: State<'_, AppState>,
) -> Result<Vec<BackupEntry>, String> {
    let settings = state.settings();
    let root = if backup_root.trim().is_empty() {
        settings.backup_root
    } else {
        backup_root
    };
    installer::list_backups(Path::new(&root)).map_err(|error| error.to_string())
}

#[tauri::command]
fn restore_backup(
    backup_id: String,
    backup_root: String,
    game_dir: String,
    flavor: Flavor,
    state: State<'_, AppState>,
) -> Result<RestoreResult, String> {
    ensure_wow_closed()?;
    let settings = state.settings();
    let root = if backup_root.trim().is_empty() {
        settings.backup_root.clone()
    } else {
        backup_root
    };
    let game_dir = if game_dir.trim().is_empty() {
        settings.path_for(flavor).unwrap_or_default().to_string()
    } else {
        game_dir
    };
    let backup_version = installer::list_backups(Path::new(&root))
        .map_err(|error| error.to_string())?
        .into_iter()
        .find(|backup| backup.id == backup_id)
        .and_then(|backup| backup.version);
    let mut result =
        installer::restore_backup(&backup_id, Path::new(&root), Path::new(&game_dir), flavor)
            .map_err(|error| {
                state.log("error", format!("Restore {flavor} failed: {error}"));
                error.to_string()
            })?;
    if let Err(error) = state.set_version(flavor, backup_version) {
        result.message.push_str(&format!(
            " The local version could not be updated: {error}"
        ));
        state.log(
            "warning",
            format!("Version state not saved: {error}"),
        );
    }
    state.log(
        "info",
        format!("Restore {} completed: {}", flavor, result.message),
    );
    Ok(result)
}

#[tauri::command]
fn read_logs(state: State<'_, AppState>) -> Result<Vec<LogEntry>, String> {
    Ok(state.logs())
}

#[tauri::command]
async fn check_for_updates(
    manifest_url: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<UpdateCheckResult, String> {
    let notifications_enabled = state.settings().notifications_enabled;
    let result = updates::check_for_updates(&manifest_url)
        .await
        .map_err(|error| error.to_string())?;
    let new_releases = result
        .releases
        .iter()
        .filter(|release| {
            let current = state.version(release.flavor).unwrap_or_default();
            updates::is_newer_version(&release.version, &current)
        })
        .collect::<Vec<_>>();
    if notifications_enabled && !new_releases.is_empty() {
        let versions = new_releases
            .iter()
            .take(3)
            .map(|release| format!("{} {}", release.flavor.display_name(), release.version))
            .collect::<Vec<_>>()
            .join(", ");
        send_notification(
            &app,
            "atrocityUI update available",
            &format!("Detected version(s): {versions}. Open AuiUpdater to view available versions."),
        );
    }
    state.log("info", format!("Version check: {}", result.message));
    Ok(result)
}

#[cfg(desktop)]
fn send_notification(app: &AppHandle, title: &str, body: &str) {
    use tauri_plugin_notification::NotificationExt;
    if let Err(error) = app.notification().builder().title(title).body(body).show() {
        eprintln!("Windows notification failed: {error}");
    }
}

#[cfg(not(desktop))]
fn send_notification(_app: &AppHandle, _title: &str, _body: &str) {}

#[tauri::command]
fn is_wow_running() -> Result<bool, String> {
    wow_running()
}

fn ensure_wow_closed() -> Result<(), String> {
    if wow_running()? {
        return Err("WoW is still running. Close the game before modifying its folders.".into());
    }
    Ok(())
}

#[cfg(windows)]
fn wow_running() -> Result<bool, String> {
    let output = std::process::Command::new("tasklist")
        .args(["/FO", "CSV", "/NH"])
        .output()
        .map_err(|error| format!("Unable to check WoW processes: {error}"))?;
    if !output.status.success() {
        return Err("Unable to check WoW processes with tasklist.".into());
    }
    let stdout = String::from_utf8_lossy(&output.stdout).to_lowercase();
    Ok(stdout.contains("wow.exe") || stdout.contains("wowclassic.exe"))
}

#[cfg(not(windows))]
fn wow_running() -> Result<bool, String> {
    Ok(false)
}

fn resolve_flavor_path(path: PathBuf, flavor: Flavor) -> PathBuf {
    let expected = flavor.folder_name();
    if path
        .file_name()
        .map(|name| name.to_string_lossy().eq_ignore_ascii_case(expected))
        .unwrap_or(false)
    {
        path
    } else {
        let child = path.join(expected);
        if child.is_dir() {
            child
        } else {
            path
        }
    }
}

fn discover_common_install(flavor: Flavor) -> Option<PathBuf> {
    let mut roots = vec![
        PathBuf::from(r"C:\Program Files\World of Warcraft"),
        PathBuf::from(r"C:\Program Files (x86)\World of Warcraft"),
        PathBuf::from(r"C:\Games\World of Warcraft"),
    ];
    for variable in ["PROGRAMFILES", "PROGRAMFILES(X86)", "USERPROFILE"] {
        if let Some(value) = std::env::var_os(variable) {
            let base = PathBuf::from(value);
            if variable == "USERPROFILE" {
                roots.push(base.join("Games").join("World of Warcraft"));
            } else {
                roots.push(base.join("World of Warcraft"));
            }
        }
    }
    roots
        .into_iter()
        .map(|root| root.join(flavor.folder_name()))
        .find(|path| {
            path.is_dir()
                && ["Interface", "WTF", ".flavor.info"]
                    .iter()
                    .any(|marker| path.join(marker).exists())
        })
}

fn start_download_watcher(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut last_error: Option<String> = None;
        loop {
            let settings = app.state::<AppState>().settings();
            let root = settings.downloads_path.clone();
            let scan_result = (|| -> CoreResult<Vec<DetectedDownload>> {
                let state = app.state::<AppState>();
                let mut tracker = state
                    .download_tracker
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                let items = tracker.scan(root.as_deref().map(Path::new), chrono::Utc::now())?;
                let mut valid = Vec::new();
                for item in items {
                    match archive::inspect_archive(Path::new(&item.path)) {
                        Ok(inspection) if inspection.has_interface && inspection.has_fonts => {
                            valid.push(item);
                        }
                        Ok(_) => {
                            tracker.dismiss(&item.path);
                            state.log(
                                "warning",
                                format!(
                                    "ZIP ignored, pack structure missing: {}",
                                    item.file_name
                                ),
                            );
                        }
                        Err(error) => {
                            tracker.dismiss(&item.path);
                            state.log(
                                "warning",
                                format!(
                                    "ZIP ignored after inspection: {}: {error}",
                                    item.file_name
                                ),
                            );
                        }
                    }
                }
                Ok(valid)
            })();

            match scan_result {
                Ok(items) => {
                    last_error = None;
                    let state = app.state::<AppState>();
                    for item in items {
                        state.log(
                            "info",
                            format!("New stable ZIP detected: {}", item.file_name),
                        );
                        if settings.notifications_enabled {
                            send_notification(
                                &app,
                                "New pack ZIP detected",
                                &format!(
                                    "{} is ready to be inspected. Open AuiUpdater to choose Retail or Forever.",
                                    item.file_name
                                ),
                            );
                        }
                    }
                }
                Err(error) => {
                    let message = error.to_string();
                    if last_error.as_deref() != Some(message.as_str()) {
                        app.state::<AppState>().log(
                            "warning",
                            format!("Downloads monitoring failed: {message}"),
                        );
                        last_error = Some(message);
                    }
                }
            }
            tokio::time::sleep(std::time::Duration::from_secs(
                downloads::SCAN_INTERVAL_SECS,
            ))
            .await;
        }
    });
}

fn start_update_scheduler(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut last_check: Option<std::time::Instant> = None;
        let mut last_url: Option<String> = None;
        let mut last_interval = 0u64;
        let mut notified: HashMap<Flavor, String> = HashMap::new();

        loop {
            tokio::time::sleep(std::time::Duration::from_secs(60)).await;
            let (settings, versions) = {
                let state = app.state::<AppState>();
                let settings = state.settings();
                let versions = Flavor::ALL
                    .into_iter()
                    .map(|flavor| (flavor, state.version(flavor)))
                    .collect::<HashMap<_, _>>();
                (settings, versions)
            };
            let Some(url) = settings
                .manifest_url
                .clone()
                .filter(|url| !url.trim().is_empty())
            else {
                last_check = None;
                last_url = None;
                continue;
            };
            let interval = settings.check_interval_minutes;
            if interval == 0 {
                last_check = None;
                last_url = None;
                continue;
            }
            let due = last_url.as_deref() != Some(url.as_str())
                || last_interval != interval
                || last_check
                    .map(|instant| {
                        instant.elapsed() >= std::time::Duration::from_secs(interval * 60)
                    })
                    .unwrap_or(true);
            if !due {
                continue;
            }

            last_check = Some(std::time::Instant::now());
            last_url = Some(url.clone());
            last_interval = interval;
            match updates::check_for_updates(&url).await {
                Ok(result) => {
                    let release_count = result.releases.len();
                    let state = app.state::<AppState>();
                    for release in result.releases {
                        let current = versions
                            .get(&release.flavor)
                            .cloned()
                            .flatten()
                            .unwrap_or_default();
                        if !updates::is_newer_version(&release.version, &current)
                            || notified.get(&release.flavor) == Some(&release.version)
                        {
                            continue;
                        }
                        if settings.notifications_enabled {
                            send_notification(
                                &app,
                                "atrocityUI update available",
                                &format!(
                                    "{} {} is available. Open AuiUpdater to view available versions.",
                                    release.flavor.display_name(),
                                    release.version
                                ),
                            );
                            notified.insert(release.flavor, release.version);
                        }
                    }
                    state.log(
                        "info",
                        format!("Periodic check completed: {release_count} version(s) read."),
                    );
                }
                Err(error) => {
                    app.state::<AppState>().log(
                        "warning",
                        format!("Periodic check failed: {error}"),
                    );
                }
            }
        }
    });
}

#[cfg(desktop)]
fn setup_tray(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    use tauri::menu::{Menu, MenuItem};
    use tauri::tray::TrayIconBuilder;

    let open = MenuItem::with_id(app, "open", "Open AuiUpdater", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &quit])?;
    let mut builder = TrayIconBuilder::new()
        .tooltip("AuiUpdater")
        .menu(&menu)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show_main_window(app),
            "quit" => app.exit(0),
            _ => {}
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

#[cfg(desktop)]
fn show_main_window(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.set_focus();
    }
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            let config_dir = app.path().app_config_dir()?;
            let state = AppState::new(config_dir)?;
            app.manage(state);
            start_download_watcher(app.handle().clone());
            start_update_scheduler(app.handle().clone());
            #[cfg(desktop)]
            setup_tray(app)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            load_settings,
            open_download_page,
            pending_downloads,
            dismiss_download,
            save_settings,
            detect_installations,
            validate_game_folder,
            inspect_archive,
            install_archive,
            list_backups,
            restore_backup,
            read_logs,
            check_for_updates,
            is_wow_running
        ])
        .run(tauri::generate_context!())
        .expect("error while starting AuiUpdater");
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tauri::ipc::{CallbackFn, InvokeBody};
    use tauri::webview::InvokeRequest;

    fn invoke(
        webview: &tauri::WebviewWindow<tauri::test::MockRuntime>,
        cmd: &str,
        body: serde_json::Value,
    ) -> Result<tauri::ipc::InvokeResponseBody, serde_json::Value> {
        tauri::test::get_ipc_response(
            webview,
            InvokeRequest {
                cmd: cmd.into(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: if cfg!(windows) {
                    "http://tauri.localhost"
                } else {
                    "tauri://localhost"
                }
                .parse()
                .unwrap(),
                body: InvokeBody::Json(body),
                headers: Default::default(),
                invoke_key: tauri::test::INVOKE_KEY.to_string(),
            },
        )
    }

    #[test]
    fn download_commands_work_through_ipc() {
        let temp = tempfile::tempdir().unwrap();
        let app = tauri::test::mock_builder()
            .manage(AppState::new(temp.path().to_path_buf()).unwrap())
            .invoke_handler(tauri::generate_handler![
                dismiss_download,
                inspect_archive,
                validate_game_folder
            ])
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .unwrap();
        let webview = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .unwrap();

        let archive_path = temp.path().join("pack.zip");
        let file = fs::File::create(&archive_path).unwrap();
        let mut writer = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default();
        writer
            .start_file("Interface/AddOns/Test/test.lua", options)
            .unwrap();
        writer.write_all(b"-- test").unwrap();
        writer.start_file("Fonts/test.ttf", options).unwrap();
        writer.write_all(b"font").unwrap();
        writer.finish().unwrap();
        let archive = archive_path.to_string_lossy().to_string();

        invoke(
            &webview,
            "dismiss_download",
            serde_json::json!({ "path": archive }),
        )
        .unwrap();
        let inspection = invoke(
            &webview,
            "inspect_archive",
            serde_json::json!({ "path": archive_path.to_string_lossy() }),
        )
        .unwrap();
        assert!(
            inspection
                .deserialize::<ArchiveInspection>()
                .unwrap()
                .has_interface
        );
        invoke(
            &webview,
            "validate_game_folder",
            serde_json::json!({ "path": temp.path().to_string_lossy(), "flavor": "retail" }),
        )
        .unwrap();
    }
}
