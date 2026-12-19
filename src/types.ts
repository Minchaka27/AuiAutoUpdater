/**
 * Tauri contract of AuiUpdater.
 *
 * These types mirror the Rust commands exposed via `invoke`.
 * On the Rust side, serde uses camelCase: the JS keys below
 * therefore match the serialized fields exactly.
 */

/** Game versions supported by AuiUpdater. */
export type Flavor = 'retail' | 'forever';

export const OFFICIAL_CHANGELOG_URL = 'https://atrocity.gg/changelog';
export const DEFAULT_CHECK_INTERVAL_MINUTES = 720;

/** Settings persisted by the backend. */
export interface Settings {
  retailPath: string | null;
  foreverPath: string | null;
  backupRoot: string;
  downloadsPath: string | null;
  manifestUrl: string | null;
  checkIntervalMinutes: number;
  notificationsEnabled: boolean;
  launchOnStartup: boolean;
  retainBackups: number;
}

/** State of a detected or validated WoW installation. */
export interface GameStatus {
  flavor: Flavor;
  path: string;
  exists: boolean;
  valid: boolean;
  message: string;
  installedVersion: string | null;
}

/** Result of inspecting a ZIP archive before installation. */
export interface ArchiveInspection {
  fileName: string;
  sizeBytes: number;
  sha256: string;
  hasInterface: boolean;
  hasFonts: boolean;
  version: string | null;
  warnings: string[];
  fileCount: number;
}

/** Stable ZIP detected in the watched Downloads folder. */
export interface DetectedDownload {
  path: string;
  fileName: string;
  sizeBytes: number;
  modifiedAt: string;
  detectedAt: string;
}

/** Pre-fill request for a Retail or Forever view. */
export interface IncomingArchive {
  download: DetectedDownload;
  flavor: Flavor;
  requestId: number;
}

/** Result of a successful installation. */
export interface InstallResult {
  flavor: Flavor;
  backupId: string;
  version: string | null;
  message: string;
  warnings: string[];
}

/** A backup created before an installation. */
export interface BackupEntry {
  id: string;
  flavor: Flavor;
  createdAt: string;
  gameDir: string;
  version: string | null;
  path: string;
  sizeBytes: number;
}

/** Result of a successful restore. */
export interface RestoreResult {
  backupId: string;
  message: string;
}

/** A log line reported by the backend. */
export interface LogEntry {
  timestamp: string;
  level: string;
  message: string;
}

/** A temporary folder left behind by an operation interrupted by a crash. */
export interface InterruptedOperation {
  flavor: Flavor;
  path: string;
}

/** A version published in the changelog or an update manifest. */
export interface ReleaseInfo {
  flavor: Flavor;
  version: string;
  notes: string;
  releasedAt: string | null;
  url: string | null;
  sha256: string | null;
}

/** Result of an update check. */
export interface UpdateCheckResult {
  checkedAt: string;
  releases: ReleaseInfo[];
  message: string;
}

/** An AuiUpdater application update announced by the updater endpoint. */
export interface AppUpdateInfo {
  version: string;
  currentVersion: string;
  notes: string | null;
  date: string | null;
}

/** Identifiers of the application views. */
export type ViewId = 'dashboard' | 'retail' | 'forever' | 'backups' | 'settings' | 'logs';

/**
 * Labels displayed for each game version.
 * Identical in English and French, so they stay outside the i18n dictionaries.
 */
export const FLAVOR_LABELS: Record<Flavor, string> = {
  retail: 'Retail',
  forever: 'Forever',
};

/** Key of the game path in `Settings` for a given version. */
export function flavorPathKey(flavor: Flavor): 'retailPath' | 'foreverPath' {
  return flavor === 'retail' ? 'retailPath' : 'foreverPath';
}

/** Returns a copy of the settings with the game path updated. */
export function withFlavorPath(settings: Settings, flavor: Flavor, path: string | null): Settings {
  return flavor === 'retail'
    ? { ...settings, retailPath: path }
    : { ...settings, foreverPath: path };
}
