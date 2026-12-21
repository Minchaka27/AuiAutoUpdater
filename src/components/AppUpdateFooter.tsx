import { useCallback, useEffect, useState } from 'react';
import { RefreshCw, TriangleAlert } from 'lucide-react';
import type { AppUpdateInfo } from '../types';
import {
  checkAppUpdate,
  downloadAndInstallAppUpdate,
  getAppVersion,
  isPreviewMode,
  type AppUpdateProgress,
} from '../lib/tauri';
import { errorMessage, formatDateTime } from '../lib/format';
import { useI18n } from '../i18n';
import { ConfirmDialog } from './ConfirmDialog';
import { useToast } from './Toast';

type CheckState = 'idle' | 'checking' | 'uptodate' | 'available' | 'error';

/**
 * Compact application self-update control living in the sidebar footer:
 * the running version, a small circular-arrow button that checks the
 * official GitHub releases, and — when an update is available — a clickable
 * badge that opens the installation confirmation dialog. The updater plugin
 * verifies the release signature before anything is replaced, and Windows
 * re-runs the NSIS installer, which restarts the application.
 *
 * Web preview mode never fakes a successful update: the check button stays
 * disabled and the version is clearly marked as a preview build.
 */
export function AppUpdateFooter() {
  const toast = useToast();
  const { t, locale } = useI18n();
  const [currentVersion, setCurrentVersion] = useState<string | null>(null);
  const [checkState, setCheckState] = useState<CheckState>('idle');
  const [update, setUpdate] = useState<AppUpdateInfo | null>(null);
  const [checkError, setCheckError] = useState<string | null>(null);
  const [confirmOpen, setConfirmOpen] = useState(false);
  const [installing, setInstalling] = useState(false);
  const [progress, setProgress] = useState<AppUpdateProgress | null>(null);

  const runCheck = useCallback(
    async (notify: boolean) => {
      if (isPreviewMode) return;
      setCheckState('checking');
      setCheckError(null);
      try {
        const found = await checkAppUpdate();
        setUpdate(found);
        setCheckState(found ? 'available' : 'uptodate');
        if (notify) {
          toast.push(
            'info',
            found ? t('appUpdate.available', { version: found.version }) : t('appUpdate.upToDate'),
          );
        }
      } catch (err) {
        const message = errorMessage(err);
        setCheckState('error');
        setCheckError(message);
        if (notify) toast.push('error', message);
      }
    },
    [t, toast],
  );

  useEffect(() => {
    void getAppVersion()
      .then(setCurrentVersion)
      .catch(() => setCurrentVersion(null));
    // Silent check on mount: the badge reflects the latest known state
    // without notification noise at startup.
    void runCheck(false);
  }, [runCheck]);

  const handleInstall = useCallback(async () => {
    setConfirmOpen(false);
    setInstalling(true);
    setProgress(null);
    try {
      const installed = await downloadAndInstallAppUpdate(setProgress);
      // On Windows the NSIS installer usually restarts the app before this
      // promise resolves; if it does resolve, the handover succeeded.
      if (installed) {
        toast.push('info', t('appUpdate.installStarted', { version: installed }));
      }
    } catch (err) {
      toast.push('error', `${t('appUpdate.installError')}: ${errorMessage(err)}`);
    } finally {
      setInstalling(false);
      setProgress(null);
    }
  }, [t, toast]);

  const progressPercent =
    progress && progress.totalBytes && progress.totalBytes > 0
      ? Math.min(100, Math.round((progress.downloadedBytes / progress.totalBytes) * 100))
      : null;
  const percent = progressPercent !== null ? `${progressPercent} %` : null;

  const checkLabel = t('appUpdate.check');

  return (
    <div className="app-update-footer">
      <div className="app-update-row">
        <span className="app-update-version mono">
          {currentVersion ? t('appUpdate.versionLabel', { version: currentVersion }) : '—'}
        </span>
        <button
          type="button"
          className="footer-icon-btn"
          onClick={() => void runCheck(true)}
          disabled={isPreviewMode || checkState === 'checking' || installing}
          title={isPreviewMode ? t('appUpdate.previewNotice') : checkLabel}
          aria-label={checkLabel}
        >
          <RefreshCw size={13} className={checkState === 'checking' ? 'spin' : undefined} />
        </button>
        {checkState === 'error' && checkError && (
          <button
            type="button"
            className="footer-icon-btn footer-icon-warning"
            onClick={() => void runCheck(true)}
            title={checkError}
            aria-label={t('common.retry')}
          >
            <TriangleAlert size={13} />
          </button>
        )}
        {checkState === 'available' && update && !installing && (
          <button
            type="button"
            className="footer-update-badge"
            onClick={() => setConfirmOpen(true)}
            title={t('appUpdate.available', { version: update.version })}
          >
            {update.version}
          </button>
        )}
      </div>
      {installing && (
        <div className="app-update-footer-progress">
          <span>
            {percent ? t('appUpdate.downloading', { percent }) : t('appUpdate.downloadingUnknown')}
          </span>
          <div className="progress-track">
            <div
              className={progressPercent !== null ? 'progress-fill' : 'progress-fill indeterminate'}
              style={
                progressPercent !== null
                  ? { transform: `scaleX(${progressPercent / 100})` }
                  : undefined
              }
            />
          </div>
        </div>
      )}
      <ConfirmDialog
        open={confirmOpen}
        title={update ? t('appUpdate.confirmTitle', { version: update.version }) : ''}
        confirmLabel={t('appUpdate.confirmLabel')}
        busy={installing}
        onConfirm={() => void handleInstall()}
        onCancel={() => setConfirmOpen(false)}
      >
        <p>{t('appUpdate.confirmBody')}</p>
        {update?.date && (
          <p className="muted">
            {t('appUpdate.publishedOn', { date: formatDateTime(update.date, locale) })}
          </p>
        )}
        {update?.notes && (
          <details className="release-details">
            <summary>{t('appUpdate.notes')}</summary>
            <p className="release-notes">{update.notes}</p>
          </details>
        )}
      </ConfirmDialog>
    </div>
  );
}
