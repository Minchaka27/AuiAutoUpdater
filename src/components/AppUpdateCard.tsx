import { useCallback, useEffect, useState } from 'react';
import { RefreshCw, Rocket } from 'lucide-react';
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
import { Button } from './Button';
import { ConfirmDialog } from './ConfirmDialog';
import { Badge, Card, ErrorBanner } from './ui';
import { useToast } from './Toast';

type CheckState = 'checking' | 'uptodate' | 'available' | 'error';

/**
 * Application self-update card.
 *
 * Checks the official GitHub release endpoint on mount and on demand, then
 * downloads and installs the update after an explicit confirmation. The
 * updater plugin verifies the release signature before anything is replaced,
 * and Windows re-runs the NSIS installer, which restarts the application.
 */
export function AppUpdateCard() {
  const toast = useToast();
  const { t, locale } = useI18n();
  const [currentVersion, setCurrentVersion] = useState<string | null>(null);
  const [checkState, setCheckState] = useState<CheckState>('checking');
  const [update, setUpdate] = useState<AppUpdateInfo | null>(null);
  const [checkError, setCheckError] = useState<string | null>(null);
  const [confirmOpen, setConfirmOpen] = useState(false);
  const [installing, setInstalling] = useState(false);
  const [progress, setProgress] = useState<AppUpdateProgress | null>(null);
  const [installError, setInstallError] = useState<string | null>(null);

  const runCheck = useCallback(async () => {
    if (isPreviewMode) return;
    setCheckState('checking');
    setCheckError(null);
    setUpdate(null);
    try {
      const found = await checkAppUpdate();
      setUpdate(found);
      setCheckState(found ? 'available' : 'uptodate');
    } catch (err) {
      setCheckState('error');
      setCheckError(errorMessage(err));
    }
  }, []);

  useEffect(() => {
    void getAppVersion()
      .then(setCurrentVersion)
      .catch(() => setCurrentVersion(null));
    void runCheck();
  }, [runCheck]);

  const handleInstall = useCallback(async () => {
    setConfirmOpen(false);
    setInstalling(true);
    setInstallError(null);
    setProgress(null);
    try {
      const installed = await downloadAndInstallAppUpdate(setProgress);
      // On Windows the NSIS installer usually restarts the app before this
      // promise resolves; if it does resolve, the handover succeeded.
      if (installed) {
        toast.push('info', t('appUpdate.installStarted', { version: installed }));
      }
    } catch (err) {
      setInstallError(errorMessage(err));
    } finally {
      setInstalling(false);
      setProgress(null);
    }
  }, [t, toast]);

  const percent =
    progress && progress.totalBytes && progress.totalBytes > 0
      ? `${Math.min(100, Math.round((progress.downloadedBytes / progress.totalBytes) * 100))} %`
      : null;

  return (
    <Card>
      <div className="card-header-row">
        <h2 className="card-title">{t('appUpdate.title')}</h2>
        {checkState === 'available' && update && <Badge variant="info">{update.version}</Badge>}
      </div>
      <p className="muted">{t('appUpdate.subtitle')}</p>
      {currentVersion && (
        <p className="muted">{t('appUpdate.installedVersion', { version: currentVersion })}</p>
      )}

      {isPreviewMode ? (
        <p className="muted">{t('appUpdate.previewNotice')}</p>
      ) : (
        <>
          <div className="card-actions">
            <Button
              variant="secondary"
              size="sm"
              icon={<RefreshCw size={15} />}
              loading={checkState === 'checking'}
              disabled={installing}
              onClick={() => void runCheck()}
            >
              {t('appUpdate.check')}
            </Button>
            {checkState === 'available' && update && (
              <Button
                variant="primary"
                size="sm"
                icon={<Rocket size={15} />}
                disabled={installing}
                onClick={() => setConfirmOpen(true)}
              >
                {t('appUpdate.install')}
              </Button>
            )}
          </div>

          {checkError && (
            <ErrorBanner
              title={t('appUpdate.checkError')}
              message={checkError}
              onRetry={() => void runCheck()}
            />
          )}
          {installError && (
            <ErrorBanner
              title={t('appUpdate.installError')}
              message={installError}
              onDismiss={() => setInstallError(null)}
            />
          )}

          {checkState === 'uptodate' && <p className="muted">{t('appUpdate.upToDate')}</p>}

          {checkState === 'available' && update && (
            <div className="update-result">
              <p>
                {t('appUpdate.available', { version: update.version })}{' '}
                {update.date && (
                  <span className="muted">
                    {t('appUpdate.publishedOn', {
                      date: formatDateTime(update.date, locale),
                    })}
                  </span>
                )}
              </p>
              {update.notes && (
                <details className="release-details">
                  <summary>{t('appUpdate.notes')}</summary>
                  <p className="release-notes">{update.notes}</p>
                </details>
              )}
            </div>
          )}

          {installing && (
            <div className="app-update-progress">
              <p className="muted">
                {percent
                  ? t('appUpdate.downloading', { percent })
                  : t('appUpdate.downloadingUnknown')}
              </p>
              <div className="progress-track">
                <div
                  className={percent ? 'progress-fill' : 'progress-fill indeterminate'}
                  style={percent ? { width: percent } : undefined}
                />
              </div>
            </div>
          )}
        </>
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
      </ConfirmDialog>
    </Card>
  );
}
