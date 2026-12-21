import { useEffect, useRef, useState } from 'react';
import {
  CircleCheck,
  Download,
  ExternalLink,
  FileArchive,
  FolderOpen,
  Info,
  PackageCheck,
  Save,
  ShieldCheck,
  TriangleAlert,
} from 'lucide-react';
import type {
  ArchiveInspection,
  Flavor,
  GameStatus,
  IncomingArchive,
  InstallResult,
  Settings,
  ViewId,
} from '../types';
import { FLAVOR_LABELS, flavorPathKey, withFlavorPath } from '../types';
import {
  inspectArchive,
  installArchive,
  isPreviewMode,
  isWowRunning,
  openDownloadPage,
  pickFolder,
  pickZipArchive,
  saveSettings,
  validateGameFolder,
} from '../lib/tauri';
import { errorMessage, formatBytes } from '../lib/format';
import { useI18n } from '../i18n';
import { Button } from '../components/Button';
import { ConfirmDialog } from '../components/ConfirmDialog';
import { Badge, Card, CommandKeycap, ErrorBanner, Field, PageHeader } from '../components/ui';
import { useToast } from '../components/Toast';

interface GameViewProps {
  flavor: Flavor;
  settings: Settings | null;
  onSettingsSaved: (settings: Settings) => void;
  onNavigate: (view: ViewId) => void;
  incomingArchive: IncomingArchive | null;
  onIncomingArchiveHandled: () => void;
}

/**
 * Installation view for a game version (Retail or Forever):
 * 1. folder choice and validation, 2. ZIP choice and inspection,
 * 3. installation after confirmation. Backend errors are displayed
 * as-is — never fake a success.
 */
export function GameView({
  flavor,
  settings,
  onSettingsSaved,
  onNavigate,
  incomingArchive,
  onIncomingArchiveHandled,
}: GameViewProps) {
  const toast = useToast();
  const { t, locale } = useI18n();
  const pathKey = flavorPathKey(flavor);
  const configuredPath = settings?.[pathKey] ?? '';
  const label = FLAVOR_LABELS[flavor];

  const [gameDir, setGameDir] = useState(configuredPath);
  const dirEdited = useRef(false);
  const [status, setStatus] = useState<GameStatus | null>(null);
  const [statusLoading, setStatusLoading] = useState(false);
  const [statusError, setStatusError] = useState<string | null>(null);
  const [savingPath, setSavingPath] = useState(false);

  const [archivePath, setArchivePath] = useState('');
  const [inspection, setInspection] = useState<ArchiveInspection | null>(null);
  const [inspectLoading, setInspectLoading] = useState(false);
  const [inspectError, setInspectError] = useState<string | null>(null);

  const [version, setVersion] = useState('');
  const versionEdited = useRef(false);

  const [confirmOpen, setConfirmOpen] = useState(false);
  const [wowRunning, setWowRunning] = useState<boolean | null>(null);
  const [installing, setInstalling] = useState(false);
  const [installError, setInstallError] = useState<string | null>(null);
  const [installResult, setInstallResult] = useState<InstallResult | null>(null);

  const backupRoot = settings?.backupRoot?.trim() ?? '';

  // Syncs the field with the settings as long as the user has not entered a value.
  useEffect(() => {
    if (!dirEdited.current) setGameDir(configuredPath);
  }, [configuredPath]);

  // WoW state as soon as the view is reached.
  useEffect(() => {
    let cancelled = false;
    isWowRunning()
      .then((running) => {
        if (!cancelled) setWowRunning(running);
      })
      .catch(() => {
        if (!cancelled) setWowRunning(null);
      });
    return () => {
      cancelled = true;
    };
  }, []);

  const browseFolder = async () => {
    try {
      const selected = await pickFolder(t('game.browseFolderTitle', { flavor: label }));
      if (selected) {
        dirEdited.current = true;
        setGameDir(selected);
        setStatus(null);
      }
    } catch (err) {
      toast.push('error', errorMessage(err));
    }
  };

  const browseArchive = async () => {
    try {
      const selected = await pickZipArchive();
      if (selected) {
        setArchivePath(selected);
        setInspection(null);
      }
    } catch (err) {
      toast.push('error', errorMessage(err));
    }
  };

  const openPerks = async () => {
    try {
      await openDownloadPage();
      toast.push('info', t('game.perksOpenedToast'));
    } catch (err) {
      toast.push('error', errorMessage(err));
    }
  };

  const validateDir = async () => {
    const path = gameDir.trim();
    if (!path) return;
    setStatusLoading(true);
    setStatusError(null);
    try {
      setStatus(await validateGameFolder(path, flavor));
    } catch (err) {
      setStatus(null);
      setStatusError(errorMessage(err));
    } finally {
      setStatusLoading(false);
    }
  };

  useEffect(() => {
    if (!incomingArchive || incomingArchive.flavor !== flavor) return;
    let cancelled = false;
    const download = incomingArchive.download;
    const path = gameDir.trim();

    setArchivePath(download.path);
    setInspection(null);
    setInspectError(null);
    setInstallError(null);
    setInstallResult(null);
    setStatusError(null);
    setVersion('');
    versionEdited.current = false;
    setInspectLoading(true);
    setStatusLoading(path.length > 0);

    const inspectionRequest = inspectArchive(download.path);
    const validationRequest: Promise<GameStatus | null> = path
      ? validateGameFolder(path, flavor)
      : Promise.resolve(null);

    void Promise.allSettled([inspectionRequest, validationRequest])
      .then(([inspectionResult, validationResult]) => {
        if (cancelled) return;
        if (inspectionResult.status === 'fulfilled') {
          setInspection(inspectionResult.value);
          if (inspectionResult.value.version) setVersion(inspectionResult.value.version);
        } else {
          setInspection(null);
          setInspectError(errorMessage(inspectionResult.reason));
        }

        if (validationResult.status === 'fulfilled') {
          setStatus(validationResult.value);
        } else {
          setStatus(null);
          setStatusError(errorMessage(validationResult.reason));
        }
      })
      .finally(() => {
        if (cancelled) return;
        setInspectLoading(false);
        setStatusLoading(false);
        onIncomingArchiveHandled();
      });

    return () => {
      cancelled = true;
    };
  }, [incomingArchive, flavor, gameDir, onIncomingArchiveHandled]);

  const savePath = async () => {
    if (!settings) return;
    const path = gameDir.trim();
    setSavingPath(true);
    try {
      const saved = await saveSettings(withFlavorPath(settings, flavor, path || null));
      onSettingsSaved(saved);
      dirEdited.current = false;
      toast.push(
        'success',
        isPreviewMode ? t('game.savePathSuccessPreview') : t('game.savePathSuccess'),
      );
    } catch (err) {
      toast.push('error', t('game.savePathError', { error: errorMessage(err) }));
    } finally {
      setSavingPath(false);
    }
  };

  const inspect = async () => {
    const path = archivePath.trim();
    if (!path) return;
    setInspectLoading(true);
    setInspectError(null);
    try {
      const result = await inspectArchive(path);
      setInspection(result);
      if (result.version && !versionEdited.current) setVersion(result.version);
    } catch (err) {
      setInspection(null);
      setInspectError(errorMessage(err));
    } finally {
      setInspectLoading(false);
    }
  };

  const openConfirm = async () => {
    setInstallError(null);
    setInstallResult(null);
    try {
      setWowRunning(await isWowRunning());
    } catch {
      setWowRunning(null);
    }
    setConfirmOpen(true);
  };

  const doInstall = async () => {
    if (!settings) return;
    setInstalling(true);
    setInstallError(null);
    try {
      const result = await installArchive({
        archivePath: archivePath.trim(),
        flavor,
        gameDir: gameDir.trim(),
        backupRoot,
        version: version.trim() ? version.trim() : null,
        expectedSha256: inspection?.sha256 ?? null,
      });
      setInstallResult(result);
      setConfirmOpen(false);
      toast.push('success', result.message || t('game.installSuccessFallback'));
      // Refreshes the folder state after installation (harmless if it fails).
      try {
        setStatus(await validateGameFolder(gameDir.trim(), flavor));
      } catch {
        /* state not refreshed */
      }
    } catch (err) {
      setConfirmOpen(false);
      setInstallError(errorMessage(err));
    } finally {
      setInstalling(false);
    }
  };

  const missing: string[] = [];
  if (!gameDir.trim()) missing.push(t('game.missingGameFolder'));
  if (!archivePath.trim()) missing.push(t('game.missingZipArchive'));
  if (!backupRoot) missing.push(t('game.missingBackupFolder'));
  if (!status?.valid) missing.push(t('game.missingValidatedFolder'));
  if (!inspection?.hasInterface || !inspection.hasFonts)
    missing.push(t('game.missingValidArchive'));
  if (wowRunning === true) missing.push(t('game.missingWowClosed'));
  const canInstall = missing.length === 0 && !installing;

  return (
    <div className="stack">
      <PageHeader
        title={t('game.title', { flavor: label })}
        subtitle={t('game.subtitle', { flavor: label })}
      />

      <div className="callout callout-info">
        <Info size={18} />
        <div>
          <p>
            <strong>{t('game.officialSourceTitle')}</strong>{' '}
            {t('game.officialSourceBody', { flavor: label })}
          </p>
          <p>
            <strong>{t('game.finalizeTitle')}</strong> {t('game.finalizeBodyA')} <CommandKeycap />{' '}
            {t('game.finalizeBodyB')}
          </p>
          <div className="card-actions">
            <Button
              variant="secondary"
              size="sm"
              icon={<ExternalLink size={15} />}
              onClick={() => void openPerks()}
            >
              {t('common.openPerks')}
            </Button>
          </div>
        </div>
      </div>

      <Card className="game-step">
        <div className="step-header">
          <span className="step-number">1</span>
          <h2 className="card-title">{t('game.step1Title')}</h2>
        </div>
        <Field
          label={t('game.folderLabel', { flavor: label })}
          hint={t('game.folderHint', { folder: flavor === 'retail' ? '_retail_' : '_forever_' })}
        >
          <div className="input-row">
            <input
              className="input mono"
              type="text"
              value={gameDir}
              placeholder="C:\Path\to\World of Warcraft"
              onChange={(event) => {
                dirEdited.current = true;
                setGameDir(event.target.value);
                setStatus(null);
              }}
            />

            <Button
              variant="secondary"
              icon={<FolderOpen size={16} />}
              onClick={() => void browseFolder()}
            >
              {t('common.browse')}
            </Button>
          </div>
        </Field>
        <div className="card-actions">
          <Button
            variant="secondary"
            size="sm"
            icon={<ShieldCheck size={15} />}
            loading={statusLoading}
            disabled={!gameDir.trim()}
            onClick={() => void validateDir()}
          >
            {t('game.validateFolder')}
          </Button>
          <Button
            variant="ghost"
            size="sm"
            icon={<Save size={15} />}
            loading={savingPath}
            disabled={!settings || !gameDir.trim() || gameDir.trim() === configuredPath}
            onClick={() => void savePath()}
          >
            {t('game.savePath')}
          </Button>
        </div>
        {statusError && (
          <ErrorBanner
            title={t('game.validationError')}
            message={statusError}
            onRetry={() => void validateDir()}
          />
        )}
        {status && (
          <div className={`status-panel ${status.valid ? 'status-ok' : 'status-ko'}`}>
            <div className="status-panel-head">
              {status.valid ? <CircleCheck size={17} /> : <TriangleAlert size={17} />}
              <strong>{status.valid ? t('game.folderValid') : t('game.folderInvalid')}</strong>
              {status.installedVersion && (
                <Badge variant="info">
                  {t('game.versionBadge', { version: status.installedVersion })}
                </Badge>
              )}
            </div>
            <p className="muted">{status.message}</p>
            <p className="mono muted truncate" title={status.path}>
              {status.path}
            </p>
          </div>
        )}
      </Card>

      <Card className="game-step">
        <div className="step-header">
          <span className="step-number">2</span>
          <h2 className="card-title">{t('game.step2Title')}</h2>
        </div>
        <Field label={t('game.archiveLabel')} hint={t('game.archiveHint')}>
          <div className="input-row">
            <input
              className="input mono"
              type="text"
              value={archivePath}
              placeholder="C:\Users\you\Downloads\atrocityUI.zip"
              onChange={(event) => {
                setArchivePath(event.target.value);
                setInspection(null);
              }}
            />

            <Button
              variant="secondary"
              icon={<FileArchive size={16} />}
              onClick={() => void browseArchive()}
            >
              {t('common.browse')}
            </Button>
          </div>
        </Field>
        <div className="card-actions">
          <Button
            variant="secondary"
            size="sm"
            icon={<PackageCheck size={15} />}
            loading={inspectLoading}
            disabled={!archivePath.trim()}
            onClick={() => void inspect()}
          >
            {t('game.inspectArchive')}
          </Button>
        </div>
        {inspectError && (
          <ErrorBanner
            title={t('game.inspectionError')}
            message={inspectError}
            onRetry={() => void inspect()}
          />
        )}
        {inspection && (
          <div className="inspection-panel">
            <div className="manifest-header">
              <span className="manifest-icon">
                <FileArchive size={16} />
              </span>
              <div className="manifest-file">
                <strong className="mono">{inspection.fileName}</strong>
                <span className="muted">
                  {formatBytes(inspection.sizeBytes, locale)} ·{' '}
                  {t('game.filesCount', { count: inspection.fileCount })}
                </span>
              </div>
              <div className="manifest-version-block">
                <span className="manifest-version-label">{t('game.detectedVersion')}</span>
                <span className="manifest-version mono">{inspection.version ?? '—'}</span>
              </div>
            </div>
            <dl className="detail-list manifest-list">
              <dt>SHA-256</dt>
              <dd className="mono truncate" title={inspection.sha256}>
                {inspection.sha256}
              </dd>
              <dt>{t('game.interfaceFolder')}</dt>
              <dd>
                {inspection.hasInterface ? (
                  <Badge variant="success">{t('game.present')}</Badge>
                ) : (
                  <Badge variant="warning">{t('game.absent')}</Badge>
                )}
              </dd>
              <dt>{t('game.fonts')}</dt>
              <dd>
                {inspection.hasFonts ? (
                  <Badge variant="success">{t('game.fontsPresent')}</Badge>
                ) : (
                  <Badge variant="neutral">{t('game.fontsAbsent')}</Badge>
                )}
              </dd>
            </dl>
            {inspection.warnings.length > 0 && (
              <ul className="warning-list">
                {inspection.warnings.map((warning, index) => (
                  <li key={index}>
                    <TriangleAlert size={16} />
                    <span>{warning}</span>
                  </li>
                ))}
              </ul>
            )}
          </div>
        )}
      </Card>

      <Card className="game-step">
        <div className="step-header">
          <span className="step-number">3</span>
          <h2 className="card-title">{t('game.step3Title')}</h2>
        </div>
        <Field label={t('game.versionOptional')} hint={t('game.versionHint')}>
          <input
            className="input mono version-input"
            type="text"
            value={version}
            placeholder="e.g. 1.4.2"
            onChange={(event) => {
              versionEdited.current = true;
              setVersion(event.target.value);
            }}
          />
        </Field>
        <dl className="detail-list install-summary">
          <dt>{t('game.gameFolder')}</dt>
          <dd className="mono truncate" title={gameDir || undefined}>
            {gameDir || '—'}
          </dd>
          <dt>{t('game.backupCreatedIn')}</dt>
          <dd className="mono truncate" title={backupRoot || undefined}>
            {backupRoot || t('game.notConfiguredDash')}{' '}
            {!backupRoot && (
              <Button size="sm" variant="ghost" onClick={() => onNavigate('settings')}>
                {t('common.configure')}
              </Button>
            )}
          </dd>
        </dl>
        {wowRunning === true && (
          <div className="callout callout-warning mt">
            <TriangleAlert size={18} />
            <div>
              {t('game.wowRunningWarningA')} <strong>{t('game.wowRunningStrong')}</strong>
              {t('game.wowRunningWarningB')}
            </div>
          </div>
        )}
        {missing.length > 0 && (
          <p className="muted install-missing">
            {t('game.missingPrefix', { items: missing.join(', ') })}
          </p>
        )}
        <div className="card-actions">
          <Button
            variant="primary"
            icon={<Download size={16} />}
            disabled={!canInstall}
            onClick={() => void openConfirm()}
          >
            {t('game.installArchive')}
          </Button>
        </div>
        {installError && (
          <ErrorBanner
            title={t('game.installError')}
            message={installError}
            onDismiss={() => setInstallError(null)}
          />
        )}
        {installResult && (
          <div className="result-panel">
            <h3>
              <CircleCheck size={18} /> {t('game.installDone')}
            </h3>
            <p>{installResult.message}</p>
            <dl className="detail-list">
              <dt>{t('common.backup')}</dt>
              <dd className="mono">{installResult.backupId}</dd>
              <dt>{t('common.version')}</dt>
              <dd>{installResult.version ?? '—'}</dd>
            </dl>
            {installResult.warnings.length > 0 && (
              <ul className="warning-list">
                {installResult.warnings.map((warning, index) => (
                  <li key={index}>
                    <TriangleAlert size={15} />
                    <span>{warning}</span>
                  </li>
                ))}
              </ul>
            )}
            <p className="muted">
              {t('game.finalizeHintA')} <CommandKeycap /> {t('game.finalizeHintB')}
            </p>
          </div>
        )}
      </Card>

      <ConfirmDialog
        open={confirmOpen}
        title={t('game.confirmTitle', { flavor: label })}
        confirmLabel={t('game.confirmLabel')}
        variant="primary"
        busy={installing}
        onConfirm={() => void doInstall()}
        onCancel={() => {
          if (!installing) setConfirmOpen(false);
        }}
      >
        <p>
          {t('game.confirmBodyA')} <strong>atrocityUI</strong> {t('game.confirmBodyB')}{' '}
          <strong>{t('game.confirmBodyStrong', { flavor: label })}</strong>.
        </p>
        <dl className="detail-list">
          <dt>{t('common.archive')}</dt>
          <dd className="mono truncate" title={archivePath}>
            {archivePath}
          </dd>
          <dt>{t('game.gameFolder')}</dt>
          <dd className="mono truncate" title={gameDir}>
            {gameDir}
          </dd>
          <dt>{t('game.priorBackup')}</dt>
          <dd className="mono truncate" title={backupRoot}>
            {backupRoot}
          </dd>
          <dt>{t('common.version')}</dt>
          <dd>{version.trim() || t('game.versionDetectedInArchive')}</dd>
        </dl>
        <div className="callout callout-warning">
          <TriangleAlert size={18} />
          <div>
            {t('game.confirmWarning')}{' '}
            {wowRunning === true
              ? t('game.confirmWarningWowOpen')
              : t('game.confirmWarningWowClosed')}
          </div>
        </div>
      </ConfirmDialog>
    </div>
  );
}
