/**
 * Access layer for the AuiUpdater Tauri commands.
 *
 * - In the desktop app, each function calls `invoke` with camelCase
 *   arguments (Tauri / serde convention).
 * - Outside Tauri (browser, standalone `npm run dev`), a clearly identified
 *   "web preview mode" takes over: reads return fake data marked as such,
 *   and any real action (installation, restore) fails explicitly. Never fake
 *   a success.
 *
 * The `@tauri-apps/*` imports are dynamic so that preview mode never has to
 * load the Tauri runtime.
 *
 * User-facing preview messages go through the i18n module (module-level `t`,
 * bound to the active locale).
 */
import type {
  AppUpdateInfo,
  ArchiveInspection,
  BackupEntry,
  DetectedDownload,
  Flavor,
  GameStatus,
  InstallResult,
  InterruptedOperation,
  LogEntry,
  RestoreResult,
  Settings,
  UpdateCheckResult,
} from '../types';
import { DEFAULT_CHECK_INTERVAL_MINUTES, OFFICIAL_CHANGELOG_URL } from '../types';
import { t } from '../i18n';

/** Error thrown when a Tauri command is called in web preview mode. */
export class PreviewModeError extends Error {
  constructor(message: string) {
    super(message);
    this.name = 'PreviewModeError';
  }
}

/** Detects the presence of the Tauri runtime injected into the webview. */
export function isTauriRuntime(): boolean {
  if (typeof window === 'undefined') return false;
  const w = window as unknown as Record<string, unknown>;
  return '__TAURI_INTERNALS__' in w || '__TAURI__' in w;
}

/** True when the interface runs in a plain browser (development). */
export const isPreviewMode: boolean = !isTauriRuntime();

const PREVIEW_DELAY_MS = 350;

function delay(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

function previewUnavailable(command: string): PreviewModeError {
  return new PreviewModeError(t('preview.commandUnavailable', { command }));
}

async function call<T>(
  command: string,
  args: Record<string, unknown> | undefined,
  preview: (() => T) | null,
): Promise<T> {
  if (isPreviewMode) {
    // Artificial latency so that loading states are visible in preview.
    await delay(PREVIEW_DELAY_MS);
    if (preview) return preview();
    throw previewUnavailable(command);
  }
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke<T>(command, args);
}

/* --------------------------------------------------------------------------
 * Settings
 * ------------------------------------------------------------------------ */

const previewSettings: Settings = {
  retailPath: null,
  foreverPath: null,
  backupRoot: 'C:\\AuiUpdater\\Backups',
  downloadsPath: 'C:\\Users\\you\\Downloads',
  manifestUrl: OFFICIAL_CHANGELOG_URL,
  checkIntervalMinutes: DEFAULT_CHECK_INTERVAL_MINUTES,
  notificationsEnabled: true,
  launchOnStartup: false,
  retainBackups: 5,
};

export function loadSettings(): Promise<Settings> {
  return call<Settings>('load_settings', undefined, () => ({ ...previewSettings }));
}

export function saveSettings(settings: Settings): Promise<Settings> {
  // In preview, the provided settings are returned without being persisted;
  // the interface says so explicitly in the confirmation message.
  return call<Settings>('save_settings', { settings }, () => ({ ...settings }));
}

/** Opens only the official Perks page in the default browser. */
export function openDownloadPage(): Promise<void> {
  return call<void>('open_download_page', undefined, null);
}

/** Reads the stable ZIPs detected by the backend, without removing them from the queue. */
export function pendingDownloads(): Promise<DetectedDownload[]> {
  return call<DetectedDownload[]>('pending_downloads', undefined, () => []);
}

/** Removes a download from the queue after a choice or "Later". */
export function dismissDownload(path: string): Promise<void> {
  return call<void>('dismiss_download', { path }, () => undefined);
}

/* --------------------------------------------------------------------------
 * Installation detection / validation
 * ------------------------------------------------------------------------ */

export function detectInstallations(): Promise<GameStatus[]> {
  return call<GameStatus[]>('detect_installations', undefined, () => [
    {
      flavor: 'retail',
      path: '',
      exists: false,
      valid: false,
      message: t('preview.detectFake'),
      installedVersion: null,
    },
    {
      flavor: 'forever',
      path: '',
      exists: false,
      valid: false,
      message: t('preview.detectFake'),
      installedVersion: null,
    },
  ]);
}

export function validateGameFolder(path: string, flavor: Flavor): Promise<GameStatus> {
  return call<GameStatus>('validate_game_folder', { path, flavor }, () => ({
    flavor,
    path,
    exists: false,
    valid: false,
    message: t('preview.validateFake'),
    installedVersion: null,
  }));
}

/* --------------------------------------------------------------------------
 * Archives and installation
 * ------------------------------------------------------------------------ */

export function inspectArchive(path: string): Promise<ArchiveInspection> {
  return call<ArchiveInspection>('inspect_archive', { path }, () => ({
    fileName: path.split(/[\\/]/).pop() ?? path,
    sizeBytes: 0,
    sha256: t('preview.hashUnavailable'),
    hasInterface: false,
    hasFonts: false,
    version: null,
    warnings: [t('preview.inspectFake')],
    fileCount: 0,
  }));
}

export interface InstallArchiveArgs {
  archivePath: string;
  flavor: Flavor;
  gameDir: string;
  backupRoot: string;
  version?: string | null;
  expectedSha256?: string | null;
}

export function installArchive(args: InstallArchiveArgs): Promise<InstallResult> {
  // Deliberately no simulation in preview: a real installation requires Tauri.
  return call<InstallResult>('install_archive', { ...args }, null);
}

/* --------------------------------------------------------------------------
 * Backups / restore
 * ------------------------------------------------------------------------ */

export function listBackups(backupRoot: string): Promise<BackupEntry[]> {
  return call<BackupEntry[]>('list_backups', { backupRoot }, () => [
    {
      id: 'preview-retail-0001',
      flavor: 'retail',
      createdAt: new Date(Date.now() - 26 * 3600 * 1000).toISOString(),
      gameDir: 'C:\\Games\\WoW\\_retail_\\ (example)',
      version: '0.0.0-example',
      path: `${backupRoot}\\preview-retail-0001`,
      sizeBytes: 2431332,
    },
    {
      id: 'preview-forever-0001',
      flavor: 'forever',
      createdAt: new Date(Date.now() - 74 * 3600 * 1000).toISOString(),
      gameDir: 'C:\\Games\\WoW Forever\\ (example)',
      version: null,
      path: `${backupRoot}\\preview-forever-0001`,
      sizeBytes: 1204992,
    },
  ]);
}

export interface RestoreBackupArgs {
  backupId: string;
  backupRoot: string;
  gameDir: string;
  flavor: Flavor;
}

export function restoreBackup(args: RestoreBackupArgs): Promise<RestoreResult> {
  // Same as installation: never fake a success in web preview.
  return call<RestoreResult>('restore_backup', { ...args }, null);
}

/* --------------------------------------------------------------------------
 * Logs, updates, WoW detection
 * ------------------------------------------------------------------------ */

export function readLogs(): Promise<LogEntry[]> {
  return call<LogEntry[]>('read_logs', undefined, () => [
    {
      timestamp: new Date(Date.now() - 120000).toISOString(),
      level: 'INFO',
      message: t('preview.logsFake'),
    },
    {
      timestamp: new Date(Date.now() - 60000).toISOString(),
      level: 'WARN',
      message: t('preview.logWarningExample'),
    },
    {
      timestamp: new Date().toISOString(),
      level: 'ERROR',
      message: t('preview.logErrorExample'),
    },
  ]);
}

/**
 * Absolute path of the persistent log file, or null in web preview mode
 * (there is no backend file to point at).
 */
export function getLogFilePath(): Promise<string | null> {
  return call<string | null>('log_file_path', undefined, () => null);
}

/**
 * Temporary folders left in the game folders by an operation interrupted by
 * a crash during a previous session. Detection only: nothing is deleted.
 */
export function checkInterruptedOperations(): Promise<InterruptedOperation[]> {
  return call<InterruptedOperation[]>('interrupted_operations', undefined, () => []);
}

/**
 * Runs a version check against the given source. `notify` controls the
 * Windows toast: manual checks from the dashboard pass false (the result is
 * already displayed in the interface), the background scheduler notifies.
 */
export function checkForUpdates(sourceUrl: string, notify = false): Promise<UpdateCheckResult> {
  return call<UpdateCheckResult>('check_for_updates', { manifestUrl: sourceUrl, notify }, null);
}

/**
 * Returns the cached result of the last successful update check when it
 * matches the configured source, or null when there is nothing cached yet.
 * Lets the dashboard display previously fetched releases without
 * downloading the source again.
 */
export function getLastUpdateCheck(): Promise<UpdateCheckResult | null> {
  return call<UpdateCheckResult | null>('last_update_check', undefined, () => null);
}

export function isWowRunning(): Promise<boolean> {
  return call<boolean>('is_wow_running', undefined, () => false);
}

/* --------------------------------------------------------------------------
 * Application self-update (tauri-plugin-updater)
 *
 * The updater plugin talks to its Rust side through its own IPC commands,
 * not through the invoke wrappers above. These helpers keep the same
 * contract as the rest of the module: dynamic imports, and a web preview
 * mode that never fakes a successful update.
 * ------------------------------------------------------------------------ */

/** Download progress of an application update, in bytes. */
export interface AppUpdateProgress {
  downloadedBytes: number;
  totalBytes: number | null;
}

/** Version of the running AuiUpdater application. */
export async function getAppVersion(): Promise<string> {
  if (isPreviewMode) return '0.0.0-preview';
  const { getVersion } = await import('@tauri-apps/api/app');
  return getVersion();
}

/**
 * Checks the official release endpoint for an AuiUpdater update.
 * Returns null when the running version is already the latest.
 * Never simulates an available update in web preview mode.
 */
export async function checkAppUpdate(): Promise<AppUpdateInfo | null> {
  if (isPreviewMode) return null;
  const { check } = await import('@tauri-apps/plugin-updater');
  const update = await check();
  if (!update) return null;
  try {
    return {
      version: update.version,
      currentVersion: update.currentVersion,
      notes: update.body ?? null,
      date: update.date ?? null,
    };
  } finally {
    await update.close();
  }
}

/**
 * Downloads and installs the available application update, verifying its
 * signature before anything is replaced. The application restarts to apply
 * the update, so the returned promise may never resolve on success.
 * Returns the installed version, or null when no update is available.
 */
export async function downloadAndInstallAppUpdate(
  onProgress?: (progress: AppUpdateProgress) => void,
): Promise<string | null> {
  if (isPreviewMode) {
    throw new PreviewModeError(t('preview.appUpdateUnavailable'));
  }
  const { check } = await import('@tauri-apps/plugin-updater');
  const update = await check();
  if (!update) return null;
  try {
    let downloadedBytes = 0;
    let totalBytes: number | null = null;
    await update.downloadAndInstall((event) => {
      if (event.event === 'Started') {
        downloadedBytes = 0;
        totalBytes = event.data.contentLength ?? null;
      } else if (event.event === 'Progress') {
        downloadedBytes += event.data.chunkLength;
      }
      onProgress?.({ downloadedBytes, totalBytes });
    });
    return update.version;
  } finally {
    await update.close();
  }
}

/* --------------------------------------------------------------------------
 * Native dialogs (dialog plugin)
 * ------------------------------------------------------------------------ */

/** Opens the native folder picker; returns null if the user cancels. */
export async function pickFolder(title: string): Promise<string | null> {
  if (isPreviewMode) {
    throw new PreviewModeError(t('preview.pickFolderUnavailable'));
  }
  const { open } = await import('@tauri-apps/plugin-dialog');
  const selected = await open({ directory: true, multiple: false, title });
  return typeof selected === 'string' ? selected : null;
}

/** Opens the native file picker filtered on ZIP archives. */
export async function pickZipArchive(title = t('dialog.chooseZipTitle')): Promise<string | null> {
  if (isPreviewMode) {
    throw new PreviewModeError(t('preview.pickZipUnavailable'));
  }
  const { open } = await import('@tauri-apps/plugin-dialog');
  const selected = await open({
    directory: false,
    multiple: false,
    title,
    filters: [{ name: t('dialog.zipFilterName'), extensions: ['zip'] }],
  });
  return typeof selected === 'string' ? selected : null;
}
