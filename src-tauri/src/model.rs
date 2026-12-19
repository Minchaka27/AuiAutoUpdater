use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

pub const OFFICIAL_CHANGELOG_URL: &str = "https://atrocity.gg/changelog";
pub(crate) const OFFICIAL_CHANGELOG_API_URL: &str =
    "https://atrocity.gg/api/changelog?versions=1&skip=0";

pub(crate) fn is_loopback_url(url: &url::Url) -> bool {
    match url.host() {
        Some(url::Host::Domain(domain)) => domain.eq_ignore_ascii_case("localhost"),
        Some(url::Host::Ipv4(address)) => address.is_loopback(),
        Some(url::Host::Ipv6(address)) => address.is_loopback(),
        None => false,
    }
}

pub(crate) fn is_local_http_url(url: &url::Url) -> bool {
    url.scheme() == "http" && is_loopback_url(url)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Flavor {
    Retail,
    Forever,
}

impl Flavor {
    pub const ALL: [Flavor; 2] = [Flavor::Retail, Flavor::Forever];

    pub fn as_str(self) -> &'static str {
        match self {
            Flavor::Retail => "retail",
            Flavor::Forever => "forever",
        }
    }

    pub fn folder_name(self) -> &'static str {
        match self {
            Flavor::Retail => "_retail_",
            Flavor::Forever => "_forever_",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Flavor::Retail => "Retail",
            Flavor::Forever => "Forever",
        }
    }
}

impl fmt::Display for Flavor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.display_name())
    }
}

impl FromStr for Flavor {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.to_ascii_lowercase().as_str() {
            "retail" | "midnight" | "_retail_" => Ok(Flavor::Retail),
            "forever" | "_forever_" => Ok(Flavor::Forever),
            _ => Err(format!("Unknown game: {value}")),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub retail_path: Option<String>,
    pub forever_path: Option<String>,
    pub backup_root: String,
    #[serde(default)]
    pub downloads_path: Option<String>,
    pub manifest_url: Option<String>,
    pub check_interval_minutes: u64,
    pub notifications_enabled: bool,
    pub launch_on_startup: bool,
    pub retain_backups: usize,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            retail_path: None,
            forever_path: None,
            backup_root: String::new(),
            downloads_path: None,
            manifest_url: Some(OFFICIAL_CHANGELOG_URL.into()),
            check_interval_minutes: 720,
            notifications_enabled: true,
            launch_on_startup: false,
            retain_backups: 5,
        }
    }
}

impl Settings {
    pub fn normalize(&mut self) {
        let source = self
            .manifest_url
            .as_deref()
            .map(str::trim)
            .filter(|url| !url.is_empty())
            .map(str::to_string);
        self.manifest_url = source;
    }

    pub fn path_for(&self, flavor: Flavor) -> Option<&str> {
        match flavor {
            Flavor::Retail => self.retail_path.as_deref(),
            Flavor::Forever => self.forever_path.as_deref(),
        }
    }

    pub fn set_path(&mut self, flavor: Flavor, path: Option<String>) {
        match flavor {
            Flavor::Retail => self.retail_path = path,
            Flavor::Forever => self.forever_path = path,
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.check_interval_minutes > 10_080 {
            return Err("The check interval cannot exceed 7 days.".into());
        }
        if self.retain_backups == 0 || self.retain_backups > 50 {
            return Err("Retention must be between 1 and 50 backups.".into());
        }
        if self.backup_root.trim().is_empty() {
            return Err("The backup folder is required.".into());
        }
        if let Some(url) = &self.manifest_url {
            if !url.trim().is_empty() {
                let parsed = url::Url::parse(url)
                    .map_err(|_| "The version source URL is invalid.".to_string())?;
                if parsed.scheme() != "https" && !is_local_http_url(&parsed) {
                    return Err(
                        "The version source must use HTTPS (localhost is accepted for tests)."
                            .into(),
                    );
                }
                if !parsed.username().is_empty() || parsed.password().is_some() {
                    return Err("Credentials in the source URL are not allowed.".into());
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameStatus {
    pub flavor: Flavor,
    pub path: String,
    pub exists: bool,
    pub valid: bool,
    pub message: String,
    pub installed_version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveInspection {
    pub file_name: String,
    pub size_bytes: u64,
    pub sha256: String,
    pub has_interface: bool,
    pub has_fonts: bool,
    pub version: Option<String>,
    pub warnings: Vec<String>,
    pub file_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedDownload {
    pub path: String,
    pub file_name: String,
    pub size_bytes: u64,
    pub modified_at: String,
    pub detected_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallResult {
    pub flavor: Flavor,
    pub backup_id: String,
    pub version: Option<String>,
    pub message: String,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupEntry {
    pub id: String,
    pub flavor: Flavor,
    pub created_at: String,
    pub game_dir: String,
    pub version: Option<String>,
    pub path: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreResult {
    pub backup_id: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogEntry {
    pub timestamp: String,
    pub level: String,
    pub message: String,
}

/// A temporary folder left in a game folder by an operation (install or
/// restore) that was interrupted by a crash or a power loss. Detection only:
/// AuiUpdater never deletes or rolls back these folders automatically.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InterruptedOperation {
    pub flavor: Flavor,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseInfo {
    pub flavor: Flavor,
    pub version: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub released_at: Option<String>,
    pub url: Option<String>,
    pub sha256: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseManifest {
    #[serde(default)]
    pub releases: Vec<ReleaseInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckResult {
    pub checked_at: String,
    pub releases: Vec<ReleaseInfo>,
    pub message: String,
}

/// Last successful update check, kept in memory and on disk so the interface
/// can display the previously fetched releases without downloading the
/// version source again. Only valid for the source it was checked against.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CachedUpdateCheck {
    pub source_url: String,
    pub result: UpdateCheckResult,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderRecord {
    pub present: bool,
    #[serde(default)]
    pub file_count: usize,
    #[serde(default)]
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupMetadata {
    pub schema_version: u32,
    pub id: String,
    pub flavor: Flavor,
    pub created_at: String,
    pub game_dir: String,
    pub version: Option<String>,
    pub folders: BTreeMap<String, FolderRecord>,
}

impl BackupMetadata {
    pub fn entry(&self, path: &std::path::Path) -> BackupEntry {
        BackupEntry {
            id: self.id.clone(),
            flavor: self.flavor,
            created_at: self.created_at.clone(),
            game_dir: self.game_dir.clone(),
            version: self.version.clone(),
            path: path.to_string_lossy().to_string(),
            size_bytes: self.folders.values().map(|folder| folder.size_bytes).sum(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_source_is_the_official_changelog() {
        let settings = Settings::default();
        assert_eq!(
            settings.manifest_url.as_deref(),
            Some(OFFICIAL_CHANGELOG_URL)
        );
        assert_eq!(settings.check_interval_minutes, 720);
    }

    #[test]
    fn a_disabled_source_stays_disabled_after_serialization() {
        let settings = Settings {
            manifest_url: None,
            ..Settings::default()
        };
        let bytes = serde_json::to_vec(&settings).unwrap();
        let restored: Settings = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(restored.manifest_url, None);
    }

    #[test]
    fn normalization_trims_sources_and_disables_blank_values() {
        let mut settings = Settings {
            manifest_url: Some("  https://example.org/manifest.json  ".into()),
            ..Settings::default()
        };
        settings.normalize();
        assert_eq!(
            settings.manifest_url.as_deref(),
            Some("https://example.org/manifest.json")
        );

        settings.manifest_url = Some("   ".into());
        settings.normalize();
        assert_eq!(settings.manifest_url, None);
    }

    #[test]
    fn ipv6_loopback_source_is_accepted() {
        let settings = Settings {
            backup_root: "C:/backups".into(),
            manifest_url: Some("http://[::1]:1234/manifest.json".into()),
            ..Settings::default()
        };
        assert!(settings.validate().is_ok());
    }
}
