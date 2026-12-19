import { useCallback, useEffect, useRef, useState } from 'react';
import { FlaskConical } from 'lucide-react';
import type {
  DetectedDownload,
  Flavor,
  IncomingArchive,
  InterruptedOperation,
  Settings,
  ViewId,
} from './types';
import {
  checkInterruptedOperations,
  dismissDownload,
  isPreviewMode,
  loadSettings,
  pendingDownloads as fetchPendingDownloads,
} from './lib/tauri';
import { errorMessage } from './lib/format';
import { useI18n } from './i18n';
import { Sidebar } from './components/Sidebar';
import { ErrorBanner } from './components/ui';
import { DownloadPrompt } from './components/DownloadPrompt';
import { CloseDialog } from './components/CloseDialog';
import { useToast } from './components/Toast';
import { DashboardView } from './views/DashboardView';
import { GameView } from './views/GameView';
import { BackupsView } from './views/BackupsView';
import { SettingsView } from './views/SettingsView';
import { LogsView } from './views/LogsView';

export default function App() {
  const toast = useToast();
  const { t } = useI18n();
  const [view, setView] = useState<ViewId>('dashboard');
  const [settings, setSettings] = useState<Settings | null>(null);
  const [settingsLoading, setSettingsLoading] = useState(true);
  const [settingsError, setSettingsError] = useState<string | null>(null);
  const [detectedDownload, setDetectedDownload] = useState<DetectedDownload | null>(null);
  const [downloadError, setDownloadError] = useState<string | null>(null);
  const [downloadActionBusy, setDownloadActionBusy] = useState(false);
  const [incomingArchive, setIncomingArchive] = useState<IncomingArchive | null>(null);
  const [closeDialogOpen, setCloseDialogOpen] = useState(false);
  // Leftover temporary folders from an operation interrupted by a crash
  // during a previous session (detection only, nothing is deleted).
  const [interruptedOperations, setInterruptedOperations] = useState<InterruptedOperation[]>([]);
  // Set only when the user explicitly chose "Quit completely": the close
  // request is then allowed through instead of reopening the dialog.
  const allowCloseRef = useRef(false);

  const refreshSettings = useCallback(async () => {
    setSettingsLoading(true);
    setSettingsError(null);
    try {
      setSettings(await loadSettings());
    } catch (err) {
      setSettingsError(errorMessage(err));
    } finally {
      setSettingsLoading(false);
    }
  }, []);

  useEffect(() => {
    void refreshSettings();
  }, [refreshSettings]);

  // Surface leftovers of an operation interrupted by a crash during the
  // previous session. Detection only: the user decides what to do after
  // checking the backups; nothing is deleted automatically.
  useEffect(() => {
    if (isPreviewMode) return;
    let cancelled = false;
    checkInterruptedOperations()
      .then((operations) => {
        if (!cancelled && operations.length > 0) setInterruptedOperations(operations);
      })
      .catch(() => {
        // Detection unavailable: the logs still record the startup scan.
      });
    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    if (isPreviewMode) return;
    let cancelled = false;

    const poll = async () => {
      try {
        const items = await fetchPendingDownloads();
        if (cancelled) return;
        setDownloadError(null);
        setDetectedDownload((current) => {
          if (current && items.some((item) => item.path === current.path)) return current;
          return items[0] ?? null;
        });
      } catch (err) {
        if (!cancelled) setDownloadError(errorMessage(err));
      }
    };

    void poll();
    const interval = window.setInterval(() => void poll(), 4000);
    return () => {
      cancelled = true;
      window.clearInterval(interval);
    };
  }, []);

  // Window close button (or Alt+F4): ask whether to hide the window to the
  // notification area (the process keeps running) or quit completely,
  // instead of always exiting.
  useEffect(() => {
    if (isPreviewMode) return;
    let cancelled = false;
    let unlisten: (() => void) | undefined;
    void (async () => {
      const { getCurrentWindow } = await import('@tauri-apps/api/window');
      if (cancelled) return;
      unlisten = await getCurrentWindow().onCloseRequested((event) => {
        if (allowCloseRef.current) return;
        event.preventDefault();
        setCloseDialogOpen(true);
      });
    })();
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, []);

  // Hide the window to the notification area: the tray icon stays and
  // downloads monitoring / update checks keep running in the background.
  const handleMinimizeToTray = useCallback(async () => {
    setCloseDialogOpen(false);
    const { getCurrentWindow } = await import('@tauri-apps/api/window');
    await getCurrentWindow().hide();
  }, []);

  const handleQuit = useCallback(async () => {
    allowCloseRef.current = true;
    setCloseDialogOpen(false);
    try {
      const { getCurrentWindow } = await import('@tauri-apps/api/window');
      await getCurrentWindow().close();
    } catch {
      allowCloseRef.current = false;
    }
  }, []);

  const handleSettingsSaved = useCallback((saved: Settings) => {
    setSettings(saved);
  }, []);

  const handleDismissDownload = useCallback(async () => {
    if (!detectedDownload || downloadActionBusy) return;
    setDownloadActionBusy(true);
    try {
      await dismissDownload(detectedDownload.path);
      setDetectedDownload(null);
    } catch (err) {
      toast.push('error', t('app.dismissDownloadError', { error: errorMessage(err) }));
    } finally {
      setDownloadActionBusy(false);
    }
  }, [detectedDownload, downloadActionBusy, toast, t]);

  const handleChooseDownload = useCallback(
    async (flavor: Flavor) => {
      if (!detectedDownload || downloadActionBusy) return;
      setDownloadActionBusy(true);
      try {
        await dismissDownload(detectedDownload.path);
        setIncomingArchive({
          download: detectedDownload,
          flavor,
          requestId: Date.now(),
        });
        setDetectedDownload(null);
        setView(flavor);
      } catch (err) {
        toast.push('error', t('app.useDownloadError', { error: errorMessage(err) }));
      } finally {
        setDownloadActionBusy(false);
      }
    },
    [detectedDownload, downloadActionBusy, toast, t],
  );

  const handleIncomingArchiveHandled = useCallback(() => {
    setIncomingArchive(null);
  }, []);

  return (
    <div className="app-shell">
      <Sidebar current={view} onNavigate={setView} />
      <div className="app-main">
        {isPreviewMode && (
          <div className="preview-banner" role="note">
            <FlaskConical size={16} />
            <span>
              <strong>{t('app.previewBannerTitle')}</strong> — {t('app.previewBannerBody')}
            </span>
          </div>
        )}
        <main className="app-content">
          {interruptedOperations.length > 0 && (
            <ErrorBanner
              variant="warning"
              title={t('app.interruptedTitle')}
              message={t('app.interruptedBody', {
                paths: interruptedOperations.map((operation) => operation.path).join(', '),
              })}
              onDismiss={() => setInterruptedOperations([])}
            />
          )}
          {downloadError && (
            <ErrorBanner
              title={t('app.downloadWatchUnavailable')}
              message={downloadError}
              onDismiss={() => setDownloadError(null)}
            />
          )}
          {settingsError && view !== 'settings' && (
            <ErrorBanner
              title={t('app.settingsUnavailable')}
              message={settingsError}
              onRetry={() => void refreshSettings()}
            />
          )}
          {view === 'dashboard' && (
            <DashboardView
              settings={settings}
              settingsLoading={settingsLoading}
              onNavigate={setView}
            />
          )}
          {view === 'retail' && (
            <GameView
              flavor="retail"
              settings={settings}
              onSettingsSaved={handleSettingsSaved}
              onNavigate={setView}
              incomingArchive={incomingArchive?.flavor === 'retail' ? incomingArchive : null}
              onIncomingArchiveHandled={handleIncomingArchiveHandled}
            />
          )}
          {view === 'forever' && (
            <GameView
              flavor="forever"
              settings={settings}
              onSettingsSaved={handleSettingsSaved}
              onNavigate={setView}
              incomingArchive={incomingArchive?.flavor === 'forever' ? incomingArchive : null}
              onIncomingArchiveHandled={handleIncomingArchiveHandled}
            />
          )}
          {view === 'backups' && (
            <BackupsView
              settings={settings}
              settingsLoading={settingsLoading}
              onNavigate={setView}
            />
          )}
          {view === 'settings' && (
            <SettingsView
              settings={settings}
              loading={settingsLoading}
              error={settingsError}
              onSaved={handleSettingsSaved}
              onReload={refreshSettings}
            />
          )}
          {view === 'logs' && <LogsView />}
        </main>
      </div>
      <DownloadPrompt
        download={detectedDownload}
        busy={downloadActionBusy}
        onChoose={(flavor) => void handleChooseDownload(flavor)}
        onDismiss={() => void handleDismissDownload()}
      />
      <CloseDialog
        open={closeDialogOpen}
        onMinimizeToTray={() => void handleMinimizeToTray()}
        onQuit={() => void handleQuit()}
        onCancel={() => setCloseDialogOpen(false)}
      />
    </div>
  );
}
