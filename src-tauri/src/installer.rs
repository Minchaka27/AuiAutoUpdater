use crate::archive::{
    analyze_archive, ensure_installable, extract_allowed, open_archive, sha256_file, ArchiveLayout,
};
use crate::error::{invalid, CoreError, CoreResult};
use crate::fsutil::{
    assert_not_link, canonicalize_with_missing, copy_recursive, ensure_separate, path_size,
    remove_path, validate_game_dir, GAME_FOLDERS, REPLACED_FOLDERS,
};
use crate::model::{BackupEntry, BackupMetadata, Flavor, GameStatus, InstallResult, RestoreResult};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static DIRECTORY_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TransactionJournal {
    operation: String,
    flavor: Flavor,
    folders: Vec<String>,
    phase: String,
}

/// Name of the version marker written inside the game folder at installation
/// time (`Interface/aui-updater-version.json`). It is a fallback source for
/// the installed version: the primary source is the pack's own `.toc` file
/// (see `read_toc_version`).
pub const VERSION_MARKER_FILE: &str = "aui-updater-version.json";
const MAX_INSTALLED_MARKER_SIZE: u64 = 64 * 1024;

/// Relative path of the pack's own version carrier: the atrocityUI installer
/// addon's .toc file. Since pack release 30.1, its `## Version:` tag is the
/// release version shown on the official website.
const PACK_TOC_PATH: &str = "Interface/AddOns/atrocityUI/atrocityUI.toc";
const MAX_TOC_SIZE: u64 = 256 * 1024;

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct InstalledVersionMarker {
    version: String,
    flavor: Option<Flavor>,
}

/// Reads the pack version from the atrocityUI addon's .toc file
/// (`## Version:` tag). This is the pack's own version, so it also works for
/// packs installed manually, outside AuiUpdater.
fn read_toc_version(game_dir: &Path) -> Option<String> {
    let addon_dir = game_dir.join("Interface").join("AddOns").join("atrocityUI");
    assert_not_link(&addon_dir).ok()?;
    let toc_path = game_dir.join(PACK_TOC_PATH);
    assert_not_link(&toc_path).ok()?;
    let metadata = fs::metadata(&toc_path).ok()?;
    if !metadata.is_file() || metadata.len() > MAX_TOC_SIZE {
        return None;
    }
    let content = fs::read_to_string(&toc_path).ok()?;
    for line in content.lines() {
        let line = line.trim().trim_start_matches('\u{FEFF}');
        let Some((tag, value)) = line.split_once(':') else {
            continue;
        };
        if tag.trim().to_ascii_lowercase().replace(' ', "") != "##version" {
            continue;
        }
        let version = value.trim();
        if version.is_empty()
            || version.len() > 128
            || version.chars().any(|character| character.is_control())
        {
            return None;
        }
        return Some(version.to_string());
    }
    None
}

/// Reads the installed version from the game folder itself.
///
/// 1. The pack's own `## Version:` tag in `atrocityUI.toc` (the real pack
///    version, present even for manually installed packs);
/// 2. failing that, the marker AuiUpdater writes at installation time.
///
/// Returns `None` when neither is present, unreadable, invalid or tagged for
/// another flavor — in other words: no pack detected.
pub fn read_installed_version(game_dir: &Path, flavor: Flavor) -> Option<String> {
    if let Some(version) = read_toc_version(game_dir) {
        return Some(version);
    }
    let marker_path = game_dir.join("Interface").join(VERSION_MARKER_FILE);
    assert_not_link(&marker_path).ok()?;
    let metadata = fs::metadata(&marker_path).ok()?;
    if !metadata.is_file() || metadata.len() > MAX_INSTALLED_MARKER_SIZE {
        return None;
    }
    let bytes = fs::read(&marker_path).ok()?;
    let marker: InstalledVersionMarker = serde_json::from_slice(&bytes).ok()?;
    if let Some(marker_flavor) = marker.flavor {
        if marker_flavor != flavor {
            return None;
        }
    }
    let version = marker.version.trim();
    if version.is_empty()
        || version.len() > 128
        || version.chars().any(|character| character.is_control())
    {
        return None;
    }
    Some(version.to_string())
}

/// Writes the version marker into the staged `Interface` folder, so that it
/// lands in the game folder atomically with the folder swap and is covered by
/// the same backup / rollback as the rest of `Interface`.
fn write_installed_version_marker(staging: &Path, flavor: Flavor, version: &str) -> CoreResult<()> {
    let interface = staging.join("Interface");
    fs::create_dir_all(&interface)?;
    let marker = InstalledVersionMarker {
        version: version.to_string(),
        flavor: Some(flavor),
    };
    let bytes = serde_json::to_vec_pretty(&marker)?;
    fs::write(interface.join(VERSION_MARKER_FILE), bytes)?;
    Ok(())
}

pub fn game_status(path: &str, flavor: Flavor) -> GameStatus {
    if path.trim().is_empty() {
        return GameStatus {
            flavor,
            path: String::new(),
            exists: false,
            valid: false,
            message: "Folder not configured.".into(),
            installed_version: None,
        };
    }

    let path_buf = PathBuf::from(path);
    match validate_game_dir(&path_buf, flavor) {
        Ok(canonical) => {
            // The installed version is read from the game folder itself
            // (pack .toc first, AuiUpdater marker as fallback): no version
            // found means no pack detected.
            let installed_version = read_installed_version(&canonical, flavor);
            let message = if installed_version.is_some() {
                "Valid WoW folder. atrocityUI pack detected."
            } else {
                "Valid WoW folder. No atrocityUI pack detected."
            };
            GameStatus {
                flavor,
                path: canonical.to_string_lossy().to_string(),
                exists: true,
                valid: true,
                message: message.into(),
                installed_version,
            }
        }
        Err(error) => GameStatus {
            flavor,
            path: path.to_string(),
            exists: path_buf.exists(),
            valid: false,
            message: error.to_string(),
            installed_version: None,
        },
    }
}

/// Copies existing user content (addons except atrocityUI, and fonts) from the
/// game folder into the staging folder, so that extracting the new pack on top
/// preserves the user's other addons instead of wiping them.
fn preserve_existing_content(game: &Path, staging: &Path) -> CoreResult<()> {
    // Preserve existing addons except atrocityUI (which the pack will replace)
    let addons_dir = game.join("Interface").join("AddOns");
    if addons_dir.is_dir() {
        let staging_addons = staging.join("Interface").join("AddOns");
        fs::create_dir_all(&staging_addons)?;
        for entry in fs::read_dir(&addons_dir)? {
            let entry = entry?;
            let name = entry.file_name();
            let name_str = name.to_string_lossy();
            // Skip atrocityUI — the new pack provides it
            if name_str.eq_ignore_ascii_case("atrocityui") {
                continue;
            }
            let source = entry.path();
            let destination = staging_addons.join(&name);
            assert_not_link(&source)?;
            copy_recursive(&source, &destination)?;
        }
    }

    // Preserve existing Interface files that are not in AddOns
    let interface_dir = game.join("Interface");
    if interface_dir.is_dir() {
        let staging_interface = staging.join("Interface");
        fs::create_dir_all(&staging_interface)?;
        for entry in fs::read_dir(&interface_dir)? {
            let entry = entry?;
            let name = entry.file_name();
            let name_str = name.to_string_lossy();
            // Skip AddOns (already handled above) and the version marker
            if name_str.eq_ignore_ascii_case("addons")
                || name_str.eq_ignore_ascii_case(VERSION_MARKER_FILE)
            {
                continue;
            }
            let source = entry.path();
            let destination = staging_interface.join(&name);
            assert_not_link(&source)?;
            copy_recursive(&source, &destination)?;
        }
    }

    // Preserve existing fonts
    let fonts_dir = game.join("Fonts");
    if fonts_dir.is_dir() {
        let staging_fonts = staging.join("Fonts");
        fs::create_dir_all(&staging_fonts)?;
        for entry in fs::read_dir(&fonts_dir)? {
            let entry = entry?;
            let source = entry.path();
            let destination = staging_fonts.join(entry.file_name());
            assert_not_link(&source)?;
            copy_recursive(&source, &destination)?;
        }
    }

    Ok(())
}

pub fn install_archive(
    archive_path: &Path,
    flavor: Flavor,
    game_dir: &Path,
    backup_root: &Path,
    requested_version: Option<String>,
) -> CoreResult<InstallResult> {
    install_archive_checked(
        archive_path,
        flavor,
        game_dir,
        backup_root,
        requested_version,
        None,
    )
}

pub fn install_archive_checked(
    archive_path: &Path,
    flavor: Flavor,
    game_dir: &Path,
    backup_root: &Path,
    requested_version: Option<String>,
    expected_sha256: Option<&str>,
) -> CoreResult<InstallResult> {
    verify_expected_hash(archive_path, expected_sha256)?;
    let game = validate_game_dir(game_dir, flavor)?;
    // The previous version is read from the game folder itself (version
    // marker), so backup metadata reflects what is really installed.
    let previous_version = read_installed_version(&game, flavor);
    let backup = prepare_backup_root(&game, backup_root)?;
    let mut archive = open_archive(archive_path)?;
    let layout = analyze_archive(&mut archive)?;
    ensure_installable(&layout)?;

    if let Some(marker_flavor) = layout.marker_flavor {
        if marker_flavor != flavor {
            return invalid(format!(
                "This pack is marked for {}, not for {}.",
                marker_flavor.display_name(),
                flavor.display_name()
            ));
        }
    }

    let version = requested_version
        .filter(|value| !value.trim().is_empty())
        .or_else(|| layout.version.clone());
    validate_version(version.as_deref())?;
    ensure_sufficient_space(&game, &backup, &layout)?;

    let backup_metadata = create_backup(&game, flavor, &backup, previous_version)?;
    let backup_id = backup_metadata.id.clone();
    let staging = create_unique_directory(&game, ".aui-updater-staging-")?;
    let transaction = create_unique_directory(&game, ".aui-updater-transaction-")?;
    let mut warnings = layout.warnings.clone();

    let operation = (|| -> CoreResult<()> {
        // Preserve existing addons (except atrocityUI) and fonts before
        // extracting the new pack, so user content is not lost.
        preserve_existing_content(&game, &staging)?;
        extract_allowed(archive_path, &layout, &staging)?;
        // The version marker is written into the staged Interface folder so
        // it is swapped in atomically with the pack and rolled back with it.
        if let Some(version) = version.as_deref() {
            write_installed_version_marker(&staging, flavor, version)?;
        }
        verify_expected_hash(archive_path, expected_sha256)?;
        write_journal(&transaction, "install", flavor, &REPLACED_FOLDERS, "ready")?;
        apply_folders(&game, &staging, &transaction, &REPLACED_FOLDERS)?;
        Ok(())
    })();

    if let Err(error) = operation {
        let _ = fs::remove_dir_all(&staging);
        return Err(CoreError::InvalidInput(format!(
            "{error}. Backup {backup_id} and the transaction folder {} are kept for diagnosis.",
            transaction.display()
        )));
    }

    if let Err(error) = fs::remove_dir_all(&staging) {
        warnings.push(format!(
            "The temporary folder could not be deleted: {error}"
        ));
    }
    if let Err(error) = fs::remove_dir_all(&transaction) {
        warnings.push(format!(
            "The old temporary folder could not be deleted: {error}"
        ));
    }

    Ok(InstallResult {
        flavor,
        backup_id,
        version,
        message: format!(
            "atrocityUI has been updated on {}. Your other addons and fonts were preserved. Launch WoW to finish with the atrocityUI installer.",
            flavor.display_name()
        ),
        warnings,
    })
}

pub fn list_backups(backup_root: &Path) -> CoreResult<Vec<BackupEntry>> {
    if !backup_root.exists() {
        return Ok(Vec::new());
    }
    let root = dunce::canonicalize(backup_root)?;
    let mut backups = Vec::new();

    for entry in fs::read_dir(&root)? {
        let entry = entry?;
        let path = entry.path();
        let Ok(metadata) = fs::symlink_metadata(&path) else {
            continue;
        };
        if !metadata.is_dir() || metadata.file_type().is_symlink() {
            continue;
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if metadata.file_attributes() & 0x400 != 0 {
                continue;
            }
        }
        let manifest_path = path.join("backup.json");
        if !manifest_path.is_file() {
            continue;
        }
        let Ok(bytes) = fs::read(&manifest_path) else {
            continue;
        };
        let Ok(metadata) = serde_json::from_slice::<BackupMetadata>(&bytes) else {
            continue;
        };
        if metadata.schema_version != 1
            || metadata.id != entry.file_name().to_string_lossy()
            || !path_is_direct_child(&root, &path)
        {
            continue;
        }
        // The size recorded in backup.json is authoritative: walking the
        // backup tree on every listing is slow for gigabyte-sized backups.
        backups.push(metadata.entry(&path));
    }

    backups.sort_by(|left, right| right.created_at.cmp(&left.created_at));
    Ok(backups)
}

pub fn restore_backup(
    backup_id: &str,
    backup_root: &Path,
    game_dir: &Path,
    flavor: Flavor,
) -> CoreResult<RestoreResult> {
    validate_backup_id(backup_id)?;
    let game = validate_game_dir(game_dir, flavor)?;
    let backup_root = prepare_backup_root(&game, backup_root)?;
    let backup_path = backup_root.join(backup_id);
    assert_not_link(&backup_path)?;
    let metadata = read_backup_metadata(&backup_path)?;
    if metadata.schema_version != 1 || metadata.id != backup_id || metadata.flavor != flavor {
        return invalid("The backup does not match the selected game.");
    }
    let original_game = canonicalize_with_missing(Path::new(&metadata.game_dir))?;
    if original_game != game {
        return invalid("This backup belongs to another WoW folder. Select the original folder.");
    }

    // Only the folders recorded as present in the backup are restored. A
    // folder that did not exist when the backup was taken may hold data
    // created afterwards (WTF settings, addons...): it must not be removed.
    let mut folders = Vec::new();
    let mut left_untouched = Vec::new();
    for folder in GAME_FOLDERS {
        let record = metadata.folders.get(folder).ok_or_else(|| {
            CoreError::InvalidInput(format!("The backup does not contain the {folder} folder."))
        })?;
        if record.present {
            folders.push(folder);
        } else {
            left_untouched.push(folder);
        }
    }
    if folders.is_empty() {
        return invalid("The backup does not contain any folder to restore.");
    }

    // A restore is itself reversible: we back up the current state first.
    let safety = create_backup(&game, flavor, &backup_root, None)?;
    let staging = create_unique_directory(&game, ".aui-updater-restore-staging-")?;
    let transaction = create_unique_directory(&game, ".aui-updater-restore-transaction-")?;

    let operation = (|| -> CoreResult<()> {
        let files = backup_path.join("files");
        for &folder in &folders {
            let source = files.join(folder);
            if !source.is_dir() {
                return invalid(format!(
                    "The backed-up folder {folder} is missing or invalid."
                ));
            }
            copy_recursive(&source, &staging.join(folder))?;
        }
        write_journal(&transaction, "restore", flavor, &folders, "ready")?;
        apply_folders(&game, &staging, &transaction, &folders)?;
        Ok(())
    })();

    if let Err(error) = operation {
        let _ = fs::remove_dir_all(&staging);
        return Err(CoreError::InvalidInput(format!(
            "{error}. Safety backup {} and the transaction folder {} are kept for diagnosis.",
            safety.id,
            transaction.display()
        )));
    }

    let _ = fs::remove_dir_all(&staging);
    let _ = fs::remove_dir_all(&transaction);
    let message = if left_untouched.is_empty() {
        format!(
            "Backup restored. The previous state was kept in safety backup {}.",
            safety.id
        )
    } else {
        format!(
            "Backup restored. The previous state was kept in safety backup {}. Folders absent from this backup were left untouched: {}.",
            safety.id,
            left_untouched.join(", ")
        )
    };
    Ok(RestoreResult {
        backup_id: backup_id.to_string(),
        message,
    })
}

pub fn prune_backups(backup_root: &Path, retain: usize, flavor: Flavor) -> CoreResult<()> {
    if retain == 0 {
        return invalid("Retention must keep at least one backup.");
    }
    let root = canonicalize_with_missing(backup_root)?;
    let backups = list_backups(&root)?
        .into_iter()
        .filter(|backup| backup.flavor == flavor)
        .collect::<Vec<_>>();
    for backup in backups.iter().skip(retain) {
        let path = PathBuf::from(&backup.path);
        if path_is_direct_child(&root, &path) {
            assert_not_link(&path)?;
            fs::remove_dir_all(path)?;
        }
    }
    Ok(())
}

fn verify_expected_hash(path: &Path, expected: Option<&str>) -> CoreResult<()> {
    let Some(expected) = expected.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(());
    };
    if expected.len() != 64
        || !expected
            .chars()
            .all(|character| character.is_ascii_hexdigit())
    {
        return invalid("The expected SHA-256 is invalid.");
    }
    let actual = sha256_file(path)?;
    if !actual.eq_ignore_ascii_case(expected) {
        return invalid(
            "The ZIP file has changed since its inspection or its SHA-256 does not match. Installation cancelled.",
        );
    }
    Ok(())
}

const SPACE_MARGIN_BYTES: u64 = 64 * 1024 * 1024;

fn ensure_sufficient_space(game: &Path, backup: &Path, layout: &ArchiveLayout) -> CoreResult<()> {
    let mut current_size = 0u64;
    for folder in GAME_FOLDERS {
        current_size = current_size.saturating_add(path_size(&game.join(folder))?);
    }
    let required = layout
        .total_uncompressed_size
        .saturating_add(current_size)
        .saturating_add(SPACE_MARGIN_BYTES);
    ensure_volume_space(game, required, "WoW")?;
    ensure_volume_space(backup, required, "backups")?;
    Ok(())
}

fn ensure_volume_space(path: &Path, required: u64, label: &str) -> CoreResult<()> {
    let available = fs2::available_space(path)?;
    if available < required {
        return invalid(format!(
            "Insufficient disk space on the {label} volume: {available} bytes available, {required} bytes estimated needed."
        ));
    }
    Ok(())
}

fn prepare_backup_root(game: &Path, backup_root: &Path) -> CoreResult<PathBuf> {
    if backup_root.as_os_str().is_empty() {
        return invalid("The backup folder is required.");
    }
    let candidate = canonicalize_with_missing(backup_root)?;
    ensure_separate(game, &candidate)?;
    fs::create_dir_all(&candidate)?;
    let canonical = dunce::canonicalize(&candidate)?;
    ensure_separate(game, &canonical)?;
    Ok(canonical)
}

fn create_backup(
    game: &Path,
    flavor: Flavor,
    backup_root: &Path,
    version: Option<String>,
) -> CoreResult<BackupMetadata> {
    let backup_path = create_unique_directory(backup_root, &format!("{}-", flavor.as_str()))?;
    let id = backup_path
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default();
    let result = (|| -> CoreResult<BackupMetadata> {
        let files = backup_path.join("files");
        fs::create_dir_all(&files)?;
        let mut folders = BTreeMap::new();
        for folder in GAME_FOLDERS {
            let record = copy_recursive(&game.join(folder), &files.join(folder))?;
            folders.insert(folder.to_string(), record);
        }
        let metadata = BackupMetadata {
            schema_version: 1,
            id: id.clone(),
            flavor,
            created_at: chrono::Utc::now().to_rfc3339(),
            game_dir: game.to_string_lossy().to_string(),
            version,
            folders,
        };
        let bytes = serde_json::to_vec_pretty(&metadata)?;
        fs::write(backup_path.join("backup.json"), bytes)?;
        Ok(metadata)
    })();

    if result.is_err() {
        let _ = fs::remove_dir_all(&backup_path);
    }
    result
}

fn read_backup_metadata(path: &Path) -> CoreResult<BackupMetadata> {
    let manifest = path.join("backup.json");
    if !manifest.is_file() {
        return invalid("The backup.json manifest is missing from this backup.");
    }
    let bytes = fs::read(manifest)?;
    Ok(serde_json::from_slice(&bytes)?)
}

fn apply_folders(
    game: &Path,
    staging: &Path,
    transaction: &Path,
    folders: &[&str],
) -> CoreResult<()> {
    // Only folders whose rename actually succeeded are rolled back.
    let mut touched = Vec::new();
    let result = (|| -> CoreResult<()> {
        for &folder in folders {
            let target = game.join(folder);
            let old = transaction.join(format!("old-{folder}"));
            let staged = staging.join(folder);
            let target_metadata = match fs::symlink_metadata(&target) {
                Ok(metadata) => Some(metadata),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
                Err(error) => return Err(error.into()),
            };

            if let Some(metadata) = target_metadata {
                assert_not_link(&target)?;
                if !metadata.is_dir() {
                    return invalid(format!("{} is not a folder.", target.display()));
                }
                fs::rename(&target, &old)?;
                touched.push(folder);
            }

            if staged.exists() {
                fs::rename(&staged, &target)?;
                if !touched.contains(&folder) {
                    touched.push(folder);
                }
            }
        }
        Ok(())
    })();

    if let Err(error) = result {
        return match rollback_folders(game, transaction, &touched) {
            Ok(()) => Err(error),
            Err(rollback_error) => Err(CoreError::InvalidInput(format!(
                "{error}; the rollback also failed: {rollback_error}"
            ))),
        };
    }
    Ok(())
}

fn rollback_folders(game: &Path, transaction: &Path, folders: &[&str]) -> CoreResult<()> {
    let mut errors = Vec::new();
    for &folder in folders.iter().rev() {
        let target = game.join(folder);
        let old = transaction.join(format!("old-{folder}"));
        let old_exists = old.exists();
        if target.exists() {
            if let Err(error) = remove_path(&target) {
                errors.push(format!("could not remove {}: {error}", target.display()));
                continue;
            }
        }
        if old_exists {
            if let Err(error) = fs::rename(&old, &target) {
                errors.push(format!("could not restore {}: {error}", old.display()));
            }
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        invalid(errors.join(" ; "))
    }
}

fn write_journal(
    transaction: &Path,
    operation: &str,
    flavor: Flavor,
    folders: &[&str],
    phase: &str,
) -> CoreResult<()> {
    let journal = TransactionJournal {
        operation: operation.to_string(),
        flavor,
        folders: folders.iter().map(|folder| folder.to_string()).collect(),
        phase: phase.to_string(),
    };
    fs::write(
        transaction.join("transaction.json"),
        serde_json::to_vec_pretty(&journal)?,
    )?;
    Ok(())
}

/// Prefix of every temporary folder AuiUpdater creates inside the game
/// folder (staging and transaction folders, for installs and restores).
const TEMP_FOLDER_PREFIX: &str = ".aui-updater-";

/// Returns the temporary folders left directly inside the game folder by an
/// operation interrupted by a crash or a power loss. Detection only: nothing
/// here deletes or rolls back anything — the caller decides what to tell the
/// user, and the backups remain the recovery path.
pub fn find_leftover_temp_dirs(game_dir: &Path) -> Vec<PathBuf> {
    let mut leftovers = Vec::new();
    let Ok(entries) = fs::read_dir(game_dir) else {
        return leftovers;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        if name.to_string_lossy().starts_with(TEMP_FOLDER_PREFIX) {
            leftovers.push(entry.path());
        }
    }
    leftovers.sort();
    leftovers
}

fn create_unique_directory(parent: &Path, prefix: &str) -> CoreResult<PathBuf> {
    fs::create_dir_all(parent)?;
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    for _ in 0..1000 {
        let counter = DIRECTORY_COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = parent.join(format!(
            "{prefix}{timestamp}-{}-{counter}",
            std::process::id()
        ));
        match fs::create_dir(&path) {
            Ok(()) => return Ok(path),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error.into()),
        }
    }
    invalid("Unable to create a unique temporary folder.")
}

fn validate_version(version: Option<&str>) -> CoreResult<()> {
    if let Some(version) = version {
        let version = version.trim();
        if version.is_empty()
            || version.len() > 128
            || version.chars().any(|character| character.is_control())
        {
            return invalid("The specified version is invalid.");
        }
    }
    Ok(())
}

fn validate_backup_id(id: &str) -> CoreResult<()> {
    if id.is_empty()
        || id.len() > 160
        || id.contains('/')
        || id.contains('\\')
        || id.contains("..")
        || !id
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || "-_.".contains(character))
    {
        return invalid("Invalid backup ID.");
    }
    Ok(())
}

fn path_is_direct_child(root: &Path, path: &Path) -> bool {
    path.parent() == Some(root) && path.file_name().is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use std::io::Write;
    use tempfile::tempdir;
    use zip::write::SimpleFileOptions;

    fn fixture() -> (tempfile::TempDir, PathBuf, PathBuf) {
        let temp = tempdir().unwrap();
        let game = temp.path().join("_retail_");
        fs::create_dir_all(game.join("Interface/AddOns/Old")).unwrap();
        fs::create_dir_all(game.join("Fonts")).unwrap();
        fs::create_dir_all(game.join("WTF/Account")).unwrap();
        fs::write(game.join("Interface/AddOns/Old/old.lua"), b"old").unwrap();
        fs::write(game.join("Fonts/old.ttf"), b"old-font").unwrap();
        fs::write(game.join("WTF/Account/settings.lua"), b"settings").unwrap();
        let backups = temp.path().join("backups");
        (temp, game, backups)
    }

    fn pack(path: &Path, marker: Option<&str>) {
        let file = File::create(path).unwrap();
        let mut writer = zip::ZipWriter::new(file);
        let options = SimpleFileOptions::default();
        writer
            .start_file("Interface/AddOns/New/new.lua", options)
            .unwrap();
        writer.write_all(b"new").unwrap();
        writer.start_file("Fonts/new.ttf", options).unwrap();
        writer.write_all(b"new-font").unwrap();
        if let Some(marker) = marker {
            writer
                .start_file("aui-updater-version.json", options)
                .unwrap();
            writer.write_all(marker.as_bytes()).unwrap();
        }
        writer.finish().unwrap();
    }

    #[test]
    fn install_preserves_existing_addons_and_fonts() {
        let (_temp, game, backups) = fixture();
        let archive = game.parent().unwrap().join("pack.zip");
        pack(&archive, Some(r#"{"version":"2.0.0","flavor":"retail"}"#));
        let result = install_archive(&archive, Flavor::Retail, &game, &backups, None).unwrap();
        assert_eq!(result.version.as_deref(), Some("2.0.0"));
        // New pack files are installed
        assert!(game.join("Interface/AddOns/New/new.lua").is_file());
        assert!(game.join("Fonts/new.ttf").is_file());
        // Existing addons are PRESERVED (not deleted)
        assert!(game.join("Interface/AddOns/Old/old.lua").is_file());
        assert!(game.join("Fonts/old.ttf").is_file());
        // WTF is preserved
        assert_eq!(
            fs::read(game.join("WTF/Account/settings.lua")).unwrap(),
            b"settings"
        );
        assert_eq!(list_backups(&backups).unwrap().len(), 1);

        // The version marker is written into the game folder and read back.
        assert_eq!(
            read_installed_version(&game, Flavor::Retail).as_deref(),
            Some("2.0.0")
        );
        let status = game_status(&game.to_string_lossy(), Flavor::Retail);
        assert_eq!(status.installed_version.as_deref(), Some("2.0.0"));
        assert!(status.message.contains("pack detected"));
    }

    #[test]
    fn install_overwrites_atrocityui_addon_but_keeps_others() {
        let temp = tempdir().unwrap();
        let game = temp.path().join("_retail_");
        let backups = temp.path().join("backups");
        // Existing atrocityUI (old version)
        fs::create_dir_all(game.join("Interface/AddOns/atrocityUI")).unwrap();
        fs::write(game.join("Interface/AddOns/atrocityUI/old.lua"), b"old-aui").unwrap();
        // Another addon that must survive
        fs::create_dir_all(game.join("Interface/AddOns/MyAddon")).unwrap();
        fs::write(game.join("Interface/AddOns/MyAddon/my.lua"), b"my-addon").unwrap();
        fs::create_dir_all(game.join("Fonts")).unwrap();
        fs::write(game.join("Fonts/old.ttf"), b"old-font").unwrap();

        // New pack contains atrocityUI + a font
        let archive = temp.path().join("pack.zip");
        let file = File::create(&archive).unwrap();
        let mut writer = zip::ZipWriter::new(file);
        let options = SimpleFileOptions::default();
        writer
            .start_file("Interface/AddOns/atrocityUI/new.lua", options)
            .unwrap();
        writer.write_all(b"new-aui").unwrap();
        writer.start_file("Fonts/new.ttf", options).unwrap();
        writer.write_all(b"new-font").unwrap();
        writer.finish().unwrap();

        install_archive(
            &archive,
            Flavor::Retail,
            &game,
            &backups,
            Some("2.0".into()),
        )
        .unwrap();

        // atrocityUI is updated (old file gone, new file present)
        assert!(!game.join("Interface/AddOns/atrocityUI/old.lua").exists());
        assert!(game.join("Interface/AddOns/atrocityUI/new.lua").is_file());
        // Other addon is preserved
        assert!(game.join("Interface/AddOns/MyAddon/my.lua").is_file());
        // Old font is preserved, new font is added
        assert!(game.join("Fonts/old.ttf").is_file());
        assert!(game.join("Fonts/new.ttf").is_file());
    }

    #[test]
    fn game_status_reads_the_version_from_the_folder_marker() {
        let (_temp, game, _backups) = fixture();
        // No marker: the folder is valid but no pack is detected.
        let status = game_status(&game.to_string_lossy(), Flavor::Retail);
        assert!(status.valid);
        assert_eq!(status.installed_version, None);
        assert!(status.message.contains("No atrocityUI pack detected"));

        fs::write(
            game.join("Interface").join(VERSION_MARKER_FILE),
            r#"{"version":"1.4.2","flavor":"retail"}"#,
        )
        .unwrap();
        let status = game_status(&game.to_string_lossy(), Flavor::Retail);
        assert_eq!(status.installed_version.as_deref(), Some("1.4.2"));

        // A marker tagged for another flavor is ignored.
        assert_eq!(read_installed_version(&game, Flavor::Forever), None);

        // An invalid marker is ignored as well.
        fs::write(
            game.join("Interface").join(VERSION_MARKER_FILE),
            b"not json",
        )
        .unwrap();
        assert_eq!(read_installed_version(&game, Flavor::Retail), None);
    }

    #[test]
    fn game_status_reads_the_pack_version_from_the_toc_file() {
        let (_temp, game, _backups) = fixture();
        let addon = game.join("Interface/AddOns/atrocityUI");
        fs::create_dir_all(&addon).unwrap();
        fs::write(
            addon.join("atrocityUI.toc"),
            "## Interface: 120100\r\n## Author: atrocity\r\n## Version: 31\r\n## Title: atrocityUI\r\n",
        )
        .unwrap();
        // The pack's own .toc version wins over the AuiUpdater marker.
        fs::write(
            game.join("Interface").join(VERSION_MARKER_FILE),
            r#"{"version":"999","flavor":"retail"}"#,
        )
        .unwrap();
        assert_eq!(
            read_installed_version(&game, Flavor::Retail).as_deref(),
            Some("31")
        );
        let status = game_status(&game.to_string_lossy(), Flavor::Retail);
        assert_eq!(status.installed_version.as_deref(), Some("31"));

        // Without the .toc, the AuiUpdater marker remains the fallback.
        fs::remove_file(addon.join("atrocityUI.toc")).unwrap();
        assert_eq!(
            read_installed_version(&game, Flavor::Retail).as_deref(),
            Some("999")
        );

        // Neither .toc nor marker: no pack detected.
        fs::remove_file(game.join("Interface").join(VERSION_MARKER_FILE)).unwrap();
        assert_eq!(read_installed_version(&game, Flavor::Retail), None);
        let status = game_status(&game.to_string_lossy(), Flavor::Retail);
        assert_eq!(status.installed_version, None);
        assert!(status.message.contains("No atrocityUI pack detected"));
    }

    #[test]
    fn wrong_flavor_marker_is_rejected_without_touching_files() {
        let (_temp, game, backups) = fixture();
        let archive = game.parent().unwrap().join("pack.zip");
        pack(&archive, Some(r#"{"version":"2.0.0","flavor":"forever"}"#));
        assert!(install_archive(&archive, Flavor::Retail, &game, &backups, None).is_err());
        assert!(game.join("Interface/AddOns/Old/old.lua").is_file());
        assert!(!backups.exists() || list_backups(&backups).unwrap().is_empty());
    }

    #[test]
    fn restore_brings_back_old_files_and_keeps_safety_backup() {
        let (_temp, game, backups) = fixture();
        let archive = game.parent().unwrap().join("pack.zip");
        pack(&archive, None);
        install_archive(&archive, Flavor::Retail, &game, &backups, Some("2".into())).unwrap();
        // The installed version comes from the folder marker.
        assert_eq!(
            read_installed_version(&game, Flavor::Retail).as_deref(),
            Some("2")
        );
        let backup = list_backups(&backups).unwrap().remove(0);
        let restored = restore_backup(&backup.id, &backups, &game, Flavor::Retail).unwrap();
        assert!(restored.message.contains("safety backup"));
        assert!(game.join("Interface/AddOns/Old/old.lua").is_file());
        assert!(!game.join("Interface/AddOns/New/new.lua").exists());
        assert!(list_backups(&backups).unwrap().len() >= 2);
        // The restored Interface folder predates the marker: no pack detected.
        assert_eq!(read_installed_version(&game, Flavor::Retail), None);
    }

    #[test]
    fn restore_leaves_folders_absent_from_the_backup_untouched() {
        let temp = tempdir().unwrap();
        let game = temp.path().join("_retail_");
        let backups = temp.path().join("backups");
        fs::create_dir_all(game.join("Interface/AddOns/Old")).unwrap();
        fs::create_dir_all(game.join("Fonts")).unwrap();
        fs::write(game.join("Interface/AddOns/Old/old.lua"), b"old").unwrap();
        fs::write(game.join("Fonts/old.ttf"), b"old-font").unwrap();

        // The backup is taken while the game has no WTF folder yet.
        let backup = create_backup(&game, Flavor::Retail, &backups, None).unwrap();
        assert!(!backup.folders["WTF"].present);

        // The game later gains a WTF folder that the backup cannot describe.
        fs::create_dir_all(game.join("WTF/Account")).unwrap();
        fs::write(game.join("WTF/Account/SavedVariables.lua"), b"keep-me").unwrap();

        let restored = restore_backup(&backup.id, &backups, &game, Flavor::Retail).unwrap();
        assert_eq!(
            fs::read(game.join("WTF/Account/SavedVariables.lua")).unwrap(),
            b"keep-me"
        );
        assert!(game.join("Interface/AddOns/Old/old.lua").is_file());
        assert!(restored.message.contains("left untouched"));
        assert!(restored.message.contains("WTF"));
    }

    #[test]
    fn restore_refuses_a_backup_without_any_folder() {
        let temp = tempdir().unwrap();
        let game = temp.path().join("_retail_");
        let backups = temp.path().join("backups");
        fs::create_dir_all(&game).unwrap();
        fs::write(game.join(".flavor.info"), b"info").unwrap();

        let backup = create_backup(&game, Flavor::Retail, &backups, None).unwrap();
        assert!(backup.folders.values().all(|record| !record.present));
        assert!(restore_backup(&backup.id, &backups, &game, Flavor::Retail).is_err());
        // The refusal happens before any safety backup or temporary folder.
        assert_eq!(list_backups(&backups).unwrap().len(), 1);
        assert_eq!(fs::read_dir(&game).unwrap().count(), 1);
    }

    #[test]
    fn backup_size_is_read_from_the_manifest_without_rescanning() {
        let (_temp, game, backups) = fixture();
        let metadata = create_backup(&game, Flavor::Retail, &backups, None).unwrap();
        let expected: u64 = metadata
            .folders
            .values()
            .map(|folder| folder.size_bytes)
            .sum();
        assert!(expected > 0);
        let listed = list_backups(&backups).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].size_bytes, expected);

        // The reported size no longer depends on the files still on disk.
        fs::remove_file(
            backups
                .join(&listed[0].id)
                .join("files/Interface/AddOns/Old/old.lua"),
        )
        .unwrap();
        assert_eq!(list_backups(&backups).unwrap()[0].size_bytes, expected);
    }

    #[test]
    fn failed_second_folder_restores_only_the_touched_folder() {
        let temp = tempdir().unwrap();
        let game = temp.path().join("_retail_");
        let staging = temp.path().join("staging");
        let transaction = temp.path().join("transaction");
        fs::create_dir_all(game.join("Interface/AddOns/Old")).unwrap();
        fs::create_dir_all(staging.join("Interface/AddOns/New")).unwrap();
        fs::create_dir_all(&transaction).unwrap();
        fs::write(game.join("Interface/AddOns/Old/old.lua"), b"old").unwrap();
        fs::write(staging.join("Interface/AddOns/New/new.lua"), b"new").unwrap();
        fs::write(game.join("Fonts"), b"do-not-touch").unwrap();

        assert!(apply_folders(&game, &staging, &transaction, &["Interface", "Fonts"]).is_err());
        assert!(game.join("Interface/AddOns/Old/old.lua").is_file());
        assert!(!game.join("Interface/AddOns/New/new.lua").exists());
        assert_eq!(fs::read(game.join("Fonts")).unwrap(), b"do-not-touch");

        // An error occurring before apply_folders must not delete anything.
        rollback_folders(&game, &transaction, &[]).unwrap();
        assert!(game.join("Interface/AddOns/Old/old.lua").is_file());
    }

    #[test]
    fn changed_archive_hash_is_rejected_before_backup() {
        let (_temp, game, backups) = fixture();
        let archive = game.parent().unwrap().join("pack.zip");
        pack(&archive, None);
        let wrong_hash = "0".repeat(64);
        assert!(install_archive_checked(
            &archive,
            Flavor::Retail,
            &game,
            &backups,
            None,
            Some(wrong_hash.as_str()),
        )
        .is_err());
        assert!(game.join("Interface/AddOns/Old/old.lua").is_file());
        assert!(!backups.exists() || list_backups(&backups).unwrap().is_empty());

        let actual_hash = sha256_file(&archive).unwrap();
        install_archive_checked(
            &archive,
            Flavor::Retail,
            &game,
            &backups,
            None,
            Some(actual_hash.as_str()),
        )
        .unwrap();
        assert!(game.join("Interface/AddOns/New/new.lua").is_file());
    }

    #[test]
    fn insufficient_space_is_rejected() {
        let temp = tempdir().unwrap();
        assert!(ensure_volume_space(temp.path(), u64::MAX, "test").is_err());
    }

    #[test]
    fn retention_is_independent_for_each_flavor() {
        let (temp, retail, backups) = fixture();
        let forever = temp.path().join("_forever_");
        fs::create_dir_all(forever.join("Interface")).unwrap();
        fs::create_dir_all(forever.join("Fonts")).unwrap();
        fs::create_dir_all(forever.join("WTF")).unwrap();
        fs::write(forever.join("Interface/forever.lua"), b"forever").unwrap();

        for _ in 0..2 {
            create_backup(&retail, Flavor::Retail, &backups, None).unwrap();
            create_backup(&forever, Flavor::Forever, &backups, None).unwrap();
        }
        prune_backups(&backups, 1, Flavor::Retail).unwrap();
        let remaining = list_backups(&backups).unwrap();
        assert_eq!(
            remaining
                .iter()
                .filter(|backup| backup.flavor == Flavor::Retail)
                .count(),
            1
        );
        assert_eq!(
            remaining
                .iter()
                .filter(|backup| backup.flavor == Flavor::Forever)
                .count(),
            2
        );

        prune_backups(&backups, 1, Flavor::Forever).unwrap();
        let remaining = list_backups(&backups).unwrap();
        assert_eq!(
            remaining
                .iter()
                .filter(|backup| backup.flavor == Flavor::Retail)
                .count(),
            1
        );
        assert_eq!(
            remaining
                .iter()
                .filter(|backup| backup.flavor == Flavor::Forever)
                .count(),
            1
        );
    }

    #[test]
    fn backup_id_cannot_escape_backup_root() {
        assert!(validate_backup_id("../outside").is_err());
        assert!(validate_backup_id("..").is_err());
        assert!(validate_backup_id("retail-123").is_ok());
    }

    #[test]
    fn leftover_temp_dirs_are_detected_without_touching_real_folders() {
        let temp = tempdir().unwrap();
        let game = temp.path().join("_retail_");
        fs::create_dir_all(game.join("Interface")).unwrap();
        fs::create_dir_all(game.join("WTF")).unwrap();
        fs::create_dir_all(game.join(".aui-updater-transaction-123-1-0")).unwrap();
        fs::create_dir_all(game.join(".aui-updater-staging-123-1-1")).unwrap();
        fs::create_dir_all(game.join(".aui-updater-restore-transaction-456-2-0")).unwrap();
        // The version marker lives in Interface and must not be reported.
        fs::write(
            game.join("Interface").join(VERSION_MARKER_FILE),
            r#"{"version":"1.0"}"#,
        )
        .unwrap();

        let leftovers = find_leftover_temp_dirs(&game);
        let names = leftovers
            .iter()
            .map(|path| path.file_name().unwrap().to_string_lossy().to_string())
            .collect::<Vec<_>>();
        assert_eq!(
            names,
            vec![
                ".aui-updater-restore-transaction-456-2-0",
                ".aui-updater-staging-123-1-1",
                ".aui-updater-transaction-123-1-0",
            ]
        );
        // Detection never deletes anything.
        assert!(game.join(".aui-updater-transaction-123-1-0").is_dir());
        assert!(game.join("Interface").is_dir());

        // A missing folder simply yields no leftover.
        assert!(find_leftover_temp_dirs(&temp.path().join("nope")).is_empty());
    }
}
