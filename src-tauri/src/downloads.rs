use crate::error::{invalid, CoreResult};
use crate::fsutil::assert_not_link;
use crate::model::DetectedDownload;
use chrono::{DateTime, Utc};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const SCAN_INTERVAL_SECS: u64 = 3;
const REQUIRED_STABLE_SCANS: u8 = 2;
const MAX_PENDING_DOWNLOADS: usize = 20;
const MAX_DOWNLOAD_SIZE: u64 = 4 * 1024 * 1024 * 1024;

/// Default file name prefix of pack archives downloaded from atrocity.gg/perks.
/// Compared case-insensitively; browser duplicate downloads keep the prefix
/// (e.g. "atrocityUI (1).zip"). Archives with any other name are ignored by
/// the watcher — they can still be installed by selecting them manually.
pub const PACK_FILE_PREFIX: &str = "atrocityui";

#[derive(Debug, Clone, PartialEq, Eq)]
struct FileStamp {
    size: u64,
    modified: SystemTime,
}

#[derive(Debug, Clone)]
struct TrackedFile {
    stamp: FileStamp,
    stable_scans: u8,
    announced: bool,
}

#[derive(Debug, Default)]
pub struct DownloadTracker {
    root: Option<PathBuf>,
    seen: HashMap<PathBuf, TrackedFile>,
    pending: Vec<DetectedDownload>,
}

impl DownloadTracker {
    pub fn scan(
        &mut self,
        root: Option<&Path>,
        now: DateTime<Utc>,
    ) -> CoreResult<Vec<DetectedDownload>> {
        let Some(root) = root.filter(|path| !path.as_os_str().is_empty()) else {
            self.root = None;
            self.seen.clear();
            self.pending.clear();
            return Ok(Vec::new());
        };
        let root = validate_root(root)?;
        let root_changed = self.root.as_deref() != Some(root.as_path());
        if root_changed {
            self.root = Some(root.clone());
            self.seen.clear();
        }

        let mut current = HashMap::new();
        for entry in fs::read_dir(&root)? {
            let Ok(entry) = entry else {
                continue;
            };
            let path = entry.path();
            let Ok(metadata) = fs::symlink_metadata(&path) else {
                continue;
            };
            if !metadata.is_file() || metadata.len() > MAX_DOWNLOAD_SIZE {
                continue;
            }
            let Some(file_name) = path.file_name().map(|name| name.to_string_lossy()) else {
                continue;
            };
            let lower_name = file_name.to_lowercase();
            if !lower_name.starts_with(PACK_FILE_PREFIX)
                || !lower_name.ends_with(".zip")
                || assert_not_link(&path).is_err()
            {
                continue;
            }
            current.insert(
                path,
                FileStamp {
                    size: metadata.len(),
                    modified: metadata.modified().unwrap_or(UNIX_EPOCH),
                },
            );
        }

        self.seen.retain(|path, _| current.contains_key(path));
        self.pending
            .retain(|item| current.contains_key(Path::new(&item.path)));

        let mut entries = current.into_iter().collect::<Vec<_>>();
        entries.sort_by(|left, right| left.0.cmp(&right.0));
        let mut announcements = Vec::new();
        let mut changed_paths = Vec::new();

        for (path, stamp) in entries {
            match self.seen.get_mut(&path) {
                Some(tracked) if tracked.stamp == stamp => {
                    tracked.stable_scans = tracked.stable_scans.saturating_add(1);
                    if !tracked.announced && tracked.stable_scans >= REQUIRED_STABLE_SCANS {
                        tracked.announced = true;
                        announcements.push((path, stamp));
                    }
                }
                Some(tracked) => {
                    *tracked = TrackedFile {
                        stamp,
                        stable_scans: 1,
                        announced: false,
                    };
                    changed_paths.push(path);
                }
                None if root_changed => {
                    // Files already present at startup are not new downloads.
                    // A later modification makes them eligible.
                    self.seen.insert(
                        path,
                        TrackedFile {
                            stamp,
                            stable_scans: 0,
                            announced: true,
                        },
                    );
                }
                None => {
                    self.seen.insert(
                        path,
                        TrackedFile {
                            stamp,
                            stable_scans: 1,
                            announced: false,
                        },
                    );
                }
            }
        }

        if !changed_paths.is_empty() {
            self.pending.retain(|item| {
                !changed_paths
                    .iter()
                    .any(|path| path == Path::new(&item.path))
            });
        }

        let mut detected = Vec::new();
        for (path, stamp) in announcements {
            let item = detected_download(&path, &stamp, now);
            self.enqueue(item.clone());
            detected.push(item);
        }
        Ok(detected)
    }

    pub fn pending(&self) -> Vec<DetectedDownload> {
        let mut pending = self.pending.clone();
        pending.sort_by(|left, right| {
            right
                .detected_at
                .cmp(&left.detected_at)
                .then_with(|| left.path.cmp(&right.path))
        });
        pending
    }

    pub fn dismiss(&mut self, path: &str) {
        // Pending items store the canonical path produced by `scan`, but
        // callers may pass an equivalent non-canonical path (8.3 short names
        // on CI runners, junctions, `\\?\` prefixes...). Match both forms so
        // the dismissal always applies.
        let canonical = dunce::canonicalize(path)
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|_| path.to_string());
        self.pending
            .retain(|item| item.path != path && item.path != canonical);
    }

    fn enqueue(&mut self, item: DetectedDownload) {
        self.pending.retain(|existing| existing.path != item.path);
        self.pending.push(item);
        if self.pending.len() > MAX_PENDING_DOWNLOADS {
            let excess = self.pending.len() - MAX_PENDING_DOWNLOADS;
            self.pending.drain(0..excess);
        }
    }
}

pub fn validate_root(path: &Path) -> CoreResult<PathBuf> {
    if path.as_os_str().is_empty() {
        return invalid("The Downloads folder is empty.");
    }
    let canonical = dunce::canonicalize(path)?;
    if !canonical.is_dir() {
        return invalid(format!(
            "The Downloads folder does not exist or is not a folder: {}",
            canonical.display()
        ));
    }
    Ok(canonical)
}

fn detected_download(path: &Path, stamp: &FileStamp, now: DateTime<Utc>) -> DetectedDownload {
    let modified: DateTime<Utc> = stamp.modified.into();
    DetectedDownload {
        path: path.to_string_lossy().to_string(),
        file_name: path
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| "archive.zip".into()),
        size_bytes: stamp.size,
        modified_at: modified.to_rfc3339(),
        detected_at: now.to_rfc3339(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn write(path: &Path, contents: &[u8]) {
        fs::write(path, contents).unwrap();
    }

    #[test]
    fn ignores_files_that_predate_the_watcher() {
        let temp = tempdir().unwrap();
        let archive = temp.path().join("atrocityUI-old.zip");
        write(&archive, b"old");
        let mut tracker = DownloadTracker::default();

        assert!(tracker
            .scan(Some(temp.path()), Utc::now())
            .unwrap()
            .is_empty());
        assert!(tracker
            .scan(Some(temp.path()), Utc::now())
            .unwrap()
            .is_empty());
        assert!(tracker.pending().is_empty());
    }

    #[test]
    fn announces_a_new_zip_only_after_two_stable_scans() {
        let temp = tempdir().unwrap();
        let mut tracker = DownloadTracker::default();
        tracker.scan(Some(temp.path()), Utc::now()).unwrap();
        let archive = temp.path().join("atrocityUI.zip");
        write(&archive, b"new pack");

        assert!(tracker
            .scan(Some(temp.path()), Utc::now())
            .unwrap()
            .is_empty());
        let detected = tracker.scan(Some(temp.path()), Utc::now()).unwrap();
        assert_eq!(detected.len(), 1);
        assert_eq!(detected[0].file_name, "atrocityUI.zip");
        assert_eq!(tracker.pending().len(), 1);

        assert!(tracker
            .scan(Some(temp.path()), Utc::now())
            .unwrap()
            .is_empty());
        assert_eq!(tracker.pending().len(), 1);
    }

    #[test]
    fn waits_for_a_changed_file_to_become_stable_again() {
        let temp = tempdir().unwrap();
        let mut tracker = DownloadTracker::default();
        tracker.scan(Some(temp.path()), Utc::now()).unwrap();
        let archive = temp.path().join("atrocityUI-pack.zip");
        write(&archive, b"a");
        tracker.scan(Some(temp.path()), Utc::now()).unwrap();

        write(&archive, b"a much longer download");
        assert!(tracker
            .scan(Some(temp.path()), Utc::now())
            .unwrap()
            .is_empty());
        assert_eq!(
            tracker.scan(Some(temp.path()), Utc::now()).unwrap().len(),
            1
        );
    }

    #[test]
    fn detects_a_replaced_preexisting_zip() {
        let temp = tempdir().unwrap();
        let archive = temp.path().join("atrocityUI-pack.zip");
        write(&archive, b"old");
        let mut tracker = DownloadTracker::default();
        tracker.scan(Some(temp.path()), Utc::now()).unwrap();

        write(&archive, b"new version with a different size");
        assert!(tracker
            .scan(Some(temp.path()), Utc::now())
            .unwrap()
            .is_empty());
        assert_eq!(
            tracker.scan(Some(temp.path()), Utc::now()).unwrap().len(),
            1
        );
    }

    #[test]
    fn disabling_monitoring_clears_pending_downloads() {
        let temp = tempdir().unwrap();
        let mut tracker = DownloadTracker::default();
        tracker.scan(Some(temp.path()), Utc::now()).unwrap();
        write(&temp.path().join("atrocityUI-pack.zip"), b"complete");
        tracker.scan(Some(temp.path()), Utc::now()).unwrap();
        tracker.scan(Some(temp.path()), Utc::now()).unwrap();
        assert_eq!(tracker.pending().len(), 1);

        assert!(tracker.scan(None, Utc::now()).unwrap().is_empty());
        assert!(tracker.pending().is_empty());

        // The already-present ZIP becomes a baseline again upon reactivation.
        assert!(tracker
            .scan(Some(temp.path()), Utc::now())
            .unwrap()
            .is_empty());
        assert!(tracker.pending().is_empty());
    }

    #[test]
    fn ignores_partial_downloads_and_dismisses_without_duplicates() {
        let temp = tempdir().unwrap();
        let mut tracker = DownloadTracker::default();
        tracker.scan(Some(temp.path()), Utc::now()).unwrap();
        write(
            &temp.path().join("atrocityUI-pack.zip.crdownload"),
            b"partial",
        );
        write(&temp.path().join("notes.txt"), b"notes");
        tracker.scan(Some(temp.path()), Utc::now()).unwrap();
        tracker.scan(Some(temp.path()), Utc::now()).unwrap();
        assert!(tracker.pending().is_empty());

        let archive = temp.path().join("atrocityUI-pack.zip");
        write(&archive, b"complete");
        tracker.scan(Some(temp.path()), Utc::now()).unwrap();
        tracker.scan(Some(temp.path()), Utc::now()).unwrap();
        assert_eq!(tracker.pending().len(), 1);
        tracker.dismiss(&archive.to_string_lossy());
        assert!(tracker.pending().is_empty());
        tracker.scan(Some(temp.path()), Utc::now()).unwrap();
        assert!(tracker.pending().is_empty());
    }

    #[test]
    fn ignores_zips_whose_name_does_not_start_with_the_pack_prefix() {
        let temp = tempdir().unwrap();
        let mut tracker = DownloadTracker::default();
        tracker.scan(Some(temp.path()), Utc::now()).unwrap();
        write(&temp.path().join("other.zip"), b"unrelated archive");
        write(
            &temp.path().join("myatrocityUI.zip"),
            b"prefix not at start",
        );
        write(&temp.path().join("atrocityUI-notes.txt"), b"not a zip");
        tracker.scan(Some(temp.path()), Utc::now()).unwrap();
        let detected = tracker.scan(Some(temp.path()), Utc::now()).unwrap();
        assert!(detected.is_empty());
        assert!(tracker.pending().is_empty());

        // A matching name is still detected.
        write(
            &temp.path().join("atrocityUI (1).zip"),
            b"duplicate download",
        );
        tracker.scan(Some(temp.path()), Utc::now()).unwrap();
        let detected = tracker.scan(Some(temp.path()), Utc::now()).unwrap();
        assert_eq!(detected.len(), 1);
        assert_eq!(detected[0].file_name, "atrocityUI (1).zip");
    }
}
