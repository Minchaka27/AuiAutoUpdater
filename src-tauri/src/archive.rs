use crate::error::{invalid, CoreError, CoreResult};
use crate::model::{ArchiveInspection, Flavor};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};
use zip::ZipArchive;

pub(crate) const MAX_ARCHIVE_ENTRIES: usize = 100_000;
pub(crate) const MAX_TOTAL_UNCOMPRESSED_SIZE: u64 = 4 * 1024 * 1024 * 1024;
pub(crate) const MAX_FILE_SIZE: u64 = 512 * 1024 * 1024;
const MAX_MARKER_SIZE: u64 = 64 * 1024;
const MAX_WARNINGS: usize = 20;

#[derive(Debug, Clone)]
pub(crate) struct ArchiveEntry {
    pub index: usize,
    pub source_path: String,
    pub output_path: Option<PathBuf>,
    pub is_dir: bool,
    pub size: u64,
}

#[derive(Debug, Clone)]
pub(crate) struct ArchiveLayout {
    pub entries: Vec<ArchiveEntry>,
    pub warnings: Vec<String>,
    pub version: Option<String>,
    pub marker_flavor: Option<Flavor>,
    pub has_interface: bool,
    pub has_fonts: bool,
    pub interface_files: usize,
    pub fonts_files: usize,
    pub file_count: usize,
    pub total_uncompressed_size: u64,
}

#[derive(Debug, Deserialize)]
struct VersionMarker {
    version: String,
    flavor: Option<Flavor>,
}

pub fn inspect_archive(path: &Path) -> CoreResult<ArchiveInspection> {
    let mut archive = open_archive(path)?;
    let layout = analyze_archive(&mut archive)?;
    let metadata = fs::metadata(path)?;
    let sha256 = sha256_file(path)?;

    Ok(ArchiveInspection {
        file_name: path
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| "archive.zip".into()),
        size_bytes: metadata.len(),
        sha256,
        has_interface: layout.has_interface,
        has_fonts: layout.has_fonts,
        version: layout.version,
        warnings: layout.warnings,
        file_count: layout.file_count,
    })
}

pub(crate) fn open_archive(path: &Path) -> CoreResult<ZipArchive<File>> {
    if !path.is_file() {
        return invalid("The selected ZIP file does not exist or is not a file.");
    }
    let file = File::open(path)?;
    Ok(ZipArchive::new(file)?)
}

pub(crate) fn analyze_archive(archive: &mut ZipArchive<File>) -> CoreResult<ArchiveLayout> {
    let entry_count = archive.len();
    if entry_count == 0 {
        return invalid("The ZIP archive is empty.");
    }
    if entry_count > MAX_ARCHIVE_ENTRIES {
        return invalid(format!(
            "The archive contains too many entries ({entry_count}; maximum {MAX_ARCHIVE_ENTRIES})."
        ));
    }

    let mut entries = Vec::with_capacity(entry_count);
    let mut total_size = 0u64;

    for index in 0..entry_count {
        let entry = archive.by_index(index)?;
        // zip 9 decodes the entry name lazily: it can fail on invalid
        // encodings, which we treat as a refused archive.
        let raw_name = entry.name()?.to_string();
        let normalized = normalize_zip_path(&raw_name)?;
        let is_dir = entry.is_dir() || raw_name.ends_with('/');
        let size = entry.size();

        if entry.is_symlink() {
            return invalid(format!(
                "Symbolic links are not allowed in an archive: {raw_name}"
            ));
        }
        if !is_dir {
            if size > MAX_FILE_SIZE {
                return invalid(format!(
                    "The file {raw_name} exceeds the maximum allowed size."
                ));
            }
            total_size = total_size
                .checked_add(size)
                .ok_or_else(|| CoreError::InvalidInput("The archive size is invalid.".into()))?;
            if total_size > MAX_TOTAL_UNCOMPRESSED_SIZE {
                return invalid("The decompressed archive exceeds the 4 GB safety limit.");
            }
        }

        entries.push(ArchiveEntry {
            index,
            source_path: normalized,
            output_path: None,
            is_dir,
            size,
        });
    }

    let prefix = detect_prefix(&entries)?;
    let mut warnings = Vec::new();
    let mut output_names = BTreeSet::new();
    let mut has_interface = false;
    let mut has_fonts = false;
    let mut interface_files = 0usize;
    let mut fonts_files = 0usize;
    let mut file_count = 0usize;

    for entry in &mut entries {
        let output = output_relative_path(&entry.source_path, &prefix);
        if let Some(output) = output {
            let folder = output
                .components()
                .next()
                .map(|component| component.as_os_str().to_string_lossy().to_string())
                .unwrap_or_default();
            let key = output.to_string_lossy().replace('\\', "/").to_lowercase();
            if !output_names.insert(key) {
                return invalid(format!(
                    "Two archive entries target the same Windows file: {}",
                    entry.source_path
                ));
            }
            match folder.as_str() {
                "Interface" => {
                    has_interface = true;
                    if !entry.is_dir {
                        interface_files += 1;
                        file_count += 1;
                    }
                }
                "Fonts" => {
                    has_fonts = true;
                    if !entry.is_dir {
                        fonts_files += 1;
                        file_count += 1;
                    }
                }
                _ => {}
            }
            entry.output_path = Some(output);
        } else if !entry.is_dir && warnings.len() < MAX_WARNINGS {
            warnings.push(format!(
                "Entry skipped because it is outside Interface and Fonts: {}",
                entry.source_path
            ));
        }
    }

    if !has_interface && !has_fonts {
        return invalid(
            "The archive contains neither an Interface folder nor a Fonts folder at its root (or inside a single parent folder).",
        );
    }

    let (version, marker_flavor) = read_version_marker(archive, &entries, &prefix)?;

    Ok(ArchiveLayout {
        entries,
        warnings,
        version,
        marker_flavor,
        has_interface,
        has_fonts,
        interface_files,
        fonts_files,
        file_count,
        total_uncompressed_size: total_size,
    })
}

pub(crate) fn ensure_installable(layout: &ArchiveLayout) -> CoreResult<()> {
    if !layout.has_interface || layout.interface_files == 0 {
        return invalid("The archive must contain at least one file in Interface/.");
    }
    if !layout.has_fonts || layout.fonts_files == 0 {
        return invalid("The archive must contain at least one file in Fonts/.");
    }
    Ok(())
}

pub(crate) fn extract_allowed(
    archive_path: &Path,
    layout: &ArchiveLayout,
    destination: &Path,
) -> CoreResult<()> {
    let mut archive = open_archive(archive_path)?;
    fs::create_dir_all(destination)?;

    for metadata in layout
        .entries
        .iter()
        .filter(|entry| entry.output_path.is_some())
    {
        let relative = metadata.output_path.as_ref().expect("filtered output path");
        let output_path = destination.join(relative);
        if metadata.is_dir {
            fs::create_dir_all(&output_path)?;
            continue;
        }
        if let Some(parent) = output_path.parent() {
            fs::create_dir_all(parent)?;
        }

        let entry = archive.by_index(metadata.index)?;
        let mut limited = entry.take(metadata.size.saturating_add(1));
        let mut output = File::create(&output_path)?;
        let copied = io::copy(&mut limited, &mut output)?;
        output.flush()?;
        if copied != metadata.size {
            return invalid(format!(
                "The extracted size of {} does not match the archive.",
                metadata.source_path
            ));
        }
    }
    Ok(())
}

pub(crate) fn sha256_file(path: &Path) -> CoreResult<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    // Tauri commands run on the Windows main thread, whose stack is typically
    // limited to 1 MiB. A buffer of that size on the stack caused a stack
    // overflow there; using the heap avoids this limit.
    let mut buffer = vec![0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hex::encode(hasher.finalize()))
}

fn normalize_zip_path(raw: &str) -> CoreResult<String> {
    if raw.is_empty()
        || raw.contains('\0')
        || raw.contains('\\')
        || raw.contains(':')
        || raw.starts_with('/')
        || raw.chars().any(|character| character.is_control())
    {
        return invalid(format!("Dangerous or invalid path in the ZIP: {raw:?}"));
    }

    let without_trailing_slash = raw.strip_suffix('/').unwrap_or(raw);
    if without_trailing_slash.is_empty() {
        return invalid("A ZIP entry has an empty path.");
    }

    let mut parts = Vec::new();
    for part in without_trailing_slash.split('/') {
        if part.is_empty() || part == "." || part == ".." {
            return invalid(format!("Dangerous path in the ZIP: {raw:?}"));
        }
        parts.push(part);
    }

    let normalized = parts.join("/");
    if Path::new(&normalized).components().any(|component| {
        matches!(
            component,
            Component::ParentDir | Component::RootDir | Component::Prefix(_)
        )
    }) {
        return invalid(format!("Dangerous path in the ZIP: {raw:?}"));
    }
    Ok(normalized)
}

fn detect_prefix(entries: &[ArchiveEntry]) -> CoreResult<Vec<String>> {
    let roots: BTreeSet<String> = entries
        .iter()
        .filter_map(|entry| entry.source_path.split('/').next().map(str::to_string))
        .collect();

    let root_has_interface = roots
        .iter()
        .any(|root| folder_kind(root) == Some("Interface"));
    let root_has_fonts = roots.iter().any(|root| folder_kind(root) == Some("Fonts"));
    if root_has_interface || root_has_fonts {
        return Ok(Vec::new());
    }

    if roots.len() == 1 {
        let root = roots.iter().next().expect("one root").clone();
        let prefix = vec![root.clone()];
        let has_known_folder = entries.iter().any(|entry| {
            let mut parts = entry.source_path.split('/');
            parts.next();
            parts.next().and_then(folder_kind).is_some()
        });
        if has_known_folder {
            return Ok(prefix);
        }
    }

    invalid("Unexpected ZIP structure: Interface and Fonts must be at the root or inside a single parent folder.")
}

fn output_relative_path(source: &str, prefix: &[String]) -> Option<PathBuf> {
    let parts: Vec<&str> = source.split('/').collect();
    if parts.len() <= prefix.len() {
        return None;
    }
    if prefix
        .iter()
        .enumerate()
        .any(|(index, part)| parts.get(index).copied() != Some(part.as_str()))
    {
        return None;
    }

    let folder = folder_kind(parts[prefix.len()])?;
    let mut output = PathBuf::from(folder);
    for part in parts.iter().skip(prefix.len() + 1) {
        output.push(part);
    }
    Some(output)
}

fn folder_kind(value: &str) -> Option<&'static str> {
    if value.eq_ignore_ascii_case("Interface") {
        Some("Interface")
    } else if value.eq_ignore_ascii_case("Fonts") {
        Some("Fonts")
    } else {
        None
    }
}

fn read_version_marker(
    archive: &mut ZipArchive<File>,
    entries: &[ArchiveEntry],
    prefix: &[String],
) -> CoreResult<(Option<String>, Option<Flavor>)> {
    let mut marker_path = prefix.join("/");
    if !marker_path.is_empty() {
        marker_path.push('/');
    }
    marker_path.push_str("aui-updater-version.json");

    let Some(marker) = entries
        .iter()
        .find(|entry| entry.source_path == marker_path && !entry.is_dir)
    else {
        return Ok((None, None));
    };
    if marker.size > MAX_MARKER_SIZE {
        return invalid("The version marker is too large.");
    }

    let entry = archive.by_index(marker.index)?;
    let mut bytes = Vec::with_capacity(marker.size as usize);
    let mut limited = entry.take(MAX_MARKER_SIZE + 1);
    limited.read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_MARKER_SIZE {
        return invalid("The version marker is too large.");
    }
    let marker: VersionMarker = serde_json::from_slice(&bytes)?;
    let version = marker.version.trim();
    if version.is_empty() || version.len() > 128 {
        return invalid("The version in aui-updater-version.json is invalid.");
    }
    Ok((Some(version.to_string()), marker.flavor))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::tempdir;
    use zip::write::SimpleFileOptions;

    fn make_zip(path: &Path, entries: &[(&str, &[u8])]) {
        let file = File::create(path).unwrap();
        let mut writer = zip::ZipWriter::new(file);
        let options = SimpleFileOptions::default();
        for (name, contents) in entries {
            writer.start_file(*name, options).unwrap();
            writer.write_all(contents).unwrap();
        }
        writer.finish().unwrap();
    }

    #[test]
    fn accepts_root_and_wrapped_layouts() {
        let temp = tempdir().unwrap();
        let root = temp.path().join("root.zip");
        make_zip(
            &root,
            &[
                ("Interface/AddOns/Aui/a.lua", b"lua"),
                ("Fonts/arial.ttf", b"font"),
            ],
        );
        let inspection = inspect_archive(&root).unwrap();
        assert!(inspection.has_interface && inspection.has_fonts);
        assert_eq!(inspection.file_count, 2);

        let wrapped = temp.path().join("wrapped.zip");
        make_zip(
            &wrapped,
            &[
                ("pack/Interface/a.lua", b"lua"),
                ("pack/Fonts/arial.ttf", b"font"),
            ],
        );
        assert!(inspect_archive(&wrapped).unwrap().has_fonts);
    }

    #[test]
    fn rejects_parent_traversal_and_symlinks() {
        let temp = tempdir().unwrap();
        let traversal = temp.path().join("traversal.zip");
        make_zip(&traversal, &[("Interface/../outside.txt", b"bad")]);
        assert!(inspect_archive(&traversal).is_err());

        let symlink = temp.path().join("symlink.zip");
        make_zip(&symlink, &[("Interface/link", b"target")]);
        // ZipWriter masks the Unix type bits. We patch the central header here
        // to represent a real link, as a Unix archive would.
        let mut bytes = fs::read(&symlink).unwrap();
        let central = bytes
            .windows(4)
            .position(|window| window == [0x50, 0x4b, 0x01, 0x02])
            .unwrap();
        bytes[central + 4..central + 6].copy_from_slice(&0x0314u16.to_le_bytes());
        let external_attributes = 0o120777u32 << 16;
        bytes[central + 38..central + 42].copy_from_slice(&external_attributes.to_le_bytes());
        fs::write(&symlink, bytes).unwrap();
        assert!(inspect_archive(&symlink).is_err());
    }

    #[test]
    fn inspection_works_on_a_windows_sized_stack() {
        let temp = tempdir().unwrap();
        let path = temp.path().join("limited-stack.zip");
        make_zip(
            &path,
            &[("Interface/a.lua", b"lua"), ("Fonts/arial.ttf", b"font")],
        );

        // Regression: a 1 MiB buffer allocated on the stack in sha256_file
        // overflowed the Windows main thread during the IPC command.
        let inspection = std::thread::Builder::new()
            .stack_size(1024 * 1024)
            .spawn(move || inspect_archive(&path))
            .unwrap()
            .join()
            .unwrap()
            .unwrap();
        assert!(inspection.has_interface && inspection.has_fonts);
        assert_eq!(inspection.sha256.len(), 64);
    }

    #[test]
    fn reads_optional_version_marker() {
        let temp = tempdir().unwrap();
        let path = temp.path().join("versioned.zip");
        make_zip(
            &path,
            &[
                ("Interface/a.lua", b"lua"),
                ("Fonts/arial.ttf", b"font"),
                (
                    "aui-updater-version.json",
                    br#"{"version":"1.2.3","flavor":"retail"}"#,
                ),
            ],
        );
        let inspection = inspect_archive(&path).unwrap();
        assert_eq!(inspection.version.as_deref(), Some("1.2.3"));
    }
}
