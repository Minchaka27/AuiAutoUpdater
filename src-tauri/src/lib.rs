pub mod archive;
pub mod downloads;
pub mod error;
pub mod fsutil;
pub mod installer;
pub mod model;
pub mod updates;
#[cfg(windows)]
mod windows_runtime;

use crate::error::CoreResult;
use model::*;
use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, TryLockError};
use tauri::{AppHandle, Manager, State};

/// Config folder name used by versions up to 0.4.1, before the application
/// identifier changed. AppState::new migrates settings from it (see new()).
const LEGACY_IDENTIFIER_DIR: &str = "gg.atrocity.auiupdater";

/// Name of the persistent log file inside the config folder. Entries are
/// appended as JSON lines so support can request the file after a crash.
const LOG_FILE_NAME: &str = "aui-updater.log";
/// Above this size, the log file is rewritten with only its last entries.
const MAX_LOG_FILE_BYTES: u64 = 1024 * 1024;
/// Number of entries kept in memory and in the persisted file.
const MAX_LOG_ENTRIES: usize = 500;

fn persisted_log_path(config_dir: &Path) -> PathBuf {
    config_dir.join(LOG_FILE_NAME)
}

/// Reads the persisted log file back (last entries only) so the logs view
/// still shows the previous session after a restart.
fn load_persisted_logs(config_dir: &Path) -> Vec<LogEntry> {
    let Ok(bytes) = fs::read(persisted_log_path(config_dir)) else {
        return Vec::new();
    };
    let text = String::from_utf8_lossy(&bytes);
    let entries = text
        .lines()
        .filter_map(|line| serde_json::from_str::<LogEntry>(line).ok())
        .collect::<Vec<_>>();
    let skip = entries.len().saturating_sub(MAX_LOG_ENTRIES);
    entries.into_iter().skip(skip).collect()
}

/// Rewrites the log file with only its last entries when it grows too big.
fn trim_persisted_logs(config_dir: &Path) {
    let path = persisted_log_path(config_dir);
    let entries = load_persisted_logs(config_dir);
    let mut content = String::new();
    for entry in &entries {
        if let Ok(line) = serde_json::to_string(entry) {
            content.push_str(&line);
            content.push('\n');
        }
    }
    if let Err(error) = fs::write(&path, content) {
        eprintln!("Unable to trim the log file {}: {error}", path.display());
    }
}

pub struct AppState {
    config_dir: PathBuf,
    settings: Mutex<Settings>,
    logs: Mutex<Vec<LogEntry>>,
    download_tracker: Mutex<downloads::DownloadTracker>,
    update_cache: Mutex<Option<CachedUpdateCheck>>,
    operation: Mutex<()>,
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
        // A crash between creating the temporary file of an atomic write and
        // persisting it can leave a stale .tmp* file behind; clean those at
        // startup so the config folder stays tidy.
        if let Ok(entries) = fs::read_dir(&config_dir) {
            for entry in entries.flatten() {
                if entry.file_name().to_string_lossy().starts_with(".tmp") {
                    let _ = fs::remove_file(entry.path());
                }
            }
        }
        let settings_path = config_dir.join("settings.json");
        // Versions up to 0.4.1 used a different application identifier, and
        // the config folder is named after it: updating across that change
        // would otherwise silently reset every path. When the new folder has
        // no settings yet but the legacy one does, migrate them instead.
        // Existing settings in the new folder are never overwritten, and the
        // backups themselves stay exactly where the user put them.
        let mut migrated_from_legacy = false;
        if !settings_path.exists() {
            if let Some(legacy_dir) = config_dir
                .parent()
                .map(|parent| parent.join(LEGACY_IDENTIFIER_DIR))
            {
                let legacy_settings = legacy_dir.join("settings.json");
                if legacy_settings.is_file() {
                    match fs::copy(&legacy_settings, &settings_path) {
                        Ok(_) => {
                            migrated_from_legacy = true;
                            // The update-check cache is harmless to carry over.
                            let legacy_cache = legacy_dir.join("update-check.json");
                            if legacy_cache.is_file() {
                                let _ =
                                    fs::copy(&legacy_cache, config_dir.join("update-check.json"));
                            }
                        }
                        Err(error) => {
                            eprintln!(
                                "Unable to migrate settings from {}: {error}",
                                legacy_settings.display()
                            );
                        }
                    }
                }
            }
        }
        // A corrupted settings file must never silently reset every path:
        // fall back to defaults but keep a warning in the logs.
        let mut settings_warning: Option<String> = None;
        let mut settings = match fs::read(&settings_path) {
            Ok(bytes) => match serde_json::from_slice::<Settings>(&bytes) {
                Ok(parsed) => parsed,
                Err(error) => {
                    settings_warning = Some(format!(
                        "settings.json could not be parsed ({error}); default settings were loaded. Fix or remove the file in the config folder to recover your previous paths."
                    ));
                    Settings::default()
                }
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Settings::default(),
            Err(error) => {
                settings_warning = Some(format!(
                    "settings.json could not be read ({error}); default settings were loaded."
                ));
                Settings::default()
            }
        };
        settings.normalize();
        if settings.backup_root.trim().is_empty() {
            settings.backup_root = config_dir.join("backups").to_string_lossy().to_string();
        }
        if settings.downloads_path.is_none() {
            settings.downloads_path = default_downloads_path();
        }

        // The last successful version check is reloaded from disk so the
        // dashboard can show it right after a restart, without downloading
        // the source again.
        let update_cache = fs::read(config_dir.join("update-check.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice::<CachedUpdateCheck>(&bytes).ok());

        let config_dir_clone = config_dir.clone();
        let state = Self {
            config_dir,
            settings: Mutex::new(settings),
            logs: Mutex::new(load_persisted_logs(&config_dir_clone)),
            download_tracker: Mutex::new(downloads::DownloadTracker::default()),
            update_cache: Mutex::new(update_cache),
            operation: Mutex::new(()),
        };
        if let Some(warning) = settings_warning {
            state.log("warning", warning);
        }
        if migrated_from_legacy {
            state.log(
                "info",
                format!(
                    "Settings migrated from the previous application identifier folder ({LEGACY_IDENTIFIER_DIR}). Paths and preferences were kept; existing backups remain at their current location."
                ),
            );
        }
        Ok(state)
    }

    /// Reserves the game folders for one destructive operation.
    ///
    /// Installation and restoration both swap folders in place: running two of
    /// them at once would interleave their renames. The guard is released when
    /// the operation finishes, so the interface can try again afterwards.
    fn begin_operation(&self) -> Result<MutexGuard<'_, ()>, String> {
        match self.operation.try_lock() {
            Ok(guard) => Ok(guard),
            Err(TryLockError::Poisoned(poisoned)) => Ok(poisoned.into_inner()),
            Err(TryLockError::WouldBlock) => Err(
                "Another installation or restore is already running. Wait for it to finish.".into(),
            ),
        }
    }

    fn settings(&self) -> Settings {
        self.settings
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    fn log(&self, level: &str, message: impl Into<String>) {
        let entry = LogEntry {
            timestamp: chrono::Utc::now().to_rfc3339(),
            level: level.into(),
            message: message.into(),
        };
        // The mutex serializes the in-memory list AND the file appends, so a
        // concurrent trim can never interleave with an append and lose
        // entries. The in-memory list is a cache of the file: a crash never
        // loses the entries already written.
        let mut logs = self
            .logs
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        logs.push(entry.clone());
        if logs.len() > MAX_LOG_ENTRIES {
            let excess = logs.len() - MAX_LOG_ENTRIES;
            logs.drain(0..excess);
        }
        self.persist_log(&entry);
    }

    /// Appends one entry to the persistent log file (JSON lines).
    fn persist_log(&self, entry: &LogEntry) {
        let path = persisted_log_path(&self.config_dir);
        let append = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .and_then(|mut file| {
                let line = serde_json::to_string(entry)?;
                writeln!(file, "{line}")
            });
        if let Err(error) = append {
            eprintln!(
                "Unable to persist a log entry to {}: {error}",
                path.display()
            );
            return;
        }
        let too_big = fs::metadata(&path)
            .map(|metadata| metadata.len() > MAX_LOG_FILE_BYTES)
            .unwrap_or(false);
        if too_big {
            trim_persisted_logs(&self.config_dir);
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

    /// Returns the cached result of the last successful version check, but
    /// only when it was made against the given source: a cached result from
    /// another manifest URL must never be displayed for the current one.
    fn cached_update_check(&self, source_url: &str) -> Option<UpdateCheckResult> {
        self.update_cache
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .as_ref()
            .filter(|cached| cached.source_url == source_url)
            .map(|cached| cached.result.clone())
    }

    /// Keeps the last successful version check in memory and on disk so the
    /// interface can display it without downloading the source again.
    fn store_update_check(&self, source_url: &str, result: &UpdateCheckResult) {
        let cached = CachedUpdateCheck {
            source_url: source_url.to_string(),
            result: result.clone(),
        };
        *self
            .update_cache
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(cached.clone());
        match serde_json::to_vec_pretty(&cached) {
            Ok(bytes) => {
                if let Err(error) = write_json_atomic(&self.config_dir, "update-check.json", &bytes)
                {
                    self.log(
                        "warning",
                        format!("Unable to persist the version check cache: {error}"),
                    );
                }
            }
            Err(error) => {
                self.log(
                    "warning",
                    format!("Unable to serialize the version check cache: {error}"),
                );
            }
        }
    }
}

/// Writes JSON bytes to `dir/file_name` atomically: the content goes to a
/// temporary file in the same folder first, then replaces the target in one
/// rename, so a crash mid-write can never leave a half-written file.
fn write_json_atomic(dir: &Path, file_name: &str, bytes: &[u8]) -> Result<(), String> {
    let target = dir.join(file_name);
    let mut temporary = tempfile::NamedTempFile::new_in(dir).map_err(|error| error.to_string())?;
    temporary
        .write_all(bytes)
        .map_err(|error| error.to_string())?;
    temporary
        .persist(&target)
        .map_err(|error| error.error.to_string())?;
    Ok(())
}

/// Runs a blocking command body on the blocking thread pool.
///
/// Tauri executes synchronous commands on the main thread; every command here
/// is `async` and delegates its filesystem / process work to this helper so
/// that a slow operation (ZIP inspection, `tasklist`, folder scan) never
/// freezes the interface or delays other commands.
async fn run_blocking<T: Send + 'static>(
    task: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(task)
        .await
        .map_err(|error| format!("Background task failed: {error}"))?
}

#[tauri::command]
async fn load_settings(state: State<'_, Arc<AppState>>) -> Result<Settings, String> {
    let state = state.inner().clone();
    run_blocking(move || Ok(state.settings())).await
}

const OFFICIAL_PERKS_URL: &str = "https://atrocity.gg/perks";

#[tauri::command]
async fn open_download_page(state: State<'_, Arc<AppState>>) -> Result<(), String> {
    let state = state.inner().clone();
    run_blocking(move || {
        webbrowser::open(OFFICIAL_PERKS_URL)
            .map_err(|error| format!("Unable to open the browser: {error}"))?;
        state.log(
            "info",
            "Opening the official atrocity.gg/perks page requested.",
        );
        Ok(())
    })
    .await
}

#[tauri::command]
async fn pending_downloads(
    state: State<'_, Arc<AppState>>,
) -> Result<Vec<DetectedDownload>, String> {
    let state = state.inner().clone();
    run_blocking(move || Ok(state.pending_downloads())).await
}

#[tauri::command]
async fn dismiss_download(path: String, state: State<'_, Arc<AppState>>) -> Result<(), String> {
    if path.trim().is_empty() || path.len() > 4096 {
        return Err("The download path to dismiss is invalid.".into());
    }
    let state = state.inner().clone();
    run_blocking(move || {
        state.dismiss_download(&path);
        Ok(())
    })
    .await
}

#[tauri::command]
async fn save_settings(
    mut settings: Settings,
    state: State<'_, Arc<AppState>>,
) -> Result<Settings, String> {
    let state = state.inner().clone();
    run_blocking(move || {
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
        if let Err(error) = write_json_atomic(&state.config_dir, "settings.json", &bytes) {
            let _ = apply_launch_on_startup(previous.launch_on_startup);
            return Err(error);
        }
        let mut current = state
            .settings
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *current = settings.clone();
        drop(current);
        state.log("info", "Settings saved.");
        Ok(settings)
    })
    .await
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
                return Err(format!("Unable to disable automatic startup: {error}"));
            }
        }
    }
    Ok(())
}

#[cfg(not(windows))]
fn apply_launch_on_startup(_enabled: bool) -> Result<(), String> {
    Ok(())
}

/// Resolves the WoW folder of a flavor: configured path first, then common
/// install locations.
fn resolve_game_path(settings: &Settings, flavor: Flavor) -> PathBuf {
    settings
        .path_for(flavor)
        .map(PathBuf::from)
        .map(|path| resolve_flavor_path(path, flavor))
        .or_else(|| discover_common_install(flavor))
        .unwrap_or_default()
}

/// Reads the installed version of each flavor from the WoW folder itself
/// (version marker written at installation time). A flavor without a marker
/// is reported as not installed.
fn installed_versions(settings: &Settings) -> HashMap<Flavor, Option<String>> {
    Flavor::ALL
        .into_iter()
        .map(|flavor| {
            let path = resolve_game_path(settings, flavor);
            let version = if path.as_os_str().is_empty() {
                None
            } else {
                installer::read_installed_version(&path, flavor)
            };
            (flavor, version)
        })
        .collect()
}

#[tauri::command]
async fn detect_installations(state: State<'_, Arc<AppState>>) -> Result<Vec<GameStatus>, String> {
    let state = state.inner().clone();
    run_blocking(move || {
        let settings = state.settings();
        let mut statuses = Vec::new();
        for flavor in Flavor::ALL {
            let path = resolve_game_path(&settings, flavor);
            statuses.push(installer::game_status(&path.to_string_lossy(), flavor));
        }
        Ok(statuses)
    })
    .await
}

#[tauri::command]
async fn validate_game_folder(path: String, flavor: Flavor) -> Result<GameStatus, String> {
    run_blocking(move || Ok(installer::game_status(&path, flavor))).await
}

#[tauri::command]
async fn inspect_archive(
    path: String,
    state: State<'_, Arc<AppState>>,
) -> Result<ArchiveInspection, String> {
    let state = state.inner().clone();
    run_blocking(move || {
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
    })
    .await
}

#[tauri::command]
async fn install_archive(
    archive_path: String,
    flavor: Flavor,
    game_dir: String,
    backup_root: String,
    version: Option<String>,
    expected_sha256: Option<String>,
    state: State<'_, Arc<AppState>>,
) -> Result<InstallResult, String> {
    let state = state.inner().clone();
    run_blocking(move || {
        let _operation = state.begin_operation()?;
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
            expected_sha256.as_deref(),
        )
        .map_err(|error| {
            state.log("error", format!("Installation {flavor} failed: {error}"));
            error.to_string()
        })?;

        if let Err(error) =
            installer::prune_backups(Path::new(&backup_root), settings.retain_backups, flavor)
        {
            result
                .warnings
                .push(format!("Backup cleanup failed: {error}"));
            state.log("warning", format!("Backup cleanup failed: {error}"));
        }
        state.log(
            "info",
            format!("Installation {} completed: {}", flavor, result.message),
        );
        Ok(result)
    })
    .await
}

#[tauri::command]
async fn list_backups(
    backup_root: String,
    state: State<'_, Arc<AppState>>,
) -> Result<Vec<BackupEntry>, String> {
    let state = state.inner().clone();
    run_blocking(move || {
        let settings = state.settings();
        let root = if backup_root.trim().is_empty() {
            settings.backup_root
        } else {
            backup_root
        };
        installer::list_backups(Path::new(&root)).map_err(|error| error.to_string())
    })
    .await
}

#[tauri::command]
async fn restore_backup(
    backup_id: String,
    backup_root: String,
    game_dir: String,
    flavor: Flavor,
    state: State<'_, Arc<AppState>>,
) -> Result<RestoreResult, String> {
    let state = state.inner().clone();
    run_blocking(move || {
        let _operation = state.begin_operation()?;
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
        // The restored Interface folder carries its own version marker, so
        // the installed version automatically reflects the restored state.
        let result =
            installer::restore_backup(&backup_id, Path::new(&root), Path::new(&game_dir), flavor)
                .map_err(|error| {
                state.log("error", format!("Restore {flavor} failed: {error}"));
                error.to_string()
            })?;
        // A restore creates a safety backup: apply the retention policy
        // here too, otherwise restored backups would accumulate forever.
        let mut message = result.message.clone();
        if let Err(error) =
            installer::prune_backups(Path::new(&root), settings.retain_backups, flavor)
        {
            state.log("warning", format!("Backup cleanup failed: {error}"));
            message.push_str(&format!(" Backup cleanup failed: {error}"));
        }
        state.log("info", format!("Restore {} completed: {}", flavor, message));
        Ok(RestoreResult {
            backup_id: result.backup_id,
            message,
        })
    })
    .await
}

#[tauri::command]
async fn read_logs(state: State<'_, Arc<AppState>>) -> Result<Vec<LogEntry>, String> {
    let state = state.inner().clone();
    run_blocking(move || Ok(state.logs())).await
}

/// Absolute path of the persistent log file, so the interface can tell the
/// user where to find it for support.
#[tauri::command]
async fn log_file_path(state: State<'_, Arc<AppState>>) -> Result<String, String> {
    let state = state.inner().clone();
    run_blocking(move || {
        Ok(persisted_log_path(&state.config_dir)
            .to_string_lossy()
            .to_string())
    })
    .await
}

/// Scans the configured game folders for temporary folders left behind by an
/// operation interrupted by a crash or a power loss.
fn find_interrupted_operations(settings: &Settings) -> Vec<InterruptedOperation> {
    let mut found = Vec::new();
    for flavor in Flavor::ALL {
        let path = resolve_game_path(settings, flavor);
        if path.as_os_str().is_empty() || !path.is_dir() {
            continue;
        }
        for leftover in installer::find_leftover_temp_dirs(&path) {
            found.push(InterruptedOperation {
                flavor,
                path: leftover.to_string_lossy().to_string(),
            });
        }
    }
    found
}

/// Leftover temporary folders from an operation interrupted by a crash.
/// Detection only: nothing is deleted or rolled back automatically.
#[tauri::command]
async fn interrupted_operations(
    state: State<'_, Arc<AppState>>,
) -> Result<Vec<InterruptedOperation>, String> {
    let state = state.inner().clone();
    run_blocking(move || {
        let settings = state.settings();
        Ok(find_interrupted_operations(&settings))
    })
    .await
}

#[tauri::command]
async fn check_for_updates(
    manifest_url: String,
    notify: Option<bool>,
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<UpdateCheckResult, String> {
    let notifications_enabled = state.settings().notifications_enabled;
    // A manual check requested from the dashboard must not trigger a toast:
    // the user just asked for the result and sees it in the interface.
    // Only the background scheduler notifies (notify defaults to true for
    // older callers that do not pass the flag).
    let notify = notify.unwrap_or(true);
    let settings = state.settings();
    // Current versions are read from the WoW folders themselves.
    let versions = run_blocking(move || Ok(installed_versions(&settings))).await?;
    let source_url = manifest_url.trim().to_string();
    let result = updates::check_for_updates(&source_url)
        .await
        .map_err(|error| error.to_string())?;
    let new_releases = result
        .releases
        .iter()
        .filter(|release| {
            // No notification for a flavor with nothing installed:
            // there is nothing to update.
            let installed = versions.get(&release.flavor).cloned().flatten();
            updates::is_update_available(installed.as_deref(), &release.version)
        })
        .collect::<Vec<_>>();
    if notifications_enabled && notify && !new_releases.is_empty() {
        let versions = new_releases
            .iter()
            .take(3)
            .map(|release| format!("{} {}", release.flavor.display_name(), release.version))
            .collect::<Vec<_>>()
            .join(", ");
        send_notification(
            &app,
            "atrocityUI update available",
            &format!(
                "Detected version(s): {versions}. Open AuiUpdater to view available versions."
            ),
        );
    }
    state.log("info", format!("Version check: {}", result.message));
    // Keep the result so the dashboard can display it later without
    // downloading the source again.
    state.store_update_check(&source_url, &result);
    Ok(result)
}

/// Returns the result of the last successful version check when it matches
/// the currently configured source, so the dashboard can display it without
/// downloading the changelog again. Returns null when no check has succeeded
/// yet for this source.
#[tauri::command]
async fn last_update_check(
    state: State<'_, Arc<AppState>>,
) -> Result<Option<UpdateCheckResult>, String> {
    let state = state.inner().clone();
    run_blocking(move || {
        let settings = state.settings();
        let source = settings
            .manifest_url
            .as_deref()
            .map(str::trim)
            .unwrap_or_default();
        Ok(state.cached_update_check(source))
    })
    .await
}

#[cfg(windows)]
fn send_notification(app: &AppHandle, title: &str, body: &str) {
    let app_id =
        windows_runtime::toast_app_id(&app.config().identifier, tauri::is_dev()).to_string();
    let title = title.to_string();
    let body = body.to_string();
    let spawn = std::thread::Builder::new()
        .name("notification".into())
        .spawn(move || {
            if let Err(error) = windows_runtime::show_toast(&app_id, &title, &body) {
                eprintln!("Windows notification failed: {error}");
            }
        });
    if let Err(error) = spawn {
        eprintln!("Unable to start the Windows notification thread: {error}");
    }
}

#[cfg(not(windows))]
fn send_notification(_app: &AppHandle, _title: &str, _body: &str) {}

#[tauri::command]
async fn is_wow_running() -> Result<bool, String> {
    run_blocking(wow_running).await
}

fn ensure_wow_closed() -> Result<(), String> {
    if wow_running()? {
        return Err("WoW is still running. Close the game before modifying its folders.".into());
    }
    Ok(())
}

#[cfg(windows)]
fn wow_running() -> Result<bool, String> {
    use std::os::windows::process::CommandExt;
    // Without this flag, every `tasklist` call flashes a console window and
    // steals focus, because the release build runs without a console.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let output = std::process::Command::new("tasklist")
        .args(["/FO", "CSV", "/NH"])
        .creation_flags(CREATE_NO_WINDOW)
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

/// Fixed drive roots (C:\, D:\, ...) on Windows, so WoW installations on
/// secondary disks are discovered too. Returns nothing on other platforms.
///
/// The drive type is checked with GetDriveTypeW rather than is_dir(): a
/// disconnected network mapping answers is_dir() only after an SMB timeout
/// (tens of seconds), and removable/optical drives are not worth scanning.
#[cfg(windows)]
fn fixed_drive_roots() -> Vec<PathBuf> {
    use windows_sys::Win32::Storage::FileSystem::GetDriveTypeW;
    use windows_sys::Win32::System::WindowsProgramming::DRIVE_FIXED;
    (b'C'..=b'Z')
        .filter_map(|letter| {
            let root = format!("{}:\\", letter as char);
            let wide: Vec<u16> = root.encode_utf16().chain(std::iter::once(0)).collect();
            // SAFETY: `wide` is a valid null-terminated UTF-16 string that
            // outlives the call; GetDriveTypeW only reads it.
            if unsafe { GetDriveTypeW(wide.as_ptr()) } != DRIVE_FIXED {
                return None;
            }
            let path = PathBuf::from(&root);
            path.is_dir().then_some(path)
        })
        .collect()
}

#[cfg(not(windows))]
fn fixed_drive_roots() -> Vec<PathBuf> {
    Vec::new()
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
    // WoW is often installed on another disk: scan every existing drive root.
    for drive in fixed_drive_roots() {
        roots.push(drive.join("World of Warcraft"));
        roots.push(drive.join("Games").join("World of Warcraft"));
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
            let settings = app.state::<Arc<AppState>>().settings();
            let root = settings.downloads_path.clone();
            let scan_result = (|| -> CoreResult<Vec<DetectedDownload>> {
                let state = app.state::<Arc<AppState>>();
                // The tracker lock is only held for the directory scan.
                // ZIP inspection runs outside the lock: inspecting a large
                // pack can take seconds and must not block the
                // `pending_downloads` command polled by the frontend.
                let items = {
                    let mut tracker = state
                        .download_tracker
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    tracker.scan(root.as_deref().map(Path::new), chrono::Utc::now())?
                };
                let mut valid = Vec::new();
                let mut rejected: Vec<(String, String)> = Vec::new();
                for item in items {
                    match archive::inspect_archive(Path::new(&item.path)) {
                        Ok(inspection) if inspection.has_interface && inspection.has_fonts => {
                            valid.push(item);
                        }
                        Ok(_) => rejected.push((
                            item.path.clone(),
                            format!("ZIP ignored, pack structure missing: {}", item.file_name),
                        )),
                        Err(error) => rejected.push((
                            item.path.clone(),
                            format!("ZIP ignored after inspection: {}: {error}", item.file_name),
                        )),
                    }
                }
                if !rejected.is_empty() {
                    {
                        let mut tracker = state
                            .download_tracker
                            .lock()
                            .unwrap_or_else(|poisoned| poisoned.into_inner());
                        for (path, _) in &rejected {
                            tracker.dismiss(path);
                        }
                    }
                    for (_, message) in rejected {
                        state.log("warning", message);
                    }
                }
                Ok(valid)
            })();

            match scan_result {
                Ok(items) => {
                    last_error = None;
                    let state = app.state::<Arc<AppState>>();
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
                        app.state::<Arc<AppState>>()
                            .log("warning", format!("Downloads monitoring failed: {message}"));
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
            let settings = app.state::<Arc<AppState>>().settings();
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

            // Installed versions are read from the WoW folders themselves
            // (version marker), never from a local cache.
            let versions = {
                let settings = settings.clone();
                match run_blocking(move || Ok(installed_versions(&settings))).await {
                    Ok(versions) => versions,
                    Err(error) => {
                        app.state::<Arc<AppState>>()
                            .log("warning", format!("Periodic version read failed: {error}"));
                        continue;
                    }
                }
            };

            match updates::check_for_updates(&url).await {
                Ok(result) => {
                    let release_count = result.releases.len();
                    let state = app.state::<Arc<AppState>>();
                    // Feed the cache so the dashboard shows these releases
                    // without requiring a manual check.
                    state.store_update_check(&url, &result);
                    for release in &result.releases {
                        // Nothing installed for this flavor: nothing to update.
                        let installed = versions.get(&release.flavor).cloned().flatten();
                        if !updates::is_update_available(installed.as_deref(), &release.version)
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
                            notified.insert(release.flavor, release.version.clone());
                        }
                    }
                    state.log(
                        "info",
                        format!("Periodic check completed: {release_count} version(s) read."),
                    );
                }
                Err(error) => {
                    app.state::<Arc<AppState>>()
                        .log("warning", format!("Periodic check failed: {error}"));
                }
            }
        }
    });
}

#[cfg(desktop)]
fn setup_tray(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    use tauri::menu::{Menu, MenuItem};
    use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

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
        })
        // Left-click on the tray icon restores the window (it may have been
        // hidden to the notification area via the close dialog).
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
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
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            #[cfg(windows)]
            {
                match windows_runtime::InstanceGuard::acquire(app.handle())? {
                    windows_runtime::InstanceGuard::Primary(instance) => {
                        app.manage(instance);
                    }
                    windows_runtime::InstanceGuard::Secondary => {
                        app.cleanup_before_exit();
                        std::process::exit(0);
                    }
                }
            }
            let config_dir = app.path().app_config_dir()?;
            let state = Arc::new(AppState::new(config_dir)?);
            // Shared behind an Arc so async commands can move a cheap clone
            // onto the blocking thread pool.
            app.manage(state.clone());
            // Detect leftovers of an operation interrupted by a crash during
            // the previous session, and journal them for support.
            {
                let state = state.clone();
                tauri::async_runtime::spawn_blocking(move || {
                    let settings = state.settings();
                    for operation in find_interrupted_operations(&settings) {
                        state.log(
                            "warning",
                            format!(
                                "Leftover temporary folder from an interrupted operation detected: {}. Do not delete it before checking the backups and the game folders.",
                                operation.path
                            ),
                        );
                    }
                });
            }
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
            log_file_path,
            interrupted_operations,
            check_for_updates,
            last_update_check,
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
    fn a_concurrent_destructive_operation_is_refused() {
        let temp = tempfile::tempdir().unwrap();
        let state = AppState::new(temp.path().to_path_buf()).unwrap();

        let running = state.begin_operation().unwrap();
        assert!(state.begin_operation().is_err());

        // The refusal does not poison the lock: the next attempt succeeds.
        drop(running);
        assert!(state.begin_operation().is_ok());
    }

    #[test]
    fn json_writes_are_atomic_and_leave_no_temporary_file() {
        let temp = tempfile::tempdir().unwrap();
        write_json_atomic(temp.path(), "settings.json", b"{\"a\":1}").unwrap();
        assert_eq!(
            fs::read(temp.path().join("settings.json")).unwrap(),
            b"{\"a\":1}"
        );
        // Rewriting over an existing file works and keeps the new content.
        write_json_atomic(temp.path(), "settings.json", b"{\"a\":2}").unwrap();
        assert_eq!(
            fs::read(temp.path().join("settings.json")).unwrap(),
            b"{\"a\":2}"
        );
        // No temporary file is left behind.
        let remaining = fs::read_dir(temp.path()).unwrap().count();
        assert_eq!(remaining, 1);
    }

    #[test]
    fn corrupted_settings_fall_back_to_defaults_with_a_logged_warning() {
        let temp = tempfile::tempdir().unwrap();
        fs::write(temp.path().join("settings.json"), b"not json").unwrap();
        let state = AppState::new(temp.path().to_path_buf()).unwrap();
        // Defaults are loaded...
        assert!(state.settings().retail_path.is_none());
        // ...and the fallback is journaled instead of being silent.
        assert!(state.logs().iter().any(|entry| entry.level == "warning"
            && entry.message.contains("settings.json could not be parsed")));
    }

    #[test]
    fn logs_are_persisted_and_reloaded_after_a_restart() {
        let temp = tempfile::tempdir().unwrap();
        {
            let state = AppState::new(temp.path().to_path_buf()).unwrap();
            state.log("info", "first session entry");
        }
        let reloaded = AppState::new(temp.path().to_path_buf()).unwrap();
        assert!(reloaded
            .logs()
            .iter()
            .any(|entry| entry.message == "first session entry"));
        assert!(persisted_log_path(temp.path()).is_file());
    }

    #[test]
    fn settings_are_migrated_from_the_legacy_identifier_folder() {
        let temp = tempfile::tempdir().unwrap();
        let legacy = temp.path().join(LEGACY_IDENTIFIER_DIR);
        let current = temp.path().join("io.github.minchaka27.auiupdater");
        fs::create_dir_all(&legacy).unwrap();
        let old = Settings {
            retail_path: Some("C:/Games/WoW/_retail_".into()),
            retain_backups: 7,
            ..Settings::default()
        };
        fs::write(
            legacy.join("settings.json"),
            serde_json::to_vec_pretty(&old).unwrap(),
        )
        .unwrap();

        let state = AppState::new(current.clone()).unwrap();
        // The legacy settings are loaded...
        assert_eq!(
            state.settings().retail_path.as_deref(),
            Some("C:/Games/WoW/_retail_")
        );
        assert_eq!(state.settings().retain_backups, 7);
        // ...persisted in the new folder...
        assert!(current.join("settings.json").is_file());
        // ...and the migration is journaled.
        assert!(state
            .logs()
            .iter()
            .any(|entry| entry.message.contains("migrated")));
    }

    #[test]
    fn existing_settings_are_never_overwritten_by_the_legacy_folder() {
        let temp = tempfile::tempdir().unwrap();
        let legacy = temp.path().join(LEGACY_IDENTIFIER_DIR);
        let current = temp.path().join("io.github.minchaka27.auiupdater");
        fs::create_dir_all(&legacy).unwrap();
        fs::create_dir_all(&current).unwrap();
        let old = Settings {
            retain_backups: 9,
            ..Settings::default()
        };
        fs::write(
            legacy.join("settings.json"),
            serde_json::to_vec_pretty(&old).unwrap(),
        )
        .unwrap();
        let mine = Settings {
            retain_backups: 3,
            ..Settings::default()
        };
        fs::write(
            current.join("settings.json"),
            serde_json::to_vec_pretty(&mine).unwrap(),
        )
        .unwrap();

        let state = AppState::new(current).unwrap();
        assert_eq!(state.settings().retain_backups, 3);
        assert!(!state
            .logs()
            .iter()
            .any(|entry| entry.message.contains("migrated")));
    }

    #[test]
    fn interrupted_operations_are_reported_without_deleting_anything() {
        let temp = tempfile::tempdir().unwrap();
        let retail = temp.path().join("_retail_");
        let forever = temp.path().join("_forever_");
        fs::create_dir_all(retail.join("Interface")).unwrap();
        fs::create_dir_all(forever.join("Interface")).unwrap();
        let leftover = retail.join(".aui-updater-transaction-1-2-3");
        fs::create_dir_all(&leftover).unwrap();

        // Both flavors are configured so the scan never falls back to
        // probing real drives.
        let settings = Settings {
            retail_path: Some(retail.to_string_lossy().to_string()),
            forever_path: Some(forever.to_string_lossy().to_string()),
            ..Settings::default()
        };

        let found = find_interrupted_operations(&settings);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].flavor, Flavor::Retail);
        assert!(found[0].path.contains(".aui-updater-transaction-"));
        // Detection never deletes anything.
        assert!(leftover.is_dir());
        assert!(retail.join("Interface").is_dir());
    }

    #[test]
    fn update_check_cache_only_matches_its_own_source() {
        let temp = tempfile::tempdir().unwrap();
        let state = AppState::new(temp.path().to_path_buf()).unwrap();
        assert!(state.cached_update_check("https://example.org/a").is_none());

        let result = UpdateCheckResult {
            checked_at: "2026-01-01T00:00:00Z".into(),
            releases: vec![],
            message: "1 version(s) found in the test source.".into(),
        };
        state.store_update_check("https://example.org/a", &result);

        assert_eq!(
            state
                .cached_update_check("https://example.org/a")
                .map(|cached| cached.message),
            Some("1 version(s) found in the test source.".into())
        );
        // A result cached for another source must never be served.
        assert!(state.cached_update_check("https://example.org/b").is_none());
        assert!(state.cached_update_check("").is_none());

        // The cache survives a restart: it is reloaded from the config folder.
        let reloaded = AppState::new(temp.path().to_path_buf()).unwrap();
        assert!(reloaded
            .cached_update_check("https://example.org/a")
            .is_some());
        assert!(reloaded
            .cached_update_check("https://example.org/b")
            .is_none());
    }

    #[test]
    fn download_commands_work_through_ipc() {
        let temp = tempfile::tempdir().unwrap();
        let app = tauri::test::mock_builder()
            .manage(Arc::new(AppState::new(temp.path().to_path_buf()).unwrap()))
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
