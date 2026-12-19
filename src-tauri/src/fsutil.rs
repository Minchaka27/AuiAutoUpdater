use crate::error::{invalid, CoreError, CoreResult};
use crate::model::{Flavor, FolderRecord};
use std::ffi::OsString;
use std::fs::{self, Metadata};
use std::path::{Path, PathBuf};

#[cfg(windows)]
use std::os::windows::fs::MetadataExt;

pub(crate) const GAME_FOLDERS: [&str; 3] = ["Interface", "Fonts", "WTF"];
pub(crate) const REPLACED_FOLDERS: [&str; 2] = ["Interface", "Fonts"];

pub(crate) fn absolute_path(path: &Path) -> CoreResult<PathBuf> {
    if path.is_absolute() {
        Ok(path.to_path_buf())
    } else {
        Ok(std::env::current_dir()?.join(path))
    }
}

pub(crate) fn canonicalize_with_missing(path: &Path) -> CoreResult<PathBuf> {
    let absolute = absolute_path(path)?;
    let mut ancestor = absolute.as_path();
    let mut suffix: Vec<OsString> = Vec::new();

    loop {
        match dunce::canonicalize(ancestor) {
            Ok(mut resolved) => {
                for component in suffix.iter().rev() {
                    resolved.push(component);
                }
                return Ok(resolved);
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                let name = ancestor.file_name().ok_or_else(|| {
                    CoreError::InvalidInput(format!(
                        "Unable to resolve path {}",
                        absolute.display()
                    ))
                })?;
                suffix.push(name.to_os_string());
                ancestor = ancestor.parent().ok_or_else(|| {
                    CoreError::InvalidInput(format!(
                        "Unable to resolve path {}",
                        absolute.display()
                    ))
                })?;
            }
            Err(error) => return Err(error.into()),
        }
    }
}

pub(crate) fn assert_not_link(path: &Path) -> CoreResult<()> {
    let metadata = fs::symlink_metadata(path)?;
    assert_metadata_not_link(path, &metadata)
}

fn assert_metadata_not_link(path: &Path, metadata: &Metadata) -> CoreResult<()> {
    if metadata.file_type().is_symlink() {
        return invalid(format!(
            "Symbolic links are not accepted: {}",
            path.display()
        ));
    }

    #[cfg(windows)]
    {
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return invalid(format!(
                "Windows reparse points are not accepted: {}",
                path.display()
            ));
        }
    }
    Ok(())
}

pub(crate) fn validate_game_dir(path: &Path, flavor: Flavor) -> CoreResult<PathBuf> {
    let canonical = canonicalize_with_missing(path)?;
    if !canonical.is_dir() {
        return invalid(format!(
            "The folder {} does not exist or is not a folder.",
            canonical.display()
        ));
    }
    if canonical.parent().is_none() {
        return invalid("A drive root cannot be used as the WoW folder.");
    }

    let actual_name = canonical
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default();
    if !actual_name.eq_ignore_ascii_case(flavor.folder_name()) {
        return invalid(format!(
            "For {}, select the {} folder (received path: {}).",
            flavor.display_name(),
            flavor.folder_name(),
            canonical.display()
        ));
    }

    let has_wow_marker = ["Interface", "WTF", ".flavor.info"]
        .iter()
        .any(|name| canonical.join(name).exists());
    if !has_wow_marker {
        return invalid(format!(
            "The folder {} does not look like a WoW installation: Interface, WTF or .flavor.info is expected.",
            canonical.display()
        ));
    }

    for folder in GAME_FOLDERS {
        let candidate = canonical.join(folder);
        if candidate.exists() {
            assert_not_link(&candidate)?;
        }
    }
    Ok(canonical)
}

pub(crate) fn ensure_separate(game_dir: &Path, backup_root: &Path) -> CoreResult<()> {
    if game_dir.starts_with(backup_root) || backup_root.starts_with(game_dir) {
        return invalid(
            "The backup folder must be outside the WoW folder and must not contain it.",
        );
    }
    Ok(())
}

pub(crate) fn copy_recursive(source: &Path, destination: &Path) -> CoreResult<FolderRecord> {
    if !source.exists() {
        return Ok(FolderRecord {
            present: false,
            file_count: 0,
            size_bytes: 0,
        });
    }
    assert_not_link(source)?;
    let (file_count, size_bytes) = copy_path(source, destination)?;
    Ok(FolderRecord {
        present: true,
        file_count,
        size_bytes,
    })
}

fn copy_path(source: &Path, destination: &Path) -> CoreResult<(usize, u64)> {
    let metadata = fs::symlink_metadata(source)?;
    assert_metadata_not_link(source, &metadata)?;

    if metadata.is_dir() {
        fs::create_dir_all(destination)?;
        let mut files = 0usize;
        let mut bytes = 0u64;
        for entry in fs::read_dir(source)? {
            let entry = entry?;
            let source_child = entry.path();
            let destination_child = destination.join(entry.file_name());
            let (child_files, child_bytes) = copy_path(&source_child, &destination_child)?;
            files += child_files;
            bytes = bytes.saturating_add(child_bytes);
        }
        Ok((files, bytes))
    } else if metadata.is_file() {
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(source, destination)?;
        Ok((1, metadata.len()))
    } else {
        invalid(format!(
            "Unsupported file type: {}",
            source.display()
        ))
    }
}

pub(crate) fn path_size(path: &Path) -> CoreResult<u64> {
    if !path.exists() {
        return Ok(0);
    }
    let metadata = fs::symlink_metadata(path)?;
    assert_metadata_not_link(path, &metadata)?;
    if metadata.is_file() {
        return Ok(metadata.len());
    }
    if !metadata.is_dir() {
        return Ok(0);
    }
    let mut total = 0u64;
    for entry in fs::read_dir(path)? {
        total = total.saturating_add(path_size(&entry?.path())?);
    }
    Ok(total)
}

pub(crate) fn remove_path(path: &Path) -> CoreResult<()> {
    if !path.exists() && fs::symlink_metadata(path).is_err() {
        return Ok(());
    }
    let metadata = fs::symlink_metadata(path)?;
    if metadata.is_dir() && !metadata.file_type().is_symlink() {
        fs::remove_dir_all(path)?;
    } else {
        fs::remove_file(path)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn game_folder_must_match_flavor() {
        let temp = tempdir().unwrap();
        let retail = temp.path().join("_retail_");
        fs::create_dir_all(retail.join("Interface")).unwrap();
        assert!(validate_game_dir(&retail, Flavor::Retail).is_ok());
        assert!(validate_game_dir(&retail, Flavor::Forever).is_err());
    }

    #[test]
    fn backup_cannot_overlap_game() {
        let temp = tempdir().unwrap();
        let game = temp.path().join("_retail_");
        fs::create_dir_all(game.join("Interface")).unwrap();
        assert!(ensure_separate(&game, &game.join("backups")).is_err());
        assert!(ensure_separate(&game, &temp.path().join("backups")).is_ok());
    }
}
